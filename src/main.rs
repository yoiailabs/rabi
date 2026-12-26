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

use std::io::{self, Read, Write};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use phantom::{Repository, Result};
use serde_json::json;

/// Named workspaces for coding agents.
#[derive(Parser)]
#[command(name = "phantom", version = concat!("v", env!("CARGO_PKG_VERSION"), "+dev", env!("PHANTOM_BUILD")))]
struct Cli {
    /// Print JSON instead of text. Child streams from exec always pass through.
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Action,
}

#[derive(Subcommand)]
enum Action {
    /// Create a workspace and print its absolute path.
    Create {
        name: String,
        /// Start from this local or remote-tracking branch instead of the default.
        #[arg(long, value_name = "BRANCH")]
        base: Option<String>,
        /// Record why this workspace exists. Use - to read stdin.
        #[arg(long, value_name = "TEXT")]
        note: Option<String>,
    },
    /// Run COMMAND in a workspace with the original arguments and standard streams.
    Exec {
        name: String,
        #[arg(last = true, required = true, num_args = 1.., value_name = "COMMAND")]
        command: Vec<std::ffi::OsString>,
    },
    /// List this repository's workspaces in name order.
    List,
    /// Inspect a workspace by name, or use . inside it.
    Show { name: String },
    /// Read a note, or replace it with TEXT (use - to read stdin).
    Note {
        name: String,
        text: Option<String>,
        /// Add a line instead of replacing the note.
        #[arg(long, requires = "text")]
        append: bool,
        /// Erase the entire note.
        #[arg(long, conflicts_with_all = ["text", "append"])]
        clear: bool,
    },
    /// Print only the workspace directory.
    Path { name: String },
    /// Remove a clean workspace and its note, keeping its branch and commits.
    Remove {
        name: String,
        /// Check safety and preview the removal without changing anything.
        #[arg(long)]
        dry_run: bool,
    },
    /// Read or set this repository's default base branch.
    #[command(subcommand)]
    Config(Config),
    /// Print or install the bundled agent manual (no repository needed).
    #[command(subcommand)]
    Skill(Skill),
}

#[derive(Subcommand)]
enum Skill {
    /// Print the bundled SKILL.md.
    Show,
    /// Write phantom/SKILL.md under a skills directory.
    Install {
        /// Skills directory (default: ~/.agents/skills).
        #[arg(long, value_name = "PATH")]
        dir: Option<std::path::PathBuf>,
        /// Replace an existing, different regular SKILL.md file.
        #[arg(long)]
        force: bool,
    },
}

#[derive(Subcommand)]
enum Config {
    /// Print the effective base branch.
    Get {
        #[arg(value_parser = ["base"])]
        key: String,
    },
    /// Set the base for future workspaces in this repository.
    Set {
        #[arg(value_parser = ["base"])]
        key: String,
        branch: String,
    },
    /// Restore automatic base detection.
    Unset {
        #[arg(value_parser = ["base"])]
        key: String,
    },
}

fn note_input(mut value: String) -> Result<String> {
    if value == "-" {
        value.clear();
        io::stdin()
            .take(phantom::NOTE_LIMIT as u64 + 1)
            .read_to_string(&mut value)
            .map_err(|e| phantom::Error::Invalid(format!("Cannot read note: {e}")))?;
    }
    if value.len() > phantom::NOTE_LIMIT {
        return Err(phantom::Error::Invalid(
            "Maximum note input is 64 KiB".into(),
        ));
    }
    if value.is_empty() {
        return Err(phantom::Error::Invalid(
            "Empty note; use --clear to erase it".into(),
        ));
    }
    Ok(value.replace("\r\n", "\n"))
}

fn reply(json: bool, data: &impl serde::Serialize, text: impl FnOnce() -> String) -> Result<u8> {
    let body = if json {
        serde_json::to_string(data)?
    } else {
        text()
    };
    let mut out = io::stdout().lock();
    write!(out, "{body}")?;
    if !body.is_empty() && !body.ends_with('\n') {
        writeln!(out)?;
    }
    out.flush()?;
    Ok(0)
}

fn run(cli: Cli) -> Result<u8> {
    let json = cli.json;

    match cli.command {
        Action::Skill(Skill::Show) => reply(json, &phantom::skill::TEXT, || {
            phantom::skill::TEXT.to_owned()
        }),
        Action::Skill(Skill::Install { dir, force }) => {
            let path = phantom::skill::install(dir, force)?;
            reply(json, &json!({"path":path}), || path.display().to_string())
        }
        Action::Config(action) => {
            let repo = Repository::open()?;
            let base = match action {
                Config::Get { .. } => repo.base()?,
                Config::Set { branch, .. } => repo.set_base(&branch)?,
                Config::Unset { .. } => repo.unset_base()?,
            };
            reply(json, &json!({"base":base}), || base)
        }
        Action::Note {
            name,
            text,
            append,
            clear,
        } => {
            let repo = Repository::open()?;
            let ws = match text {
                Some(text) if text == "-" => {
                    repo.update_note_from(&name, append, || note_input(text))?
                }
                Some(text) => repo.update_note(&name, note_input(text)?, append)?,
                None if clear => repo.update_note(&name, String::new(), false)?,
                None => repo.find(&name)?,
            };
            reply(json, &json!({"name":ws.name, "note":ws.note}), || ws.note)
        }
        Action::Create { name, base, note } => {
            let ws = Repository::open()?.create(
                &name,
                base.as_deref(),
                note.map(note_input).transpose()?.unwrap_or_default(),
            )?;
            reply(json, &ws, || ws.path.display().to_string())
        }
        Action::Exec { name, command } => Repository::open()?.exec(&name, &command),
        Action::Remove { name, dry_run } => {
            let ws = Repository::open()?.remove(&name, dry_run)?;
            let action = if dry_run { "Would remove" } else { "Removed" };
            reply(
                json,
                &json!({"name":ws.name, "branch":ws.branch, "removed": !dry_run}),
                || format!("{action} {} (keeping branch {})", ws.name, ws.branch),
            )
        }
        Action::List => {
            let entries = Repository::open()?.list()?;
            reply(json, &entries, || {
                entries
                    .iter()
                    .map(|ws| {
                        let line = ws
                            .note
                            .lines()
                            .map(str::trim)
                            .find(|s| !s.is_empty())
                            .unwrap_or("");
                        let mut chars = line.chars();
                        let mut purpose: String = chars.by_ref().take(96).collect();
                        if chars.next().is_some() {
                            purpose.push('…');
                        }
                        let purpose = purpose.replace('\t', " ");
                        format!("{}\t{}\t{}\n", ws.name, ws.base, purpose)
                    })
                    .collect()
            })
        }
        Action::Path { name } => {
            let ws = Repository::open()?.find(&name)?;
            reply(json, &json!({"path":ws.path}), || {
                ws.path.display().to_string()
            })
        }
        Action::Show { name } => {
            let ws = Repository::open()?.find(&name)?;
            reply(json, &ws, || {
                format!(
                    "{}\nBase: {}\nBranch: {}\nPath: {}\nNote: {}",
                    ws.name,
                    ws.base,
                    ws.branch,
                    ws.path.display(),
                    ws.note
                )
            })
        }
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let json = cli.json;
    match run(cli) {
        Ok(status) => ExitCode::from(status),
        Err(phantom::Error::Io(e)) if e.kind() == io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(err) => {
            let msg = if json {
                json!({"code":err.code(), "error":err.to_string()}).to_string()
            } else {
                format!("phantom: {err}")
            };
            let _ = writeln!(io::stderr().lock(), "{msg}");
            ExitCode::from(err.code())
        }
    }
}
