//! A fresh classifier invocation, separate from resumable workspace agents.
use std::fs::{self, File};
use std::io::Read;
use std::os::unix::{fs::DirBuilderExt, process::CommandExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::boundary::{Boundary, Process, Signals};
use super::provider_failure::{self, Answer, Failure, Input, Stderr};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Provider {
    Codex,
    #[default]
    Claude,
}

impl Provider {
    pub(super) fn parse_cli(value: &str) -> crate::error::Result<Self> {
        match value {
            "codex" => Ok(Self::Codex),
            "claude" => Ok(Self::Claude),
            _ => Err(crate::error::Error::validation(
                "Classifier provider must be claude or codex",
            )),
        }
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Codex => "codex",
            Self::Claude => "claude",
        }
    }
}

const TIMEOUT: Duration = Duration::from_secs(10 * 60);
const ANSWER_BYTES: u64 = 64 * 1024;
const CODEX_DISABLED_FEATURES: &[&str] = &[
    "shell_tool",
    "unified_exec",
    "shell_snapshot",
    "view_image",
    "image_generation",
    "apps",
    "browser_use",
    "browser_use_external",
    "browser_use_full_cdp_access",
    "computer_use",
    "standalone_web_search",
    "tool_suggest",
    "code_mode",
    "hooks",
    "plugins",
    "multi_agent",
    "multi_agent_v2",
    "goals",
    "sleep_tool",
    "skill_search",
];

struct Temporary(PathBuf);
impl Temporary {
    fn new() -> Result<Self, &'static str> {
        let path = std::env::temp_dir().join(format!("rabi-classifier-{}", uuid::Uuid::new_v4()));
        let path = std::path::absolute(path).map_err(|_| "classifier:temporary-directory")?;
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&path)
            .map_err(|_| "classifier:temporary-directory")?;
        let temporary = Self(path);
        fs::create_dir(temporary.0.join("workspace"))
            .map_err(|_| "classifier:temporary-directory")?;
        Ok(temporary)
    }
}
impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn command(
    provider: Provider,
    binary: &Path,
    temporary: &Path,
    answer: &Path,
    model: Option<&str>,
) -> Command {
    let mut command = Command::new(binary);
    match provider {
        Provider::Codex => {
            command
                .args([
                    "exec",
                    "--ignore-user-config",
                    "--ignore-rules",
                    "--sandbox",
                    "read-only",
                    "--skip-git-repo-check",
                    "--ephemeral",
                    "-c",
                    "approval_policy=\"never\"",
                    "-c",
                    "sandbox_workspace_write.network_access=false",
                    "-c",
                    "web_search=\"disabled\"",
                    "-c",
                    "project_root_markers=[]",
                    "-c",
                    "project_doc_max_bytes=0",
                    "-c",
                    "allow_login_shell=false",
                    "-c",
                    "shell_environment_policy.inherit=\"none\"",
                    "-c",
                    "shell_environment_policy.include_only=[]",
                    "-c",
                    "shell_environment_policy.set={}",
                    "-c",
                    "mcp_servers={}",
                    "--output-last-message",
                ])
                .arg(answer);
            // Codex rejects unknown --disable names. Config overrides remain
            // compatible when a CLI version does not recognize a feature.
            for feature in CODEX_DISABLED_FEATURES {
                command.arg("-c").arg(format!("features.{feature}=false"));
            }
        }
        Provider::Claude => {
            command.args([
                "-p",
                "--tools",
                "",
                "--safe-mode",
                "--output-format",
                "text",
                "--strict-mcp-config",
                "--mcp-config",
                "{\"mcpServers\":{}}",
                "--setting-sources",
                "",
                "--settings",
                "{\"disableAllHooks\":true}",
                "--disable-slash-commands",
                "--no-session-persistence",
                "--permission-prompts",
                "none",
            ]);
        }
    }
    if let Some(model) = model {
        command.arg(format!("--model={model}"));
    }
    if provider == Provider::Codex {
        command.arg("-");
    }
    let cwd = temporary.join("workspace");
    command
        .current_dir(&cwd)
        .env("PWD", &cwd)
        .env_remove("OLDPWD")
        .process_group(0);
    for key in [
        "RABI_REPO_PATH",
        "RABI_WORKSPACE_PATH",
        "RABI_WORKSPACE",
        "RABI_BIN",
    ] {
        command.env_remove(key);
    }
    command
}

pub(super) fn run(
    provider: Provider,
    workspace: &Path,
    prompt: &str,
    model: Option<&str>,
) -> Result<String, Failure> {
    let binary =
        crate::provider::resolve_binary_in(std::env::var_os("PATH").as_deref(), &[provider.name()])
            .ok_or("classifier:provider-not-found")?;
    let boundary = Boundary::new().map_err(|_| "classifier:temporary-directory")?;
    let signals = Signals::install().map_err(|_| "classifier:signal-handler")?;
    let temporary = Temporary::new()?;
    let input = temporary.0.join("prompt.txt");
    fs::write(&input, prompt).map_err(|_| "classifier:prompt-write")?;
    let answer = temporary.0.join("answer.json");
    let mut command = command(provider, &binary, &temporary.0, &answer, model);
    command.stdin(File::open(input).map_err(|_| "classifier:prompt-read")?);
    let captured_answer = match provider {
        Provider::Codex => {
            command.stdout(Stdio::null());
            None
        }
        Provider::Claude => {
            let (file, stdout) =
                provider_failure::capture_answer(&answer).map_err(|_| "classifier:answer-write")?;
            command.stdout(stdout);
            Some(file)
        }
    };
    command.stderr(Stdio::piped());
    let diagnostic_input = Input {
        prompt,
        ..Input::default()
    };
    boundary.prepare(&mut command);
    let mut process = Process(
        command
            .spawn()
            .map_err(|error| Failure::launch("classifier:launch-failed", error, workspace))?,
    );
    let mut stderr = Stderr::attach(&mut process).map_err(|_| "classifier:stderr-write")?;
    // Test-only override can shorten the deadline, never extend it or disable it.
    let timeout = std::env::var("RABI_TEST_CLASSIFIER_TIMEOUT_MS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .filter(|value| *value > 0)
        .map(Duration::from_millis)
        .unwrap_or(TIMEOUT)
        .min(TIMEOUT);
    let started = Instant::now();
    loop {
        if signals.interrupted() {
            return Err("classifier:interrupted".into());
        }
        if started.elapsed() >= timeout {
            drop(process);
            return Err(stderr.timed_out("classifier:timeout", diagnostic_input, workspace));
        }
        stderr.drain().map_err(|_| "classifier:stderr-read")?;
        if let Some(code) = process.exit_code().map_err(|_| "classifier:wait-failed")? {
            if code != 0 {
                drop(process);
                let fallback_answer = captured_answer
                    .as_ref()
                    .map_or(Answer::Codex(&answer), Answer::Captured);
                return Err(stderr.exited(
                    "classifier:non-zero-exit",
                    "classifier:auth-failed",
                    code,
                    fallback_answer,
                    diagnostic_input,
                    workspace,
                ));
            }
            break;
        }
        if fs::metadata(&answer).is_ok_and(|metadata| metadata.len() > ANSWER_BYTES) {
            return Err("classifier:answer-too-large".into());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    // Kill any surviving descendants before reading a finalized answer.
    drop(process);
    let mut bytes = Vec::new();
    provider_failure::open_answer(&answer)
        .map_err(|_| "classifier:missing-answer")?
        .take(ANSWER_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "classifier:answer-read")?;
    if bytes.len() as u64 > ANSWER_BYTES {
        return Err("classifier:answer-too-large".into());
    }
    String::from_utf8(bytes).map_err(|_| "classifier:invalid-answer-encoding".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn observing_exit_keeps_the_leader_waitable_until_group_cleanup() {
        for (script, success) in [
            ("exit 0", true),
            ("exit 7", false),
            ("kill -TERM $$", false),
        ] {
            let mut command = Command::new("sh");
            command.args(["-c", script]).process_group(0);
            let process = Process(command.spawn().expect("Spawn fixture leader"));
            let pid = process.0.id() as libc::pid_t;
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                if let Some(observed) = process
                    .exit_code()
                    .expect("Observe leader")
                    .map(|code| code == 0)
                {
                    assert_eq!(observed, success);
                    break;
                }
                assert!(Instant::now() < deadline, "Fixture leader did not exit");
                std::thread::sleep(Duration::from_millis(10));
            }
            // A second observation succeeds only while the zombie is unreaped.
            assert_eq!(
                process.exit_code().unwrap().map(|code| code == 0),
                Some(success)
            );
            drop(process);
            let mut status = 0;
            // SAFETY: pid identifies the fixture child; status is writable.
            assert_eq!(
                unsafe { libc::waitpid(pid, &mut status, libc::WNOHANG) },
                -1
            );
            assert_eq!(
                std::io::Error::last_os_error().raw_os_error(),
                Some(libc::ECHILD)
            );
        }
    }
}
