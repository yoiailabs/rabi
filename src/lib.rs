#![cfg_attr(
    not(test),
    deny(
        clippy::disallowed_macros,
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::todo,
        clippy::unimplemented,
        clippy::unreachable,
    )
)]

mod git;
pub mod skill;
mod workspace;

pub use workspace::{Workspace, NOTE_LIMIT};

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Invalid(String),
    #[error("Workspace {0:?} not found")]
    Missing(String),
    #[error("{0}")]
    Refused(String),
    #[error("Invalid workspace record: {0}")]
    Record(#[from] serde_json::Error),
    #[error("Cannot execute {program:?}: {source}")]
    Launch {
        program: std::ffi::OsString,
        source: std::io::Error,
    },
    #[error("Git failed: {0}")]
    Git(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

impl Error {
    pub fn code(&self) -> u8 {
        match self {
            Self::Invalid(_) => 2,
            Self::Missing(_) => 3,
            Self::Refused(_) => 4,
            Self::Launch { source, .. } if source.kind() == std::io::ErrorKind::NotFound => 127,
            Self::Launch { .. } => 126,
            _ => 1,
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;

pub struct Repository {
    root: PathBuf,
    common: PathBuf,
}

fn data_home() -> Result<PathBuf> {
    if let Some(path) = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
    {
        return Ok(path);
    }
    Ok(home()?.join(".local/share"))
}

// The user chooses a root (HOME, XDG_DATA_HOME, or --dir). Do not follow
// symlinks in the components Phantom adds underneath it.
fn child_dir(root: &Path, name: &str) -> Result<PathBuf> {
    use std::os::unix::fs::DirBuilderExt;
    let path = root.join(name);
    if let Err(err) = fs::DirBuilder::new().mode(0o700).create(&path) {
        if err.kind() != std::io::ErrorKind::AlreadyExists {
            return Err(err.into());
        }
        if !fs::symlink_metadata(&path)?.is_dir() {
            return Err(Error::Refused(format!(
                "Expected a real {name} directory, not a link or file"
            )));
        }
    }
    Ok(path)
}

fn home() -> Result<PathBuf> {
    env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or_else(|| Error::Invalid("Set HOME to an absolute path".into()))
}

struct Base {
    reference: String,
    label: String,
}

fn base_candidates(base: &str) -> Vec<String> {
    if base.starts_with('-') || base == "HEAD" {
        Vec::new()
    } else if base.starts_with("refs/heads/") || base.starts_with("refs/remotes/") {
        vec![base.to_owned()]
    } else {
        vec![format!("refs/heads/{base}"), format!("refs/remotes/{base}")]
    }
}

fn utf8(path: &Path) -> Result<&str> {
    path.to_str()
        .filter(|s| !s.chars().any(char::is_control))
        .ok_or_else(|| Error::Invalid("Expected a UTF-8 path without control characters".into()))
}

// Validate the destination before making even empty directories in a checkout.
fn resolve_destination(path: &Path) -> Result<PathBuf> {
    utf8(path)?;
    for parent in path.ancestors() {
        if parent.try_exists()? {
            let suffix = path
                .strip_prefix(parent)
                .map_err(|_| Error::Invalid("Invalid path".into()))?;
            if suffix
                .components()
                .any(|c| c == std::path::Component::ParentDir)
            {
                return Err(Error::Invalid(
                    "Cannot resolve .. below a missing directory".into(),
                ));
            }
            let resolved = parent.canonicalize()?.join(suffix);
            utf8(&resolved)?;
            return Ok(resolved);
        }
    }
    Err(Error::Invalid("Cannot resolve destination".into()))
}

impl Repository {
    pub fn open() -> Result<Self> {
        let root = git::run(&env::current_dir()?, &["rev-parse", "--show-toplevel"])?;
        let common = git::run(
            Path::new(&root),
            &["rev-parse", "--path-format=absolute", "--git-common-dir"],
        )?;
        let root = fs::canonicalize(root)?;
        let common = fs::canonicalize(common)?;
        utf8(&root)?;
        utf8(&common)?;
        Ok(Self { root, common })
    }

    pub fn set_base(&self, branch: &str) -> Result<String> {
        let base = self.resolve_base(Some(branch))?;
        git::run(
            &self.root,
            &[
                "config",
                "--local",
                "--replace-all",
                "phantom.base",
                &base.reference,
            ],
        )?;
        Ok(base.label)
    }

    pub fn unset_base(&self) -> Result<String> {
        let base = self.resolve_base(Some(&self.automatic_ref()?))?;
        if self.configured_base()?.is_some() {
            git::run(
                &self.root,
                &["config", "--local", "--unset-all", "phantom.base"],
            )?;
        }
        Ok(base.label)
    }

    fn configured_base(&self) -> Result<Option<String>> {
        git::probe(&self.root, &["config", "--local", "--get", "phantom.base"])
    }

    pub fn base(&self) -> Result<String> {
        Ok(self.resolve_base(None)?.label)
    }

    fn default_ref(&self) -> Result<String> {
        if let Some(base) = self.configured_base()? {
            return Ok(base);
        }
        self.automatic_ref()
    }

    fn automatic_ref(&self) -> Result<String> {
        if let Some(reference) = git::probe(
            &self.root,
            &["symbolic-ref", "--quiet", "refs/remotes/origin/HEAD"],
        )? {
            return Ok(reference);
        }
        // `git clone -o upstream` creates upstream/HEAD rather than origin/HEAD.
        let remotes = git::run(&self.root, &["remote"])?;
        let mut names = remotes.lines();
        if let (Some(remote), None) = (names.next(), names.next()) {
            if let Some(reference) = git::probe(
                &self.root,
                &[
                    "symbolic-ref",
                    "--quiet",
                    &format!("refs/remotes/{remote}/HEAD"),
                ],
            )? {
                return Ok(reference);
            }
        }
        for reference in ["refs/heads/main", "refs/heads/master"] {
            if self.has_ref(reference)? {
                return Ok(reference.into());
            }
        }
        git::probe(&self.common, &["symbolic-ref", "--quiet", "HEAD"])?
            .ok_or_else(|| Error::Invalid("No default branch; choose a base branch".into()))
    }

    fn has_ref(&self, reference: &str) -> Result<bool> {
        Ok(git::probe(&self.root, &["show-ref", "--verify", "--quiet", reference])?.is_some())
    }

    fn base_label(&self, reference: &str) -> Result<String> {
        let short = reference
            .strip_prefix("refs/heads/")
            .or_else(|| reference.strip_prefix("refs/remotes/"))
            .unwrap_or(reference);
        // Only shorten if no higher-priority branch would win on replay.
        for candidate in base_candidates(short) {
            if candidate == reference {
                return Ok(short.to_owned());
            }
            if self.has_ref(&candidate)? {
                break;
            }
        }
        Ok(reference.to_owned())
    }

    fn resolve_base(&self, requested: Option<&str>) -> Result<Base> {
        let default;
        let base = if let Some(base) = requested {
            base
        } else {
            default = self.default_ref()?;
            &default
        };
        workspace::validate_base(base)?;
        for reference in base_candidates(base) {
            if git::probe(&self.root, &["check-ref-format", &reference])?.is_some()
                && self.has_ref(&reference)?
            {
                let label = self.base_label(&reference)?;
                return Ok(Base { reference, label });
            }
        }
        Err(Error::Invalid(format!(
            "Unknown base branch {base:?}; use --base with an existing branch"
        )))
    }

    pub fn create(&self, name: &str, base: Option<&str>, note: String) -> Result<Workspace> {
        workspace::validate_name(name)?;
        workspace::validate_note(&note)?;
        let _guard = self.lock()?;
        if self.list()?.iter().any(|ws| ws.name == name) {
            return Err(Error::Refused(format!("Workspace {name:?} already exists")));
        }
        let Base { reference, label } = self.resolve_base(base)?;
        // Use the exact ref's object, even in a checkout with a same-named tag.
        let start = git::run(&self.root, &["show-ref", "--verify", "--hash", &reference])?;
        let data = resolve_destination(&data_home()?)?;
        let target = data.join("phantom/workspaces");
        // Other checkouts' paths or lock reasons need not be UTF-8.
        use std::os::unix::ffi::OsStrExt;
        let registered = git::run_bytes(&self.root, &["worktree", "list", "--porcelain", "-z"])?;
        if target.starts_with(&self.common)
            || registered
                .split(|&b| b == 0)
                .filter_map(|s| s.strip_prefix(b"worktree "))
                .any(|path| target.starts_with(std::ffi::OsStr::from_bytes(path)))
        {
            return Err(Error::Refused(
                "Choose an XDG_DATA_HOME outside this repository's checkouts".into(),
            ));
        }
        fs::create_dir_all(&data)?;
        if data.canonicalize()? != data {
            return Err(Error::Refused(
                "The workspace root changed during creation".into(),
            ));
        }
        let directory = child_dir(&child_dir(&data, "phantom")?, "workspaces")?;
        // Do not let TempDir recursively delete a partially created checkout.
        use std::os::unix::fs::PermissionsExt;
        let path = tempfile::Builder::new()
            .permissions(fs::Permissions::from_mode(0o700))
            .prefix("phantom-")
            .rand_bytes(12)
            .tempdir_in(directory)?
            .keep();
        let branch = workspace::branch_name(&path, name)?;
        if let Err(err) = git::run(
            &self.root,
            &[
                "worktree",
                "add",
                "--quiet",
                "--no-track",
                "-b",
                &branch,
                "--",
                utf8(&path)?,
                &start,
            ],
        ) {
            let _ = fs::remove_dir(&path);
            return Err(err);
        }
        let ws = Workspace {
            name: name.into(),
            base: label,
            branch,
            path,
            note,
        };
        self.save(&ws).map_err(|error| Error::Refused(format!(
            "Created checkout at {} but could not record it: {error}. Inspect it with git worktree list.", ws.path.display()
        )))?;
        Ok(ws)
    }
}
