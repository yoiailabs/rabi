# Changelog

## Unreleased

### Changed (Breaking)

- Rebuild as `phantom`, a local workspace CLI and bundled reference skill.
  Create, inspect, run commands, write notes and retire a named workspace.
  Use `phantom config set base BRANCH` for a repository default and
  `phantom skill install` to install the manual. See [commands](docs/commands.md).
- Retire rabi's task pipeline, provider sessions, sync, hooks, GitHub operations,
  old CLI/JSON/config contracts and shell integration. No compatibility alias or
  automatic data migration. Use the matching rabi binary for old workspaces.
  Old releases and installer assets are not Phantom builds.
- Point installer downloads and attestation checks at `yoiailabs/phantom`
  following the repository rename.

## v8.2.4 (2026-11-30)

### Added

- Use Codex for `rabi task classify --provider codex` or configure `[classifier]` in the primary checkout's `.rabi.toml` or the base policy. The `classifying` step of `task advance` uses the same settings when it needs a new assessment. Claude remains the default. Codex runs ephemerally in an empty directory with read-only, network and tool restrictions. Classification records identify the selected provider. (#994)

### Fixed

- Repository trust is stored in the user config directory so it can survive a restore that omits local state. Until the config trust file exists, rabi honors the legacy state file. The first trust write saves the updated records to config and leaves the legacy file untouched. (#992)
- `rabi task advance` can clean up a merged task's existing, clean workspace when its branch is at the PR head verified as merged by GitHub, including when the last PR commit was pushed outside rabi before a squash merge. (#991)
- `rabi task review`, `rabi task advance`, and `rabi task classify` report bounded provider failure details, including exit codes and a re-authentication hint for recognizable login failures. (#993)

## v8.2.3 (2026-11-18)

### Fixed

- `rabi task review` accepts prose outside a single nonce frame and Markdown-fenced JSON inside it while retaining strict marker counts, JSON validation and exact-head checks. After two invalid attempts, the blocked event records both static failure codes for diagnosis. Retry `blocked(review_invalid)` with `task review`; it records `review_retry` through `reviewing` without consuming a fix, and still blocks a moved PR head as `diverged`. Other blocked reasons and `task advance` on blocked tasks still refuse. (#982)
- `rabi task merge`, including `--external-review`, records a confirmed merge on the unique matching non-terminal task with its merged head, merge commit and `merged_external` event. Already merged PRs can reconcile the task without another merge call. Recording failures warn without hiding the merge result; run `rabi task advance ID` to finish cleanup. (#983)

## v8.2.2 (2026-11-15)

### Fixed

- `rabi -R <checkout>` uses that checkout when SEL is omitted on `path`, `show`, `handoff show/path`, `task risk`, `task classify`, and `task status`, instead of defaulting to cwd. This applies from outside the repository (previously exit 3 `Workspace '.' not found` when cwd was outside any Git repository, or exit 2 when cwd was inside a different repository) and from another checkout in the same repository (previously the cwd checkout). A `host/owner/repo` or `owner/repo` shorthand uses the primary checkout at the clone-root location. `task merge --dry-run` still defaults omitted SEL to cwd. (#980)

### Changed

- Commands that allow omitted SEL and mutate the workspace (`sync`, `setup`, `set`, `exec`, `handoff add`, and `task merge`) still default it to the current checkout. `run` does so only without `-R`; with `-R`, `run` requires SEL. `remove` and `forget` always require SEL. With `-R`, if cwd is outside any Git repository, omitted-SEL mutating commands exit 2 with a usage error instead of exit 3 `Workspace '.' not found`, and they do not fall back to the selected primary. If cwd is inside a different repository, they already exited 2. When cwd is another checkout in the same repository, they keep using cwd even if `-R` names a different checkout. (#980)
- With `-R`, an explicit `.` selector also exits 2 when cwd is outside the selected repository, including on inspection commands such as `show` and `path`. Previously, when cwd was outside any Git repository, explicit `.` exited 3 (`Workspace '.' not found`). (#980)
- Task lifecycle commands (`task implement`, `task publish`, `task advance`, `task review`) now infer the active task from cwd's branch even when `-R` is set. Previously `-R` made them use the primary checkout's branch. If cwd is outside the selected repository, omitted SEL or explicit `.` exits 2 instead of inferring from the primary. (#980)

## v8.2.1 (2026-11-15)

### Fixed

- `rabi task publish` prefers a single implement commit subject for the PR title, otherwise the first nonempty intent line, trimming long titles at word boundaries with an ellipsis. PR bodies now show sanitized intent and up to 30 commit subjects in a readable generic Summary section instead of JSON strings. (#975)
- `rabi task advance` now reports `remoteBranchDeleted: true` when a failed branch-delete push is followed by confirmation that the remote branch is already absent. A branch that still exists or cannot be inspected continues to report `false`. (#976)
- `task risk`, `task classify`, `task status`, `task merge` and `task approve` accept full task IDs and unique `task_` prefixes of at least six characters. Unknown IDs retain workspace selector fallback; tasks without a live linked workspace report a task-specific error, while GitHub commands can use a recorded PR with existing `pr:N` behavior. (#978)

### Changed

- Clarify that required CI results must be produced by the repository's own workflow after `task publish`, including local scripts that post commit statuses. Advance and merge observe GitHub results without running local CI or sign-off commands; advance waits for missing or pending requirements until `ci_timeout`, while an empty required set still blocks as `no_ci`. (#977)

## v8.2.0 (2026-11-15)

### Added

- `[ci] required` in `.rabi/policy.toml` accepts `{ name, creator }` to require a GitHub commit status from an explicit creator login. Advance and merge preflight evaluate the latest matching status on the current PR head; existing string and `{ name, app }` Check Run requirements keep their behavior. (#972)
- `rabi task new` now creates the reserved branch and linked workspace after publishing the task record, for local text, stdin and `--issue`. Setup, hooks and trust match `rabi create`; matching live workspaces are reused, partial setup retains its retry command, and allocation failures retain the task for recovery with `rabi create <branch> --base <base>`. A remote-tracking branch of the reserved name is refused with `exists_remote` before the record is written. Bulk `task intake` still records tasks only. (#973)

## v8.1.0 (2026-11-14)

### Added

- `rabi task override SEL --tier low|medium|high --note TEXT [--sha <40 hex>]` appends maintainer-only classification corrections without changing task state, approvals or merges. `rabi task tune [--since DUR|DATE] [--dry-run]` uses local evidence and a fresh tool-less Claude session to propose bounded edits to the base classifier document and `AGENTS.md`. Dry runs show the proposal and diff; applied proposals become normal tasks and draft PRs through existing publication checks. Tune never reviews, classifies, approves or merges its proposal; ordinary advance gates remain required. Dry-run previews use unified diffs with small context hunks, and draft PR bodies list sanitized rationale and evidence as readable Markdown within a 24 KiB cap. Tune and override load policy like classification, treating absent or whitespace-only policy files as defaults. (#969)
- `rabi task new --issue N` and `rabi task intake --label L [--limit N] [--dry-run]` import GitHub issues with GET-only permission checks. Authors and the latest label actor require write/maintain/admin access; issue links prevent duplicate tasks. Label names match case-insensitively; unknown or non-user label actors skip as `label_actor_unknown`, separately from `intake_not_permitted` refusals, and a collaborator-permission HTTP 404 denies only that issue. External title/body text is sanitized, keeps its beginning within a 4096-byte cap with a trailing truncation marker, and is nonce-framed in later agent prompts. Intake never launches agents or writes to issues. (#967)
- Read-only `rabi task report [--since DUR|DATE]` aggregates local outcomes, blocked reasons, fix relaunches, review rounds, tier outcomes, completed waits and repeated findings with versioned JSON. Fixes after any failed precheck, including standalone `task publish` prechecks, count as `precheck`. `rabi task events [SEL] [--since DUR|DATE]` exports history as text or JSON lines. (#968)
- `rabi task advance --all [--wait]` processes active tasks sequentially under their existing locks, retaining per-task failures and a documented aggregate exit precedence. Batch wait stops each task when it waits; single-task polling is unchanged. New tasks are reported as non-failing skips with reason `skipped_new`; start them with `task implement` first. (#968)

### Fixed

- All `.rabi/policy.toml` readers share one loader. `task risk`, `task status`, `task approve`, `task review`, `task publish`, standalone `task merge` and the CI step of `task advance` now treat a whitespace-only policy file as the default policy, like classification and landing already did, instead of failing. (#970)
- Post-launch `task implement` Git inspections pin the Git directory and common directory validated before the agent ran. Redirected metadata stops with exit 4 (`refused`), `stopReason: "metadata_changed"` and null post-launch Git facts; command, exit-code and JSON references now document this outcome. (#966)

## v8.0.0 (2026-11-14)

See [Upgrading to v8](https://github.com/yoiailabs/phantom/blob/v8.2.4/docs/upgrading-to-v8.md) for migration steps and the [v8.0.0 release notes](https://github.com/yoiailabs/phantom/blob/v8.2.4/docs/release-notes/v8.0.0.md).

### Added

- Rewrite the English/Japanese READMEs, command reference and agent usage skill for the v8 software-factory flow; add a complete v8 upgrade guide and release notes. (#964)

- `rabi task review [SEL]` reviews the exact verified PR head in a fresh detached checkout with a restricted Codex or Claude reviewer. Primary-checkout `[review]` preferences select provider/model; the default provider is the opposite of the implementer. Strict nonce-framed answers bind atomic records to head/base/merge-base. Passing reviews mark the PR ready and upsert one sanitized findings comment before `classifying`; revisions share the fix budget, signature deduplication and repeated-failure stop. Review output never approves or merges. (#958)

- `rabi task advance [SEL] [--wait] [--ci-timeout DUR]` drives implementation through classification, approval waiting, full merge preflight, merge with `--match-head-commit`, and safe cleanup. Auto-merge requires a policy auto tier and no floor; missing or failed classification requires maintainer approval. Advance posts pending approval once per head and never success. `[factory] approval-timeout` defaults to 24h and returns waiting (exit 10) on expiry. `[merge] delete-branch` defaults to false. Cleanup retains dirty, stashed or unpushed workspaces and local branches. (#957), (#958), (#959)

- `rabi task publish [SEL]` runs trusted committed `[precheck]` commands with stripped credentials, blocks changed checks and base-policy floor paths, then pushes to the recorded URL and creates or reuses a draft PR. Publication disables repository hooks/configuration, never forces, reconciles interrupted pushes/PR creation, and advances to `ci` only for the verified HEAD. (#956)

- `rabi task implement [SEL] [--provider codex|claude] [--timeout DUR] [MESSAGE|-]` runs one foreground implementer in an existing linked task workspace, records launch and Git outcomes, and advances only `new` to `implementing`. Task implementers and the tool-less classifier share credential stripping, empty GitHub CLI configuration, disabled Git credential helpers/prompts and `RABI_AGENT=1`; plain `rabi run` uses the same shared boundary (see breaking changes below). (#955), (#960)

- `rabi task classify [SEL] [--base REF] [--provider claude]` applies the base-commit written policy to committed diffs using one fresh Claude session with all tools disabled (`--tools ""`) and safe flags. Claude is the default and only classifier provider. Deterministic safeguards and classifier failures escalate to high. Exact-head records bind policy/document blobs and are consumed by merge preflight; missing or stale records retain external-review behavior. Repository policies accept `[classifier] doc` and an optional provider. (#953)
- Local `rabi task new|list|show|abandon` bookkeeping stores private task records and append-only transition events outside the repository. Branch reservations, ID prefixes, read-only branch/state mismatch reporting and credential-free push URLs require no GitHub calls, agents or workspace creation. Records use camelCase fields, are published from complete staged directories, and share repository identity validation with handoff memory; unreadable records fail closed with exit 1 and name the task. (#949)
- `rabi task approve SEL --sha <40 hex> [--note TEXT]` posts an exact-head `rabi/approval` status. `rabi task merge [SEL]` gates a head-guarded merge using the same evaluation as `--dry-run`; `--external-review` covers missing review/classification record items. Base-commit policies support `[merge] auto` (low/medium only), `[merge] method` (default squash), and `[approval] approvers`. Every launched provider receives `RABI_AGENT=1`, including resume and `--no-handoff`; approve refuses any nonempty marker as a tripwire. (#950), (#953)
- Read-only `rabi task status [SEL]` and `rabi task merge --dry-run [SEL]` collect paginated GitHub facts through GET APIs and evaluate three-valued merge preflight. Repository risk policies accept `[ci] required` check names with app issuers. Missing/failed checks, inconsistent heads, truncated files, forks, changes requested and unknown mergeability block evaluation; review records remain not evaluated. (#944), (#950), (#953)
- Add `rabi doctor [-R REPO] [--json]` for read-only GitHub diagnostics and workflow file listings for manual review. Doctor does not parse workflow YAML and reports unavailable data as informational findings. (#948)

- `rabi task risk [SEL]` classifies committed changes locally using `.rabi/policy.toml` from the base commit, with path rules, built-in human-review floors, kind tiers, limits, and text/JSON output. (#942)

- Repository `.rabi.toml` supports trusted `[env]` declarations for `run` and `exec`: ordered `path-prepend`, validated `set` variables, and limited HOME/workspace/repository expansion. Declarations always come from the primary checkout, including resume. Loading validates syntax; expansion happens only during application, with clear errors for referenced non-UTF-8 paths. `--no-env` bypasses environment-value validation while retaining TOML/schema parsing; untrusted exec warns and continues without env. Run resolves provider binaries before applying PATH, skips workspace PATH entries and workspace-token set values with `env_workspace_path_skipped`, and reports only retained entries. Exec retains workspace declarations. Reserved variables protect rabi state/configuration and Git repository selection. `trust add` shows escaped `KEY=value` assignments and PATH entries for review; never commit secrets in `[env]`. Hooks keep their existing environment. (#938)

### Fixed

- Landing blocks remote-only PR head movement, non-descendant local heads and dirty re-derivation before an implementer can launch. Standalone `task merge` requires the same event-bound earned review pass as advance unless `--external-review` is supplied. (#959)

- Secret redaction recognizes assignment suffixes and credential prefixes after underscores and punctuation while preserving non-secret diagnostic words and failure fingerprints. Publication and remote branch deletion explicitly disable Git hooks. `remove --keep-branch` retains preservation evidence in JSON and gc text. (#959)

- Review finding bodies are limited to 4096 bytes; redaction expansion that requires a cut has an explicit truncation marker. Secret-pattern redaction requires a non-ASCII-alphanumeric boundary, preserving non-secret diagnostic words and their failure fingerprints. (#959)

- Failure-output normalization preserves plain decimal numbers and hex-letter words; unprefixed hex identifiers require both digits and letters. (#958)

- Task Git reads ignore replace refs and default/inherited grafts. Merge preflight refuses approval when the current base-branch policy differs from the PR base policy or cannot be verified, including auto tiers. Facts expose `baseTipSha`; approval documentation clarifies that statuses bind to commits, not PRs or bases. (#950)

### Changed (Breaking)

- Removed `rabi skill` and `rabi skill list`, including discovery JSON and completions. Migration: inspect provider skill directories directly; `rabi run --skill VALUE` still accepts verbatim instructions. (#960)
- `rabi run --skill` is optional on first and `--fresh` launches; an omitted skill is recorded as an empty string and adds no skill instruction. Migration: omit `--skill` when no additional instruction is needed; resume retains any previously supplied value. (#960)
- Plain `rabi run` parents now share the task credential boundary after repository environment: GitHub tokens, SSH agent/askpass and inherited `GIT_*` are removed, gh configuration is empty, Git credentials/prompts are disabled and environment summaries include only surviving declarations. Migration: run publication through deterministic rabi task commands outside the agent. (#960)
- Codex run parents now use task implement workspace-write restrictions with network/web disabled, approval never, ignored user configuration/rules and narrow local Git metadata grants; Claude run parents disallow push, gh and web tools. Migration: perform remote operations outside parent sessions; keep local edits, checks and commits inside them. (#960)
- Codex run launches verify linked Git metadata before granting write access and refuse redirected pointers or symlinked grant directories. Migration: repair Git worktree registration and metadata directories before retrying. (#960)
- New Cursor sandbox policies have an empty network allowlist instead of GitHub host entries; existing user policies remain unchanged. Migration: review an existing `.cursor/sandbox.json` to remove prior allow entries when desired; use rabi for publication. (#960)
- Removed `rabi repo add|list|show|forget` and the repository registry; existing registry files are ignored and left untouched. Migration: use the current checkout or `-R PATH`, inspect with `show`, and optionally delete old state under `rabi/repos/` and old `projects.json` files. (#961)
- `clone` keeps the ghq-compatible layout but no longer registers repositories or reports registry failures (including partial exit 6). Migration: use its returned `repo.root` or canonical clone name for later commands. (#961)
- `-R/--repo` accepts filesystem paths or canonical `host/owner/repo` (`owner/repo` uses the default host) mapped directly to the clone location, which must exist and match `origin`; registered IDs, bare names, suffix matching, and discovery are removed. Migration: replace IDs/suffixes with a checkout root path or canonical clone name; prefix relative paths with `./`. Subdirectory and `.git` paths are no longer accepted. (#961)
- Removed `list --all-repos` and its JSON `data.repos`; workspace commands inspect only the current or selected repository. Migration: invoke commands separately with `-R` for each repository; per-repository workspace records remain unchanged. (#961)
- Removed `discover-ghq` configuration and automatic ghq discovery; clone-root resolution still honors `ghq.root`, `GHQ_ROOT`, and `~/ghq`. Migration: run `rabi config unset discover-ghq` or delete `discover-ghq` from user config.toml, and use an explicit `-R` path or canonical clone name. Other commands report that the key was removed in v8 until it is deleted. (#961)
- Repository option completion no longer queries a registry or suggests registered names. Migration: enter a filesystem path or canonical clone name after `-R/--repo`. (#961)
- Canonical repository selection and reuse of an existing clone require a matching hosted origin URL; local relative origin paths do not prove hosted identity. Migration: use a filesystem path, or configure the intended hosted `origin` before canonical selection or clone reuse. (#961)
- Renamed the clone-root fallback warning from `repo_discovery` to `clone_root`. Migration: update warning-code consumers to recognize `clone_root`. (#961)

- Older binaries reject repository `.rabi.toml` containing `[review]`; upgrade before declaring reviewer preferences. (#958)

- Older binaries reject repository `.rabi.toml` containing `[factory]`; upgrade before declaring task retry and CI limits. (#957)

- `task publish` requires an HTTPS or SSH push URL matching the GitHub repository independently resolved by `gh` for the task checkout. Local paths, other transports, non-GitHub destinations and repository mismatches block as `destination_not_github` before pushing. (#956)
- Older rabi binaries reject `.rabi.toml` containing `[precheck]` as an unknown key. Upgrade before adding task prechecks. (#956)
- Classifier providers must support tool-less invocation. Codex classifier support is removed because its CLI cannot currently guarantee this without an injected model catalog; rabi supplies none. Unsupported `task classify --provider` values exit 2, and unsupported `[classifier] provider` values fail policy parsing. (#953)
- `task merge` now attempts a guarded merge unless `--dry-run` is supplied. Approval is evaluated instead of remaining N/A; real merge preflight refusals exit 4. (#950)
- Older rabi binaries reject `.rabi.toml` containing `[env]` as an unknown key. Upgrade binaries before adding the declaration. (#938)

## v7.2.0 (2026-10-27)

### Added

- `rabi handoff show|path|add` stores original tasks and durable notes across parent providers. Recorded workspaces capture intent once, preserve it across `--fresh`, and append later tasks as requests unless identical to intent or the previous request (compared without trailing whitespace). First/fresh launches inject up to 24 KiB; resume injects up to 8 KiB of new foreign notes since the last delivered snapshot (a launch with an observed session id or exit 0), or a full snapshot when the run has none. `--no-handoff` disables memory capture, injection and reminders. `handoff add` trims trailing whitespace before validation and storage. Text `handoff show` preserves multiline notes with indented continuation lines; injected add instructions include a stdin heredoc example. Intent and request capture remain verbatim. (#925)
- Handoff-enabled parents receive only their memory directory through `--add-dir`, plus `RABI_BIN`, `RABI_RUN_ID`, `RABI_RUN_LAUNCH`, `RABI_RUN_PROVIDER` and workspace environment variables. Memory is private XDG state under `repositories/`, bound to workspace id and creation time; remove/gc/forget retain it. Existing run and workspace record storage stays in the git common directory. Injected commands name the launching rabi executable (canonical absolute path when available, shell-quoted when needed); `RABI_BIN` contains the same unquoted path. Executable lookup failure falls back to `rabi`. (#925)
- `rabi run --provider claude` starts and resumes Claude Code parents with requested UUID sessions, enforced auto permission mode, result-derived answers, and INT-first cleanup. Resume follows the recorded provider; Codex remains the default. (#921)
- `rabi run --provider cursor` starts and resumes Cursor CLI parents, with sandbox setup, result-derived answers, session verification, and audit notes for completed tool calls requesting execution outside the sandbox. Provider selection is available on first/fresh runs; resume uses the recorded provider and refuses a different selection before changing state. Codex remains the default. Run summaries include `provider`. (#920)
- `rabi run SEL -- [TASK | -]` launches or resumes a selected workspace without changing directory; `-R/--repo` can select its repository when SEL is supplied. Existing task-only forms retain their meanings. (#914)
- `rabi list` and `rabi show` expose the current parent run state, session id, and latest launch log/answer paths in JSON, with compact run state in text. Run inspection is read-only; stale running records display as stopped, and invalid records produce a warning without failing inspection. (#914)

### Fixed

- `rabi run` now stops and reaps the parent process group as soon as a resumed launch observes a different Codex thread id, after saving the observed launch id. The original session id is retained; the run records an error and exits 1 instead of letting the different conversation keep running. (#916)

## v7.1.0 (2026-10-25)

### Changed (Breaking)

- Removed `rabi workflow list/show/check`, `rabi run start/show` and the YAML workflow engine. Added `rabi run` with one resumable Codex parent per workspace, `--skill`, `--fresh`, and `--timeout`; skills are verbatim prompt instructions. Added independent `rabi skill list` discovery. Older run records and user workflow files are retained. (#908)

### Added

- Added an installable rabi usage skill at `skills/rabi/` for Codex, Claude Code, and Cursor. Install it with `npx skills add yoiailabs/rabi --skill rabi -a codex -a claude-code -a cursor -g -y` and update it with `npx skills update rabi`; see [README.md](https://github.com/yoiailabs/phantom/blob/v8.2.4/README.md#agent-skill). Install the rabi binary separately. (#912)

### Fixed

- `rabi run` now persists the first observed Codex session id while the parent is still running, allowing an interrupted first launch to resume once the id is saved and the Codex session rollout is available. Session observation is best effort; fast exits and final events without a trailing newline are handled by the final log scan. (#910)

## v7.0.0 (2026-10-24)

### Changed

- v7.0.0 is the first v7 release published as a stable (non-prerelease) GitHub release and becomes Latest. The unpinned installer now installs v7.0.0 without `--prerelease`.
- v7 is in beta: rabi is under active development. During the v7 beta, minor releases (7.x) may contain breaking changes, like semver 0.x; patch releases contain fixes only. Breaking changes are listed in this changelog.
- No functional changes since v7.0.0-alpha.11. v7 is a Rust rewrite and is not compatible with v6. The npm package `@phantompane/cli` and Homebrew `phantom` remain on v6.

## v7.0.0-alpha.11 (2026-10-24)

### Changed

- Move the repository to `yoiailabs/rabi`; old repository URLs redirect to the new location. `install.sh` now verifies attestations against `yoiailabs/rabi`. Attestations for v7.0.0-alpha.10 and earlier remain under the old organization; verify them manually with `gh attestation verify <file> --owner phantompane`.

## v7.0.0-alpha.10 (2026-10-24)

### Changed (Breaking)

- Rename the product, command and Cargo package from mabo to **rabi** (ラビ, from "rabbit"). Install from source with `cargo install --git https://github.com/phantompane/phantom --tag <TAG> --locked rabi`, using a tag from the first release containing rabi or later.
- Read and write only rabi paths: user config at `~/.config/rabi` (`$XDG_CONFIG_HOME/rabi`), state at `$XDG_STATE_HOME/rabi` (default `~/.local/state/rabi`), new workspace directories at `$XDG_DATA_HOME/rabi/workspaces` (default `~/.local/share/rabi/workspaces`), and workspace records at `<git-common-dir>/rabi` (normally `.git/rabi`). Repository config is `.rabi.toml`; environment variables are `RABI_*` and the child-process marker is `RABI=1`. Project directory markers and clone staging prefixes are `.rabi-common-dir` and `.rabi-clone-`.
- Release assets are `rabi-v<version>-<os>-<arch>.tar.gz`, containing only `rabi`. `install.sh` accepts only `rabi-` archives. Install v7.0.0-alpha.9 or v7.0.0-alpha.8 with that release's own installer at `https://github.com/phantompane/phantom/releases/download/<TAG>/install.sh`; v7.0.0-alpha.7 and older have no installer.
- No aliases, fallbacks or automatic migration: mabo data, config and environment variables are ignored. Alpha users must move their own configuration and records or recreate them. For default paths, with no existing destination, for example:

  ```sh
  mv ~/.config/mabo ~/.config/rabi
  mv ~/.local/state/mabo ~/.local/state/rabi
  # In each primary checkout (use the Git common directory for linked checkouts):
  mv .git/mabo .git/rabi
  mv .mabo.toml .rabi.toml
  ```

  Adjust paths for XDG overrides. Existing checkout paths saved in records can stay in place. If reusing a project workspace directory in the new default data layout, rename its `.mabo-common-dir` to `.rabi-common-dir`. To relocate checkouts, use `git worktree move`, drop stale records with `rabi forget OLD_PATH`, then record new paths with `rabi adopt NEW_PATH`; moving directories alone leaves Git registrations and saved absolute paths stale. Update scripts, hook commands and shell integration to use rabi and `RABI_*`.

## v7.0.0-alpha.9 (2026-10-24)

### Changed

- The product is now named mabo, and the Cargo package is `mabo`. Install from source with `cargo install --git https://github.com/phantompane/phantom --tag <TAG> --locked mabo`.
- **Breaking:** `install.sh` supports only `mabo-v<version>-<os>-<arch>.tar.gz` archives. v7.0.0-alpha.8 must be installed with its own `install.sh` at `https://github.com/phantompane/phantom/releases/download/v7.0.0-alpha.8/install.sh`; v7.0.0-alpha.7 and older have no installer and must be installed manually. Pinned installs require exactly one valid checksum entry for the expected archive; unpinned installs consider only releases with the `mabo-` archive for the platform.

### Removed

- Legacy storage compatibility was removed: data, state, config and metadata live only under `mabo/` paths, and legacy `maboroshi/` directories, `worktrees.json` / `projects.json` stores and old worktree layouts are no longer read or migrated.
- Compatibility shims for retired commands, flags, config keys, hook keys and environment variables were removed; retired commands, flags and keys now fail as ordinary unknown input, and retired environment variables receive no special handling.

## v7.0.0-alpha.8 (2026-10-22)

### Added

- `install.sh` installs and updates `mabo` with an exact version pin. Unpinned installs select stable v7 releases; prereleases require a pin or explicit opt-in. The installer always verifies SHA-256, optionally verifies GitHub artifact attestations, and replaces the binary atomically without sudo, prompts, or shell profile edits. It requires `curl`, and every network call has a time limit.
- Release assets now include `SHA256SUMS` and `install.sh`, with GitHub artifact attestations for the archives, checksum file, and installer.

### Changed

- Linux release binaries are now static musl builds, supporting Alpine and older glibc distributions; previously they required glibc 2.34+. Asset names are unchanged.

## v7.0.0-alpha.7 (2026-10-22)

### Added

- `remove` and `gc --merged` now accept GitHub merged PR evidence after local preservation checks fail. Linked PRs require a verified repository and a merged head equal to or containing the local tip; ancestry uses existing objects only. Partial clones (`extensions.partialClone` configured or any remote with `promisor=true`) require an exact tip match and skip PR object and ancestry probes on every Git version. Unlinked branches require exactly one merged PR with the same head name and exact tip. Bounded, non-prompting `gh` queries are cached per command; uncertainty keeps the local verdict. Plans use the same checks, and item `preservationReason` plus text details identify merged PR proof. GitHub Enterprise hosts on plain HTTP or a non-default port cannot prove a merged PR yet; their branches are kept.

### Breaking changes

This release redesigns the Rust `mabo` CLI around workspaces. Update scripts written for alpha.6 before upgrading. The installed binary remains `mabo`.

- Creation is unified under `create --branch`, `--pr`, `--issue`, and `--detach`. The old `attach`, `github`/`gh`, and create-time `--exec` interfaces are removed. `create --pr` and `--issue` now resolve GitHub sources using authenticated `gh`.
- Use `show`, `path`, and `set` for inspection and intent; use `repo`, `config`, and `trust add|remove|list` for the outer commands. `-R/--repo` replaces `-p/--project`. Removed commands and flags exit 2 with migration hints rather than acting as aliases.
- `remove` replaces `delete`. Working-file loss (`--discard-changes`) and deleting unpreserved history (`--delete-unpreserved-branch`) are separate permissions. Branches are deleted only when preservation is proven; otherwise they stay with a warning. Ignored files are clean and are deleted with the checkout, including nested Git repositories inside ignored directories. Populated submodules or retained submodule data still require `--discard-changes`.
- `sync` selects the current workspace by default. Advancing primary is explicit with `--main`; `--all` selects every workspace. Auto rebases unpublished work and merges published work; `--rewrite-published` permits a published rebase without selecting that strategy. Sync checks fetch destinations before any fetch or integration, including in dry runs.
- Machine output uses the schema 2 envelope and the shared exit table below. Workspace keys and exported environment variables use workspace vocabulary. Ownership, `lastUsedAt`, internal locks, and `MABO_OPERATION_LOCK` are removed.
- Hooks are `[hooks] setup` and `pre-remove`. Copy sources are always the primary checkout. `create --no-setup` skips copying and hooks; rerun preparation with `setup`. State is imported on the first write, and new workspace directories use `workspaces/`; existing directories stay in place.

### Migration from alpha.6

`B` marks an incompatible change. “Migrated” describes automatic state/config migration; “new” is additive. Unchanged flags listed under a renamed command still require changing the command name. See [README.md](https://github.com/yoiailabs/phantom/blob/v8.2.4/README.md) for current examples and the full JSON contract.

| Old (alpha.6) | New | Breaking |
|---|---|---|
| `create [name]` | `create [NAME]` | B: flags change |
| `create --base REF` | `create --base REF` | — |
| `create --owner X` / `attach --owner` / `gh checkout --owner` | Removed (record intent with `--purpose`) | B |
| `create --purpose/--pr/--issue` | `--purpose` still records intent; `--pr` selects the PR head; `--issue` looks up the issue, deriving `issues/N` and its title when used alone | B: PR/issue flags now resolve GitHub sources through `gh` |
| `create --copy-file P` | `create --copy-file P` (passed through to setup) | — |
| `create --no-hooks` | `create --no-setup` | B |
| `create -x/--exec CMD` | `create NAME …` then `exec NAME -- CMD` (name the new workspace; a bare `exec -- CMD` runs in the current checkout) | B (removed) |
| `create --json` | `--json` (envelope schema 2) | B |
| `attach B` / `attach remote/B` | `create --branch B` / `create --branch remote/B` | B |
| `github checkout N` (PR) / `gh checkout N` | `create --pr N` | B |
| `github checkout N` (issue) | `create --issue N` | B |
| `github checkout N --base X` | `create --issue N --base X` | B |
| `list` | `list` (primary checkout included, `kind`) | B (output) |
| `list --no-default` | `list --kind workspace` | B |
| `list --names` | `list --names` | — |
| `list --owner X` | Removed | B |
| (none) | `list --all-repos`, `list --paths`, `list --kind` | new |
| `where NAME` | `path NAME` | B |
| `where NAME --json` | `show NAME --json` | B |
| `delete N…` | `remove N…` | B |
| `delete -f` | `remove --discard-changes` and/or `--delete-unpreserved-branch` | B |
| `delete --current` | `remove .` | B |
| `delete --keep-branch` | `remove --keep-branch` | B: command renamed; flag retained |
| `delete --no-hooks` | `remove --no-hooks` | B: command renamed; flag retained |
| `sync` (in the main checkout) | `sync` (same as `--main`) | — |
| `sync` (in a workspace: also ff'd the default branch) | `sync` (that workspace only); `sync . --main` advances the primary too | B |
| `sync N…` | Same | — |
| `sync --mine` | Removed (`sync` in the workspace, or name it) | B |
| `sync --all` (ownership-based scope) | `sync --all` (every workspace) | B |
| `sync --no-default` | (default) | B |
| `sync --rebase / --merge` | Same (+ `--auto`) | — |
| `sync --rebase --force` | `sync --rebase --rewrite-published` | B |
| `sync --keep-conflicts` | Same | — |
| `sync --json` (`schema:1`) | Envelope schema 2 | B |
| `gc` | `gc` (plan) | — |
| `gc --apply` | `gc --apply` | — |
| `gc -f/--force` | `remove … --discard-changes` per target | B (removed) |
| `gc --merged / --orphaned` | Same | — |
| `gc --pr` | `gc --closed-pr` | B |
| `gc --older-than D` (lastUsedAt, a criterion) | `gc --older-than D` (createdAt, a narrowing filter) | B (meaning) |
| `gc --owner X` | Removed | B |
| `gc --keep-branch` / `gc --no-hooks` | Same | — |
| `trust [path]` / `trust --yes` | `trust add [REPO]` | B |
| `trust --list` | `trust list` | B |
| `untrust [path]` | `trust remove [REPO]` | B |
| `exec NAME CMD…` | `exec NAME -- CMD…` (`--` required, NAME optional) | B |
| `meta set N --owner X` | Removed | B |
| `meta set N --purpose/--pr/--issue/--base` | `set N …` | B |
| `preferences get/set/remove K` | `config get/set/unset K` | B |
| config keys `worktrees-directory` / `root` / `ghq-discovery` | `workspace-root` / `clone-root` / `discover-ghq` | Migrated: old file keys warn and still work; rewritten on the next config write; new names win |
| config keys `keep-branch` / `directory-name-separator` | Ignored with warnings and removed on the next config write; use the `--keep-branch` flag for retirement | B |
| `version` command / `-v` | `--version` / `-v` (only the command is dropped) | B |
| `clone …` | Same | output only |
| `project add/list/remove` | `repo add/list/forget` (+ `repo show`) | B |
| `project list --json` (v2) | `repo list --json` (envelope) | B |
| `-p/--project` | `-R/--repo` | B |
| env `MABO_NAME` / `MABO_PATH` / `MABO_ROOT_PATH` | `MABO_WORKSPACE` / `MABO_WORKSPACE_PATH` / `MABO_REPO_PATH` | B |
| env `MABO_AGENT_ID` | Removed (no longer sets an owner or non-interactive mode; agents use `--no-input` / `MABO_NO_INPUT=1`, or run without a stdin/stderr TTY) | B |
| env `MABO_TRUST_ALL` / `CI` | Same | — |
| (none) | `MABO_OUTPUT`, `MABO_NO_INPUT`, `MABO_WORKSPACE_ID` | new |
| `.mabo.toml [hooks] post-create` / `pre-delete` | `[hooks] setup` / `pre-remove` (the old keys give an error with a rename hint) | B |
| `.worktreeinclude` (copied from where the command runs) | Same file (copied from the primary checkout) | B (source) |
| `worktrees.json` v1 | `workspaces/<id>.json` schema 2 (imported automatically) | Migrated |
| `$XDG_DATA_HOME/maboroshi/worktrees/` | `…/workspaces/` for new workspaces only | — |
| Exit codes 2 = not found, 3 = validation/unpushed, 4 = not a repo | 0 success, 1 operational failure, 2 usage/ambiguous, 3 not found/not a repo, 4 safety refusal, 5 conflict, 6 partial | B |
| Repo operation lock (infinite wait), metadata lock, registry lock, `MABO_OPERATION_LOCK` | Removed; atomic per-record writes (same-record concurrent updates use the last write) | B (behavior) |

### Additional behavior and commands

- `show [SEL]`, `path [SEL]`, `set [SEL]`, `setup [SEL]`, and `exec [SEL] -- COMMAND` default to `.`. Selectors also accept absolute paths or paths starting with `./` or `../`, plus recorded `pr:N`, `issue:N`, and PR/issue URLs. Ambiguous selectors exit 2; missing selectors exit 3. Inspection and exec do not rewrite or import records.
- `setup` copies ignored matches without overwriting target files, then runs trusted setup hooks. Setup state is shared across workspace results: pending, running, ok, failed, skipped, unknown, or observed interrupted. Failed create preparation leaves the checkout and exits 6 with a retry hint preserving the source checkout and copy patterns. `--reuse` never retries setup. `setup/remove --source-checkout PATH` preserves hook configuration when retrying from another checkout of the same repository.
- `adopt PATH` records an existing linked checkout without copying or hooks, with unknown creation details. `forget SEL...` drops only records and preserves checkout files, branches, and Git registrations.
- `remove --dry-run` is read-only and runs no hooks. All selectors are preflighted: one unknown selector aborts the entire removal with exit 3 `not_found`, including dry runs. A completed removal drops its record, so repeating the original command can exit 3. `alreadyGone:true` requires a record and/or an eligible Git registration; a branch alone is insufficient.
- A partial removal exits 6 and returns one exact `error.details.retryCommand` (also printed as “Retry with”). Fix the cause and run that command in bash or zsh: it selects only unfinished paths and preserves permission flags, output mode, and hook source. A branch deletion failure after checkout removal keeps the branch with `branchKeptReason:"delete_failed"`, a warning, and Git's error in `detail`; this alone exits 0 and is not retried.
- Branch preservation requires an independent common-directory ref. Squash/rebase checks compare complete tree-entry transitions (paths, modes, full before/after object IDs) against non-merge commits on the base first-parent history, with distinct evidence in order for rebased commits. Textual patch IDs, a retiring branch's own ref, detached HEAD, and bare commit IDs are insufficient. Uncertain history stays.
- `gc` plans by default and requires `--apply` to mutate. With no criteria, it enables merged, closed-PR, and orphaned checks; age only narrows by `createdAt` and excludes unknown creation times. Dirty/unpreserved candidates are skipped with targeted remove hints. Ignored files follow the same clean rule as remove/list/show. Repeating `gc --apply` is safe.
- `sync --dry-run` fetches involved remotes, but changes no checkout, index, local branch, or workspace record. Unknown future commit IDs are null. Combined plans use the tips planned for primary and earlier workspaces; unknown planned bases propagate a dependency explanation. JSON is `{plan,items,main}`; `integrated` replaces `merged`, and items expose strategy and rewrite permission sources separately.
- Before fetching, sync refuses positive fetch refspecs writing outside `refs/remotes/`, including explicit tag destinations and mirrors (exit 4 `refused`). Missing/empty destinations are allowed; negative exclusions do not override the refusal. Visible symbolic refs under `refs/remotes/` or `refs/tags/` pointing outside `refs/remotes/` are also refused. Dangling symbolic refs omitted by Git enumeration are a known detection limit. Normal Git pruning, automatic tag following, and configured remote HEAD behavior remain in effect.
- Publication checks include observed remote-tracking refs, configured fetch destinations, and upstreams, including independent local refs and destinations of remotes not fetched by this sync. Personal `sync.strategy` and `sync.rewrite-published` belong in user config, never `.mabo.toml`.
- `completions bash|zsh|fish` generates commands and flags from `help-data.json`, querying `command mabo list --names` for workspace selectors. `shell-init bash|zsh|fish` defines only the `mabo cd [SEL] [-R REF]` helper. Load completions separately; zsh requires `compinit`. Both commands emit raw scripts, ignore `MABO_OUTPUT`, and reject explicit JSON or missing/unknown shells with exit 2.
- `help --json` exposes the complete help contract under `data`, including `schemaVersion:2`, exit codes and error codes. `--version --json` keeps the application version in `data.version`. `exec` keeps the child's output, stdin and exit status; script-producing commands and exec ignore `MABO_OUTPUT` and reject explicit JSON.

### Exit codes

| Exit | Meaning |
|---|---|
| 0 | Success (including gc plans with protected candidates) |
| 1 | Operational failure |
| 2 | Usage error or ambiguous selector |
| 3 | Target or repository context not found |
| 4 | Safety refusal |
| 5 | Sync conflict (restored by default; retained with `--keep-conflicts`) |
| 6 | Partial completion after persistent changes |

The JSON envelope remains `{schema:2,command,ok,data,warnings,error}`. Failures retain partial data; `error` has `code`, `message`, and optional `details`. Standalone exec preserves child statuses.
