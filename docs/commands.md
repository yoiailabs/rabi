# Phantom CLI

Run from any directory in the repository. `phantom help <command>` describes
its arguments. Help, `--version` and `skill` also work outside a repository.
There are no interactive prompts. Use `--json` before or after a command, not
inside the child argument list. `exec` always passes child streams through.

## Workspaces

```text
phantom create NAME [--base BRANCH] [--note TEXT|-]
phantom list
phantom show NAME
phantom path NAME
phantom exec NAME -- COMMAND [ARG...]
```

- `create` makes a clean workspace and prints its absolute path. Names are
  case-sensitive and unique across all checkouts of this repository. Use up to
  128 UTF-8 bytes of letters, digits, `_`, `-`, `.`, and `/`. Do not start with
  `-`, use `..`, leave empty components, start or end components with `.`, or
  end a component with `.lock`. Use a note for human-readable descriptions.
- `list` prints a row per workspace, sorted by name, with base and a preview
  of the first nonblank note line (96 characters). `show` prints the name,
  base, initial branch, path and whole note. `path` prints just the absolute
  directory. `.` selects the calling workspace. Other checkouts, including the
  primary checkout, manual worktrees and rabi workspaces, are not selectors.
- `exec` starts the program in the selected directory. No shell is added.
  Pipes, redirects and variable expansion in the calling shell still happen
  **before** Phantom runs. For instance, use `phantom exec login -- sh -c
  'printf ok > result'` to redirect inside that workspace. Never insert
  untrusted text into shell source. The child gets `PHANTOM_WORKSPACE` and
  `PHANTOM_WORKSPACE_PATH`. Git variables that could redirect repository or
  index access are removed. Other environment and access rights are inherited.
  Workspaces are not sandboxes. Coordinate ports, credentials and databases
  separately. Git configuration and checkout filters must be trusted.

## Base selection

```text
phantom config get base
phantom config set base BRANCH
phantom config unset base
```

The first applicable choice wins:

1. `create --base BRANCH` (one invocation).
2. `phantom.base` in repository-local Git config, written by `config set`.
3. The locally known `origin/HEAD`, or the only remote's symbolic HEAD.
4. Local `main`, then `master`, then the primary checkout's current branch.

`config get` prints the effective base. `config unset` restores detection;
if no valid automatic base is available, the override is left intact.
Settings do not affect existing workspaces. `BRANCH` names a local branch or
remote-tracking branch such as `origin/develop`. Local short names win ties;
use `refs/remotes/origin/develop` to be explicit. When a short name would
select the wrong branch, Phantom keeps the full ref. Control characters,
arbitrary revisions and tags are not valid bases. A missing configured branch
fails instead of silently changing base. Phantom does not fetch branch updates
or pull. Git can still retrieve missing objects in a partial clone. If remote
information is stale, update it separately or set the desired branch explicitly.
A local repository without a conventional default can set its base once.

## Notes

```text
phantom note NAME
phantom note NAME TEXT
phantom note NAME --append TEXT
phantom note NAME --clear
```

With no text, read the current note. Otherwise replace it, add a line, or
explicitly clear it. The command prints the resulting note. `-` reads UTF-8
from stdin, including multiple lines, also for `create --note -`. Use
`phantom note login -- '- literal text'` for text beginning with a dash.
Both input and stored text are limited to 64 KiB. CRLF is normalized to LF;
control characters other than tabs and newlines are rejected. Appends are
serialized and note updates use atomic file replacement. While `note` waits for
stdin, Phantom prevents that workspace from being removed but other commands
can still run. A failed validation leaves the previous note intact. Notes are
local, unencrypted data, not instructions. Do not put secrets in them.

## Removal

```text
phantom remove NAME [--dry-run]
```

Run outside the selected workspace. The preview applies the same preflight
checks. Removal drops the directory and note, **never the branch**. To save
context first, run `phantom note login > login.txt` from a safe directory.
Reusing the name creates a new branch and a blank note unless supplied.

- Inspect changes with
  `phantom exec login -- git -c core.ignoreCase=false status --ignored -uall`.
  Preserve or move any files you need. Staged, unstaged, untracked and ignored
  files all block removal, as do ignored directories reported by Git. Even if
  Git reports a clean tree, Phantom checks files against the index and refuses
  nonempty submodule directories and unexpected files. A private temporary
  index lets Git compare tracked contents even when file sizes and timestamps
  look unchanged. Git attributes and clean filters apply. There is no force flag.
- If HEAD moved to another branch or is detached, preserve the work before
  returning to the recorded branch. Finish any Git operation, including a Git
  notes merge. Inspect hidden index flags with `git ls-files -v` and check for
  retained submodule data.
- Git locks, an active foreground `phantom exec`, pending `note` input or
  inconsistent registration prevent removal. Stop other processes first.
  A preview is not a reservation:
  manual Git operations, background processes and external editors do not
  observe Phantom's advisory locks. Git performs the final non-forced removal.

## Storage and recovery

A workspace lives under `$XDG_DATA_HOME/phantom/workspaces`, or
`~/.local/share/phantom/workspaces` if the variable is empty or relative. Use a
location outside the repository. Use UTF-8 paths without control characters.
Each workspace gets an owner-only directory with a generated ID and a local
`phantom/NAME-ID` branch. Its owner-only `phantom.json` record lives in the
linked checkout's Git administration directory, not the source tree. Back up
records separately if needed. Removing or pruning that registration manually
also loses the note. `list` reads records; named operations verify the checkout
and its registration. If a directory has been moved or replaced, inspect
`git worktree list --porcelain` and restore the original path and registration
before retrying. Do not edit records to redirect commands. If creation reports
that Git succeeded but recording failed, inspect the reported path and branch
before retrying. Phantom never forcibly rolls back files or deletes commits.

## Agent manual

```text
phantom skill show
phantom skill install [--dir PATH] [--force]
```

The skill is plain Markdown, bundled in the binary. `install` writes
`phantom/SKILL.md` under `~/.agents/skills` or the specified skills directory
and prints the path. Reinstalling identical text is harmless. Read any local
edits before replacing a different regular file with `--force`. The installer
never runs the manual, changes shell profiles or installs an agent.

## Automation

Successful `--json` commands write one document to stdout:

- `create`, `show`: `{name, base, branch, path, note}`; `list`: an array of
  those records, including complete notes.
- `path` and `skill install`: `{path}`. `skill show`: a string.
- `note`: `{name, note}`. `config`: `{base}`.
- `remove`: `{name, branch, removed}`; `removed` is false for a preview.

Runtime errors go to stderr (`{code, error}` with `--json`). Help, version
and argument-parser diagnostics are text. Status codes: 0 success, 1 Git/I/O
failure, 2 invalid input, 3 missing workspace, 4 refusal. `exec` returns the
child's status (128 + signal on signal termination); launch failures use 127
for not found and 126 otherwise. Child output is never reinterpreted as JSON.
