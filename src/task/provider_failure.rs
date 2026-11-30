//! Bounded diagnostics shared by non-interactive task providers.
use std::collections::VecDeque;
use std::fs::{File, OpenOptions};
use std::io;
use std::os::unix::fs::{FileExt, OpenOptionsExt};
use std::path::Path;
use std::process::{ChildStderr, Stdio};

use serde::{Deserialize, Serialize};

use super::boundary::{self, Process};
use super::publish::{private_key_header, redact_private_keys, sanitized_text, strip_ansi, tail};

const READ_BYTES: usize = 4096;
const TAIL_BYTES: usize = READ_BYTES + 1;
const DRAIN_BUDGET: usize = 64 * 1024;
const DETAIL_BYTES: usize = 500;

#[derive(Debug)]
pub(super) struct Failure {
    pub code: &'static str,
    pub diagnostic: Option<Diagnostic>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Diagnostic {
    code: String,
    exit_code: Option<i32>,
    detail: Option<String>,
}

impl From<&'static str> for Failure {
    fn from(code: &'static str) -> Self {
        Self {
            code,
            diagnostic: None,
        }
    }
}

impl Failure {
    fn diagnosed(code: &'static str, exit_code: Option<i32>, detail: Option<String>) -> Self {
        Self {
            code,
            diagnostic: Some(Diagnostic {
                code: code.into(),
                exit_code,
                detail,
            }),
        }
    }

    pub fn launch(code: &'static str, error: io::Error, workspace: &Path) -> Self {
        let detail =
            detail(error.to_string().as_bytes(), Input::default(), workspace).map(|(text, _)| text);
        Self::diagnosed(code, None, detail)
    }
}

impl Diagnostic {
    pub fn describe(&self, provider: &str) -> String {
        let mut text = match self.exit_code {
            Some(exit_code) => format!("{provider} exited {exit_code}"),
            None if self.code.ends_with(":timeout") => format!("{provider} timed out"),
            None => format!("{provider} could not start"),
        };
        if let Some(detail) = &self.detail {
            text.push_str(": ");
            text.push_str(detail);
        }
        if self.code.ends_with(":auth-failed") {
            text.push_str(" (re-authenticate the provider CLI)");
        }
        text
    }
}

/// Keep a read handle so that the child cannot substitute another path for stdout.
pub(super) fn capture_answer(path: &Path) -> io::Result<(File, Stdio)> {
    let log = OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    let child = Stdio::from(log.try_clone()?);
    Ok((log, child))
}

/// Open a provider's answer without following links or blocking on a pipe.
pub(super) fn open_answer(path: &Path) -> io::Result<File> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)?;
    if !file.metadata()?.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Provider answer must be a regular file",
        ));
    }
    Ok(file)
}

pub(super) struct Stderr {
    pipe: ChildStderr,
    tail: VecDeque<u8>,
}

pub(super) enum Answer<'a> {
    Captured(&'a File),
    Codex(&'a Path),
}

impl Answer<'_> {
    fn read_tail(self) -> Option<Vec<u8>> {
        match self {
            Self::Captured(file) => read_tail(file).ok().flatten(),
            Self::Codex(path) => read_answer_tail(path),
        }
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct Input<'a> {
    pub prompt: &'a str,
    // Review serializes its diff into JSON, so also check the original patch
    // against tools or transcripts that print it without JSON escaping.
    pub diff: &'a str,
}

impl Stderr {
    pub fn attach(process: &mut Process) -> io::Result<Self> {
        let pipe = process.0.stderr.take().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "Missing provider stderr pipe")
        })?;
        boundary::nonblocking(&pipe)?;
        Ok(Self {
            pipe,
            tail: VecDeque::with_capacity(TAIL_BYTES),
        })
    }

    pub fn drain(&mut self) -> io::Result<()> {
        // Bound each poll so a noisy provider cannot starve deadline checks.
        boundary::drain_pipe_tail(&mut self.pipe, &mut self.tail, TAIL_BYTES, DRAIN_BUDGET)
    }

    fn drain_pending(&mut self) -> io::Result<()> {
        // An escaped descendant can keep the pipe open after group cleanup.
        // Read only the bytes already buffered, without waiting for EOF.
        let pending = boundary::pending_pipe_bytes(&self.pipe)?;
        boundary::drain_pipe_tail(&mut self.pipe, &mut self.tail, TAIL_BYTES, pending)
    }

    // An overlong single line yields Some(empty) so stderr still takes precedence.
    fn bytes(&mut self) -> Option<&[u8]> {
        let bytes = self.tail.make_contiguous();
        let start = first_complete_line(bytes, bytes.len() > READ_BYTES);
        (!bytes.is_empty()).then_some(&bytes[start..])
    }

    /// Call after killing and reaping the process group.
    pub fn exited(
        mut self,
        code: &'static str,
        auth_code: &'static str,
        exit_code: i32,
        answer: Answer<'_>,
        input: Input<'_>,
        workspace: &Path,
    ) -> Failure {
        let drained = self.drain_pending().is_ok();
        let diagnostic = match self.bytes() {
            Some(bytes) => detail(bytes, input, workspace),
            None if drained => answer
                .read_tail()
                .and_then(|bytes| detail(&bytes, input, workspace)),
            None => None,
        };
        let (detail, auth) = diagnostic.unzip();
        Failure::diagnosed(
            if auth == Some(true) { auth_code } else { code },
            Some(exit_code),
            detail,
        )
    }

    pub fn timed_out(mut self, code: &'static str, input: Input<'_>, workspace: &Path) -> Failure {
        let _ = self.drain_pending();
        let detail = self
            .bytes()
            .and_then(|bytes| detail(bytes, input, workspace).map(|(text, _)| text));
        Failure::diagnosed(code, None, detail)
    }
}

fn first_complete_line(bytes: &[u8], clipped: bool) -> usize {
    if !clipped {
        return 0;
    }
    // A partial line could have lost its credential prefix or input marker.
    // The preceding byte preserves exact line starts.
    bytes
        .iter()
        .position(|&byte| byte == b'\n')
        .map_or(bytes.len(), |position| position + 1)
}

fn read_tail(file: &File) -> io::Result<Option<Vec<u8>>> {
    let length = file.metadata()?.len();
    if length == 0 {
        return Ok(None);
    }
    let offset = length.saturating_sub(TAIL_BYTES as u64);
    let mut bytes = vec![0; (length - offset) as usize];
    file.read_exact_at(&mut bytes, offset)?;
    let start = first_complete_line(&bytes, bytes.len() > READ_BYTES);
    Ok(Some(bytes.split_off(start)))
}

fn read_answer_tail(answer: &Path) -> Option<Vec<u8>> {
    let file = open_answer(answer).ok()?;
    read_tail(&file).ok().flatten()
}

fn normalized_text(text: &str) -> String {
    strip_ansi(text)
        .chars()
        .filter(|&ch| !crate::output::hides_the_prompt(ch) || matches!(ch, '\n' | '\t'))
        .collect()
}

fn detail(bytes: &[u8], input: Input<'_>, workspace: &Path) -> Option<(String, bool)> {
    if bytes.is_empty() {
        return None;
    }
    let text = normalized_text(&String::from_utf8_lossy(bytes));
    // Keep key framing intact until after redaction. Echo filtering can remove
    // a header that also appeared in the input while retaining unrelated key data.
    let text = redact_private_keys(skip_unframed_key_tail(&text));
    let prompt = normalized_text(input.prompt);
    let diff = normalized_text(input.diff);
    let redacted_prompt = redact_private_keys(&prompt);
    let redacted_diff = redact_private_keys(&diff);
    let inputs = [
        &prompt[..],
        &diff[..],
        &redacted_prompt[..],
        &redacted_diff[..],
    ];
    // Walk backwards so a tail starting inside a frame can skip its content
    // after recognizing the closing marker.
    let mut in_frame = false;
    let mut lines: Vec<_> = text
        .lines()
        .rev()
        .map(str::trim)
        .filter(|line| {
            if let Some(closing) = frame_boundary(line, &prompt) {
                in_frame = closing;
                return false;
            }
            !in_frame
                && !line.is_empty()
                && !echoed_input(line, &inputs)
                && !patch_header(line)
                && !line.starts_with("{\"sha\":")
        })
        .collect();
    lines.reverse();
    let text = lines.join("\n");
    let auth = authentication_failure(&text);
    let clean = sanitized_text(text.as_bytes(), workspace);
    let one_line = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let detail = tail(&one_line, DETAIL_BYTES).trim_start();
    (!detail.is_empty()).then(|| (detail.to_owned(), auth))
}

fn skip_unframed_key_tail(text: &str) -> &str {
    fn key_kind<'a>(line: &'a str, marker: &str) -> Option<&'a str> {
        let (_, rest) = line.split_once(marker)?;
        private_key_header(rest).map(|(kind, _)| kind)
    }

    let mut begin = None;
    let mut offset = 0;
    let mut start = 0;
    for line in text.split_inclusive('\n') {
        offset += line.len();
        if let Some(kind) = key_kind(line, "-----BEGIN ") {
            begin = Some(kind);
        }
        if let Some(kind) = key_kind(line, "-----END ") {
            if begin.take() != Some(kind) {
                // A capture can start in the middle of multiline key data.
                start = offset;
            }
        }
    }
    &text[start..]
}

fn frame_boundary(line: &str, prompt: &str) -> Option<bool> {
    line.match_indices('<').find_map(|(offset, _)| {
        let (tag, _) = line.get(offset..)?.split_once('>')?;
        let name = tag.strip_prefix('<')?;
        let (name, closing) = name
            .strip_prefix('/')
            .map_or((name, false), |name| (name, true));
        let nonce = [
            "rabi-review-output-",
            "rabi-review-data-",
            "rabi-untrusted-diff-",
        ]
        .iter()
        .find_map(|prefix| name.strip_prefix(prefix))?;
        (nonce.len() == 32
            && nonce.bytes().all(|byte| byte.is_ascii_hexdigit())
            && prompt.contains(&line[offset..=offset + tag.len()]))
        .then_some(closing)
    })
}

fn patch_header(line: &str) -> bool {
    ["diff --git ", "@@ ", "--- ", "+++ "]
        .iter()
        .any(|prefix| line.starts_with(prefix))
        || line.strip_prefix("index ").is_some_and(|rest| {
            rest.split_whitespace()
                .next()
                .and_then(|ids| ids.split_once(".."))
                .is_some_and(|(old, new)| {
                    [old, new]
                        .iter()
                        .all(|id| !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_hexdigit()))
                })
        })
}

fn echoed_input(line: &str, inputs: &[&str]) -> bool {
    let fragment = line.trim_start_matches('\u{fffd}');
    // Short diagnostics such as "401" only match a complete supplied line.
    if (fragment.len() >= 8 || fragment.starts_with(['+', '-']))
        && (inputs.iter().any(|input| input.contains(fragment))
            || serde_json::to_string(fragment).ok().is_some_and(|quoted| {
                inputs
                    .iter()
                    .any(|input| input.contains(&quoted[1..quoted.len() - 1]))
            }))
    {
        return true;
    }
    inputs.iter().flat_map(|input| input.lines()).any(|input| {
        let input = input.trim();
        let wraps = |text: &str| text.len() >= 8 && fragment.contains(text);
        fragment == input
            || wraps(input)
            || input
                .strip_prefix(['+', '-'])
                .is_some_and(|text| wraps(text.trim()))
    })
}

fn authentication_failure(text: &str) -> bool {
    let text = text.to_ascii_lowercase();
    text.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '/')
        .any(|word| matches!(word, "/login" | "unauthorized" | "unauthenticated"))
        || [
            "access token could not be refreshed",
            "auth login",
            "not logged in",
            "log in to",
            "please log in",
            "sign in again",
            "log in again",
            "login required",
            "login failed",
            "login expired",
            "login has expired",
            "login reached its time limit",
            "invalid api key",
            "incorrect api key",
            "invalid_api_key",
            "not authenticated",
            "failed to authenticate",
            "authentication failed",
            "authentication required",
            "authentication error",
            "authentication_error",
        ]
        .iter()
        .any(|pattern| text.contains(pattern))
        || text.lines().any(|line| {
            let words: Vec<_> = line
                .split(|ch: char| !ch.is_ascii_alphanumeric())
                .filter(|word| !word.is_empty())
                .collect();
            words.first() == Some(&"401")
                || words
                    .windows(2)
                    .any(|pair| matches!(pair, ["http" | "status" | "error", "401"]))
                || words
                    .windows(3)
                    .any(|triple| triple == ["status", "code", "401"])
        })
}
