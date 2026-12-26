//! The installed file is a byte-for-byte copy of the bundled manual.
use std::fs;
use std::io::Write;
use std::path::PathBuf;

use crate::{Error, Result};

pub const TEXT: &str = include_str!("../skills/phantom/SKILL.md");

pub fn install(dir: Option<PathBuf>, force: bool) -> Result<PathBuf> {
    let root = match dir {
        Some(dir) => {
            let dir = crate::resolve_destination(&std::env::current_dir()?.join(dir))?;
            fs::create_dir_all(&dir)?;
            dir.canonicalize()?
        }
        None => {
            let home = crate::resolve_destination(&crate::home()?)?;
            crate::child_dir(&crate::child_dir(&home, ".agents")?, "skills")?
        }
    };
    let directory = crate::child_dir(&root, "phantom")?;
    let path = directory.join("SKILL.md");
    crate::utf8(&path)?;
    match fs::symlink_metadata(&path) {
        Ok(meta) => {
            if !meta.is_file() {
                return Err(Error::Refused(
                    "Expected SKILL.md to be a regular file".into(),
                ));
            }
            if meta.len() == TEXT.len() as u64 && fs::read(&path)? == TEXT.as_bytes() {
                return Ok(path);
            }
            if !force {
                return Err(Error::Refused(
                    "A different skill exists; review before using --force".into(),
                ));
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        Err(e) => return Err(e.into()),
    }
    let mut temp = tempfile::NamedTempFile::new_in(&directory)?;
    temp.write_all(TEXT.as_bytes())?;
    temp.as_file().sync_all()?;
    if force {
        temp.persist(&path)
    } else {
        temp.persist_noclobber(&path)
    }
    .map_err(|e| e.error)?;
    Ok(path)
}
