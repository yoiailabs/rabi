//! Store identity and notes in the linked checkout's Git administration
//! directory. They cannot appear in a commit and retire with the checkout.
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{git, utf8, Error, Repository, Result};

const RECORD: &str = "phantom.json";
pub const NOTE_LIMIT: usize = 64 * 1024;

pub(crate) fn validate_base(base: &str) -> Result<()> {
    if base.is_empty() || base.chars().any(char::is_control) {
        return Err(Error::Invalid(
            "Expected a nonempty base branch without control characters".into(),
        ));
    }
    Ok(())
}

pub(crate) fn validate_note(note: &str) -> Result<()> {
    if note.len() > NOTE_LIMIT
        || note
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
    {
        return Err(Error::Invalid(
            "Expected a UTF-8 note up to 64 KiB without terminal control characters".into(),
        ));
    }
    Ok(())
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Workspace {
    pub name: String,
    pub base: String,
    pub branch: String,
    pub path: PathBuf,
    pub note: String,
}

pub(crate) fn branch_name(path: &std::path::Path, name: &str) -> Result<String> {
    let id = path
        .file_name()
        .and_then(|s| s.to_str())
        .and_then(|s| s.strip_prefix("phantom-"))
        .filter(|s| s.len() == 12 && s.chars().all(|c| c.is_ascii_alphanumeric()))
        .ok_or_else(|| Error::Refused("Invalid workspace record ID".into()))?;
    Ok(format!("phantom/{name}-{id}"))
}

pub(crate) fn validate_name(name: &str) -> Result<()> {
    if name.len() > 128
        || name.starts_with('-')
        || name.contains("..")
        || name
            .split('/')
            .any(|s| s.is_empty() || s.starts_with('.') || s.ends_with('.') || s.ends_with(".lock"))
        || !name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | '/'))
    {
        return Err(Error::Invalid(
            "Invalid workspace name; use letters, digits, '-', '_', '.', or '/' (up to 128 bytes)"
                .into(),
        ));
    }
    Ok(())
}

// `ls-files -v --stage -z` separates the header from the raw name with
// just the first tab. Never construct filesystem paths from index data.
fn removal_index(raw: &[u8]) -> Result<HashMap<&[u8], &[u8]>> {
    let invalid = || Error::Refused("Cannot verify workspace index".into());
    let mut tracked = HashMap::new();
    for record in raw.split_inclusive(|&b| b == 0) {
        let record = record.strip_suffix(b"\0").ok_or_else(invalid)?;
        let mut parts = record.splitn(2, |&b| b == b'\t');
        let header = parts.next().ok_or_else(invalid)?;
        let name = parts.next().ok_or_else(invalid)?;
        // Lowercase tags are assume-unchanged; S is skip-worktree.
        if matches!(header.first(), Some(b'a'..=b'z' | b'S')) {
            return Err(Error::Refused("The index may hide edits (assume-unchanged or skip-worktree); inspect with git ls-files -v".into()));
        }
        let mode = header.split(|&b| b == b' ').nth(1).ok_or_else(invalid)?;
        if !header.starts_with(b"H ")
            || !header.ends_with(b" 0")
            || !matches!(mode, b"100644" | b"100755" | b"120000" | b"160000")
            || name
                .split(|&b| b == b'/')
                .any(|s| matches!(s, b"" | b"." | b".."))
            || tracked.insert(name, mode).is_some()
        {
            return Err(invalid());
        }
    }
    Ok(tracked)
}

// Status can omit nested .git files, special nodes and the contents of
// uninitialized gitlinks. Walk real directories only, without opening files.
fn check_workspace_files(root: &Path, tracked: &HashMap<&[u8], &[u8]>) -> Result<()> {
    // With core.symlinks=false Git checks out the link target as a regular
    // file. The fresh-index check still verifies its contents against HEAD.
    let symlinks_as_files = tracked.values().any(|&mode| mode == b"120000")
        && git::probe(root, &["config", "--bool", "--get", "core.symlinks"])?.as_deref()
            == Some("false");
    let mut pending = vec![root.to_owned()];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            let path = entry.path();
            let relative = path
                .strip_prefix(root)
                .map_err(|_| Error::Refused("Cannot verify workspace file location".into()))?;
            let name = relative.as_os_str().as_encoded_bytes();
            if name == b".git" && kind.is_file() {
                continue; // The validated root gitfile, not a nested .git.
            }
            match tracked.get(name).copied() {
                None if kind.is_dir() => pending.push(path),
                Some(b"100644" | b"100755") if kind.is_file() => (),
                Some(b"120000") if kind.is_symlink() || (symlinks_as_files && kind.is_file()) => (),
                Some(b"160000") if kind.is_dir() => {
                    if fs::read_dir(&path)?.next().transpose()?.is_some() {
                        return Err(Error::Refused(format!(
                            "Workspace contains files in gitlink {relative:?}; inspect before removing"
                        )));
                    }
                }
                _ => return Err(Error::Refused(format!(
                    "Workspace contains untracked or unexpected files at {relative:?}; inspect before removing"
                ))),
            }
        }
    }
    Ok(())
}

impl Repository {
    pub(crate) fn lock(&self) -> Result<File> {
        let guard = File::open(&self.common)?;
        guard.lock()?;
        Ok(guard)
    }

    pub(crate) fn admin(&self, ws: &Workspace) -> Result<PathBuf> {
        let id = ws
            .path
            .file_name()
            .ok_or_else(|| Error::Refused("Invalid workspace path".into()))?;
        Ok(self.common.join("worktrees").join(id))
    }

    // Check both sides: a stale record, moved checkout or copied .git file
    // must never redirect a named command into another working directory.
    fn validate(&self, ws: &Workspace) -> Result<PathBuf> {
        let invalid = || {
            Error::Refused(format!(
                "Workspace {:?} no longer matches its Git registration",
                ws.name
            ))
        };
        let admin = self.admin(ws)?;
        let gitfile = ws.path.join(".git");
        if !ws.path.is_absolute()
            || !ws
                .path
                .parent()
                .is_some_and(|p| p.ends_with("phantom/workspaces"))
            || ws.path.canonicalize().ok().as_ref() != Some(&ws.path)
            || admin.canonicalize().ok().as_ref() != Some(&admin)
            || !fs::symlink_metadata(&gitfile).is_ok_and(|m| m.is_file())
        {
            return Err(invalid());
        }
        // Since Git 2.48 a worktree may have a relative backlink.
        let backlink = fs::read_to_string(admin.join("gitdir")).map_err(|_| invalid())?;
        let back = admin.join(backlink.strip_suffix('\n').unwrap_or(&backlink));
        if back.canonicalize().ok().as_ref() != Some(&gitfile) {
            return Err(invalid());
        }
        let identity = git::run(
            &ws.path,
            &[
                "rev-parse",
                "--path-format=absolute",
                "--show-toplevel",
                "--git-common-dir",
                "--absolute-git-dir",
            ],
        )
        .map_err(|_| invalid())?;
        if identity
            != format!(
                "{}\n{}\n{}",
                utf8(&ws.path)?,
                utf8(&self.common)?,
                utf8(&admin)?
            )
        {
            return Err(invalid());
        }
        Ok(admin)
    }

    pub(crate) fn save(&self, ws: &Workspace) -> Result<()> {
        validate_base(&ws.base)?;
        let admin = self.validate(ws)?;
        let mut tmp = tempfile::NamedTempFile::new_in(&admin)?;
        serde_json::to_writer(&mut tmp, ws)?;
        tmp.flush()?;
        tmp.as_file().sync_all()?;
        tmp.persist(admin.join(RECORD)).map_err(|e| e.error)?;
        Ok(())
    }

    pub fn list(&self) -> Result<Vec<Workspace>> {
        let directory = self.common.join("worktrees");
        if directory.is_symlink() {
            return Err(Error::Refused(
                "Unexpected symlink in workspace records directory".into(),
            ));
        }
        let entries = match fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e.into()),
        };
        let mut records = Vec::new();
        for entry in entries {
            let entry = entry?;
            if !entry.file_type()?.is_dir()
                || !entry
                    .file_name()
                    .as_encoded_bytes()
                    .starts_with(b"phantom-")
            {
                continue;
            }
            let path = entry.path().join(RECORD);
            let metadata = match fs::symlink_metadata(&path) {
                Ok(metadata) => metadata,
                Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                Err(e) => return Err(e.into()),
            };
            let invalid = || Error::Refused(format!("Invalid workspace record at {path:?}"));
            if !metadata.is_file() || metadata.len() > 512 * 1024 {
                return Err(invalid());
            }
            let ws: Workspace = serde_json::from_slice(&fs::read(&path)?).map_err(|_| invalid())?;
            if self.admin(&ws)? != entry.path()
                || validate_name(&ws.name).is_err()
                || validate_note(&ws.note).is_err()
                || validate_base(&ws.base).is_err()
                || branch_name(&ws.path, &ws.name)? != ws.branch
            {
                return Err(invalid());
            }
            records.push(ws);
        }
        records.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(records)
    }

    // Pin the resolved checkout against removal, releasing the repository
    // lock before waiting on stdin or a child process.
    fn lease(&self, name: &str) -> Result<(Workspace, File)> {
        let _guard = self.lock()?;
        let ws = self.find(name)?;
        let lease = File::open(self.admin(&ws)?)?;
        lease.lock_shared()?;
        Ok((ws, lease))
    }

    pub fn update_note_from(
        &self,
        name: &str,
        append: bool,
        input: impl FnOnce() -> Result<String>,
    ) -> Result<Workspace> {
        let (original, _lease) = self.lease(name)?;
        let text = input()?;
        self.write_note(name, text, append, Some(&original.path))
    }

    pub fn update_note(&self, name: &str, text: String, append: bool) -> Result<Workspace> {
        self.write_note(name, text, append, None)
    }

    fn write_note(
        &self,
        name: &str,
        text: String,
        append: bool,
        leased_path: Option<&Path>,
    ) -> Result<Workspace> {
        let _guard = self.lock()?;
        // Git can bypass our lease. Check the original ID, but use the latest note.
        let mut ws = self.find(name)?;
        if leased_path.is_some_and(|path| path != ws.path) {
            return Err(Error::Refused(format!(
                "Workspace {name:?} changed while reading the note"
            )));
        }
        if append && !ws.note.is_empty() {
            if !ws.note.ends_with('\n') {
                ws.note.push('\n');
            }
            ws.note.push_str(&text);
        } else {
            ws.note = text;
        }
        validate_note(&ws.note)?;
        self.save(&ws)?;
        Ok(ws)
    }

    pub fn remove(&self, name: &str, dry_run: bool) -> Result<Workspace> {
        let _guard = self.lock()?;
        let ws = self.find(name)?;
        if self.root.starts_with(&ws.path) {
            return Err(Error::Refused(
                "Cannot remove the current workspace; run from another checkout".into(),
            ));
        }
        let admin = self.admin(&ws)?;
        let exclusive = File::open(&admin)?;
        exclusive
            .try_lock()
            .map_err(|_| Error::Refused(format!("Workspace {name:?} is in use")))?;
        if admin.join("locked").try_exists()? {
            return Err(Error::Refused(format!("Workspace {name:?} is locked")));
        }
        for marker in [
            "index.lock",
            "HEAD.lock",
            "MERGE_HEAD",
            "MERGE_AUTOSTASH",
            "NOTES_MERGE_PARTIAL",
            "NOTES_MERGE_REF",
            "NOTES_MERGE_WORKTREE",
            "REVERT_HEAD",
            "CHERRY_PICK_HEAD",
            "BISECT_START",
            "rebase-merge",
            "rebase-apply",
            "sequencer",
            "modules",
        ] {
            let path = admin.join(marker);
            let metadata = match fs::symlink_metadata(&path) {
                Ok(metadata) => metadata,
                Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                Err(e) => return Err(e.into()),
            };
            // Git can leave the empty directory after `notes merge --abort`.
            if marker == "NOTES_MERGE_WORKTREE"
                && metadata.is_dir()
                && fs::read_dir(&path)?.next().transpose()?.is_none()
            {
                continue;
            }
            return Err(Error::Refused(format!(
                "Workspace has Git state ({marker}); inspect before removing"
            )));
        }
        let branch = git::probe(&ws.path, &["symbolic-ref", "--quiet", "HEAD"])?;
        if branch != Some(format!("refs/heads/{}", ws.branch)) {
            return Err(Error::Refused(format!(
                "Expected branch {}; preserve the current work and switch back before removal",
                ws.branch
            )));
        }
        let index = git::run_bytes(&ws.path, &["ls-files", "-v", "--stage", "-z"])?;
        let tracked = removal_index(&index)?;
        // Git's final check alone can silently discard ignored files and
        // depends on the caller's status.showUntrackedFiles setting.
        let changes = git::run(
            &ws.path,
            &[
                "--no-optional-locks",
                "-c",
                "core.quotePath=true",
                "-c",
                "core.ignoreCase=false",
                "status",
                "--porcelain=v1",
                "--untracked-files=normal",
                "--ignored=matching",
                "--ignore-submodules=none",
            ],
        )?;
        if !changes.is_empty() {
            return Err(Error::Refused(format!("Workspace {name:?} contains modified, untracked or ignored files; inspect with phantom exec {name} -- git -c core.ignoreCase=false status --ignored -uall")));
        }
        check_workspace_files(&ws.path, &tracked)?;
        if git::tracked_files_changed(&ws.path)? {
            return Err(Error::Refused(format!(
                "Workspace {name:?} contains modified tracked files despite clean Git status; inspect before removing"
            )));
        }
        if !dry_run {
            git::run(
                &self.root,
                &[
                    "-c",
                    "status.showUntrackedFiles=all",
                    "-c",
                    "core.ignoreCase=false",
                    "worktree",
                    "remove",
                    "--",
                    utf8(&ws.path)?,
                ],
            )?;
        }
        Ok(ws)
    }

    pub fn exec(&self, name: &str, command: &[std::ffi::OsString]) -> Result<u8> {
        use std::os::unix::process::ExitStatusExt;
        let (program, args) = command
            .split_first()
            .ok_or_else(|| Error::Invalid("Missing command".into()))?;
        let (ws, _lease) = self.lease(name)?;
        let status = git::command(&ws.path, program)
            .args(args)
            .env("PWD", &ws.path)
            .env("PHANTOM_WORKSPACE", &ws.name)
            .env("PHANTOM_WORKSPACE_PATH", &ws.path)
            .status()
            .map_err(|source| Error::Launch {
                program: program.clone(),
                source,
            })?;
        Ok(status
            .code()
            .unwrap_or_else(|| 128 + status.signal().unwrap_or(0)) as u8)
    }

    pub fn find(&self, name: &str) -> Result<Workspace> {
        let mut matches = self.list()?.into_iter().filter(|ws| {
            if name == "." {
                ws.path == self.root
            } else {
                ws.name == name
            }
        });
        let ws = matches.next().ok_or_else(|| Error::Missing(name.into()))?;
        if matches.next().is_some() {
            return Err(Error::Refused(format!("Ambiguous workspace {name:?}")));
        }
        self.validate(&ws)?;
        Ok(ws)
    }
}
