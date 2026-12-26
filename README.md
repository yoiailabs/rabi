# Phantom

Give each coding task a name, a clean directory and a note explaining why it
exists. Run commands by name without leaving your current directory. Phantom
uses Git worktrees underneath; it does not launch agents, open PRs or merge code.

[日本語](README.ja.md) · [CLI reference](docs/commands.md) · [Agent skill](skills/phantom/SKILL.md)

## Build from source

This is an **unreleased** rebuild. Published rabi binaries and older Phantom
packages are different tools. Use Git 2.44+ and Rust (pinned in
`rust-toolchain.toml`) on macOS or Linux. From this checkout:

```sh
cargo build --locked
export PATH="$PWD/target/debug:$PATH"
phantom help
```

## One workspace per task

In a repository with at least one commit:

```sh
phantom create login --note 'Investigate a timeout after sign-in'
phantom exec login -- git status --short
phantom note login --append 'Only reproducible after token refresh'
phantom list
phantom show login
phantom path login
```

`create` prints an absolute path. `exec` forwards the exact arguments after
`--`, standard streams and exit status. A workspace separates files, not
credentials or processes. Only run commands you trust.

The first nonblank line of the note appears in `list`. Read it with
`phantom note login`, replace it with `phantom note login 'New purpose'` or
pipe text into `phantom note login -`. Notes are local and never part of a
commit. Use `.` inside a workspace, e.g. `phantom note .`. Use
`phantom list --json` for the full records.

## Choose a base

Phantom uses the locally recorded default branch without refreshing remote
refs. In a partial clone, Git may download missing objects during checkout.
If the repository has a `develop` branch, you can override the base once or
set it for future workspaces in that repository:

```sh
phantom config get base
phantom create preview --base develop
phantom config set base develop
phantom config unset base
phantom remove preview
```

## Clean up

Save any note you still need, then run from outside the workspace:

```sh
phantom remove login --dry-run
phantom remove login
```

Removal deletes the directory and note but **keeps the branch and commits**.
It refuses changed, untracked or ignored files, including `.env`, as well as
an active `phantom exec`. [Safety and recovery](docs/commands.md#removal).

## Agent skill

```sh
phantom skill show
phantom skill install
```

This writes the bundled CLI manual to `~/.agents/skills/phantom/SKILL.md`.
Use `phantom skill install --dir "$HOME/.claude/skills"` for a different
skills directory. No agent login, GitHub account or download is required.

## Transition from rabi

The `phantom` CLI does not import, modify or remove rabi's records. Finish
older tasks with the matching [rabi version](https://github.com/yoiailabs/rabi/tree/v8.2.4).
See the [changelog](CHANGELOG.md), [contributing guide](CONTRIBUTING.md) and [MIT license](LICENSE).
