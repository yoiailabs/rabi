# Commands

[README](../README.md) · [Commands](commands.md) · [JSON](json.md)

The command and option tables below come from [`help-data.json`](../help-data.json). Use `rabi help COMMAND` for current text help or `rabi help --json` for the complete machine-readable contract. Syntax uses `[optional]`, `A|B` for alternatives, and `…`/`...` for repetition; syntax lines are not shell scripts.

rabi drives a software-factory task lifecycle on ordinary Git workspaces. Agents implement, check and commit locally; deterministic commands publish draft PRs, verify CI, collect restricted reviews, classify risk, gate merges and clean up. Maintainers alone record approval. Workspaces and parent sessions remain available independently. Rabi does not provide operating-system access control or isolate processes, ports, databases or credentials.

## Task lifecycle

Start with `rabi task new`, which records the task and creates its reserved branch's linked workspace, and launch `rabi task implement` once. Workspace setup, hooks and trust match `rabi create <branch> --base <base>`; a live matching workspace is reused. If workspace creation fails, the task record is kept; recover with `rabi create <branch> --base <base>`. Then `rabi task advance` drives one step, or `--wait` continues through implementation → precheck → publish (draft PR) → CI → review → ready → classify → approval/auto-merge → cleanup. The [quick start](../README.md#quick-start) includes the base-committed configuration required before the first task. Bare `rabi task` prints help; it is not a launch command.

Task lifecycle commands (`implement`, `publish`, `advance`, `review`) take task IDs/unique prefixes, or omit SEL/use `.` for the unique active task on the current branch. With `-R`, omitted SEL or `.` requires cwd inside the selected repository (usage exit 2 otherwise); explicit IDs and `advance --all` select tasks in that repository. `task show` and `task abandon` require an ID. Assessment and PR commands (`risk`, `classify`, `status`, `approve`, `merge`) take workspace selectors or task IDs/unique prefixes; `status`, `approve` and `merge` also accept `pr:N` without a workspace record. See each command below.

| State | Who acts | Guard → next state | Stops or recovery |
|---|---|---|---|
| `new` | Rabi creates checkout; operator runs `task implement` to launch agent | Trusted linked checkout on reserved branch → `implementing` | Primary/missing checkout or untrusted repository refuses; `advance` cannot start `new` |
| `implementing` | Local implementer; `advance` checks commits | Clean descendant commit beyond last evaluated head → `prechecking`; otherwise launch an attempt | No clean new commit → `no_progress`; failed launch → `provider_failed` |
| `prechecking` | Rabi runs committed checks | Base-matching precheck table, all checks pass, clean unchanged HEAD → `publishing` | Failed check → `implementing`; changed checks → `precheck_changed`; missing tool → `environment` |
| `publishing` | Rabi pushes and creates/reuses draft PR | Verified GitHub destination, no floor changes, safe remote ancestry, PR head equals checked HEAD → `ci` | `floor_changed`, `destination_not_github`, `diverged`; interrupted publication is reconciled on retry |
| `ci` | CI runs; rabi reads fresh facts | Latest matching required Check Runs or commit statuses all succeed on exact head → `reviewing` | Pending/missing checks wait; empty requirements → `no_ci`; deadline → `ci_timeout`; failures/conflicts → `implementing` |
| `reviewing` | Restricted reviewer in fresh detached checkout | Exact-head valid pass without important findings → `ready` | Revise → `implementing`; two invalid answers → `review_invalid`; oversized diff → `review_diff_too_large`; moved head → `diverged` |
| `ready` | Rabi reconciles earned review pass | Event-bound pass remains valid; mark PR ready and upsert findings comment → `classifying` | Missing/replaced pass → `review_pass_invalid`; reviewer never approves |
| `classifying` | Tool-less classifier; deterministic rabi safeguards | Valid assessment in policy auto set with no floor → `merging`; otherwise → `awaiting_approval` | Missing/failed/uncertain assessment is high; mismatched checkout → `record_mismatch`; changed valid head → `implementing` |
| `awaiting_approval` | Configured maintainer approves; rabi polls | Latest success `rabi/approval` from allowed issuer on exact head → `merging` | Pending approval/approval timeout returns 10; valid new head or changes requested → `implementing`; inconsistent checkout → `record_mismatch` |
| `merging` | Rabi reruns full preflight and guarded merge | Current-head CI, policy freshness, earned review, classification, approval and mergeability pass → `merged` | Failed/incomplete preflight → `merge_preflight`; unverified merge outcome → `merge_failed` |
| `merged` | Rabi safely cleans up on advance | Terminal; after `task merge`, run `rabi task advance ID` to finish cleanup; repeat advance may retry retained cleanup | Keep dirty, stashed, unpushed or unsafe checkout and all local branches; remote deletion requires policy opt-in |
| `blocked` | Human inspects reason/events | Advance refuses; `task review` retries only `review_invalid` → `reviewing`; `task merge` can record a verified merged PR | Inspect failure codes and retry `review_invalid` with `task review ID`; other reasons require explicit recovery; do not edit records or loop advance |
| `abandoned` | Operator records abandonment | Terminal; no further transitions | Abandon leaves files, branches and remote state intact |

Failure-driven implementation retries share `[factory] fix-budget` (default 3). Exhaustion blocks as `budget`; an unchanged consecutive failure fingerprint blocks as `repeated_failure` even after a new commit. CI and review text are untrusted feedback, not instructions granting permissions. Every non-terminal state can be blocked or abandoned; the [store transition table](#local-task-store) lists all legal bookkeeping edges, not a promise of a public recovery command for each edge.

### Blocked reasons

Read `rabi task show ID --json`: compare `data.task.state` with `data.recordedState`, inspect `data.events`, `data.task.advance.fixesUsed`, `data.fixBudget` and `data.fixesRemaining`. A displayed `blocked(record_mismatch)` may be derived without changing the saved state. Waiting is different from blocked: retry waiting tasks when evidence changes; have a human inspect blocked tasks before recovery. All serialized block reasons are listed here, including reasons reserved for evidence/configuration failures.

| Reason | Meaning / next investigation |
|---|---|
| `no_progress` | Attempt produced no clean new commit, or its head-bound repair was already consumed; inspect edits and launch events |
| `repeated_failure`, `budget` | Automatic repair stopped; inspect diagnostics and remaining budget, then revise the approach |
| `no_ci`, `ci_timeout` | Required CI set is empty, or pending CI exceeded its deadline; inspect base policy/check runs |
| `environment`, `provider_failed` | Missing precheck tool or failed provider launch; repair tool availability/login and inspect outcomes |
| `precheck_changed`, `floor_changed` | Protected checks/configuration/workflow paths changed; human inspection/publication is required |
| `destination_not_github`, `diverged` | Recorded destination is invalid/mismatched, or remote/PR head cannot be safely reconciled; inspect destination and ancestry without forcing |
| `review_invalid` | Two failed review attempts; inspect `review.failureCodes` and any `review.failureDetails` in the blocked event with `task show ID --json`, resolve the cause, then run `task review ID` to retry the recorded published head without consuming a fix |
| `review_diff_too_large`, `review_pass_invalid` | Diff over 400 KiB or missing/invalid earned pass; inspect review evidence or split the change |
| `record_mismatch` | Stored state disagrees with local branch/checkout/head; compare displayed and recorded state before acting |
| `merge_preflight`, `merge_failed` | Gate failed, or merge outcome is unverified; inspect gate reasons and fresh read-only PR facts before any remote write |
| `conflict`, `policy_invalid`, `evidence_missing`, `internal` | Conflict, invalid policy, missing evidence or internal failure; inspect event details and repair the underlying cause |

A maintainer records approval with `task approve` outside rabi-launched agents on a full exact SHA. Automation never runs approve, removes `RABI_AGENT` to bypass it, or posts success approval. Auto tiers skip the need for approval; they do not create an automated approval. See [merge preflight](#task-status-and-merge-preflight).

### Exit codes at a glance

| Exit | Meaning |
|---|---|
| 0 | Progress/success; also high risk/classification verdicts and blocked/incomplete dry-run evaluations |
| 1 | Operational failure; precheck failures return to implementation |
| 2 / 3 | Usage or ambiguity / target or repository not found |
| 4 | Safety refusal or blocked/abandoned advance |
| 5 / 6 | Sync conflict / partial completion after persistent changes |
| 10 | Waiting for required CI or maintainer approval, including approval timeout |
| 124 / 130 | Agent timeout / interruption; provider statuses can also pass through |

Inspect `data` even when `ok:false`; waiting, blocked and partial results retain useful state. [Exit codes](exit-codes.md) describes command-specific exceptions and recovery; [JSON](json.md#task-advance) describes reports. State alone never authorizes a remote write.

## Local task store

The store commands below manage local bookkeeping. They do not launch agents or push. After publishing its record, `task new` creates the reserved branch and linked workspace; bulk `task intake` only records tasks. Local text creation, list, show, report, events and abandon do not call GitHub; `new --issue` and `intake` perform the read-only checks described below. Saved task state is not GitHub evidence: `task status` collects fresh facts, while merge preflight can use the earned review pass bound to a task's `review_passed` event and record digest. Neither a stored state nor a bare pass record authorizes merge.

| Command | Behavior |
|---|---|
| `rabi task new (TEXT\|- \| --issue N) [--branch NAME] [--base REF] [-R REPO] [--json]` | Record local intent or a permitted issue in state `new`, then create its linked workspace |
| `rabi task intake --label L [--limit N] [--dry-run] [-R REPO] [--json]` | Import permitted open labeled issues without launching agents |
| `rabi task list [-R REPO] [--all] [--json]` | List non-terminal tasks; `--all` also includes `merged` and `abandoned` |
| `rabi task show ID [-R REPO] [--json]` | Show the record and events |
| `rabi task report [--since DUR\|DATE] [-R REPO] [--json]` | Aggregate task outcomes, retries, waits and repeated findings without writing |
| `rabi task events [SEL] [--since DUR\|DATE] [-R REPO] [--json]` | Read one task or all task histories; JSON success uses JSON lines |
| `rabi task abandon ID [--reason TEXT] [-R REPO] [--json]` | Transition to `abandoned`; reason defaults to `abandoned` |

ID accepts the full `task_<uuid>` ID or a unique prefix of at least six characters, including the `task_` prefix. Ambiguous or short prefixes exit 2; missing IDs exit 3. Global `-R/--repo` uses ordinary repository selection. Store commands support `--output text|json`; events uses JSON lines on success, and the others use the schema 2 JSON envelope.

A new task's branch defaults to an ASCII slug of its intent with an eight-character UUID suffix. Explicit names must be valid branch names. Creation refuses a local branch, a branch used by any worktree (including an unborn branch), or a branch reserved by another non-terminal task, with exit 2 and no task written. A remote-tracking branch of the same name is refused with exit 4 (`exists_remote`) and no task written. The default base is `origin/<default branch>` and must resolve locally; `--base` can select another local commit-ish. The push remote URL is captured once using `branch.<name>.pushRemote`, `remote.pushDefault`, `branch.<name>.remote`, then `origin`, with Git's push URL rewrites applied. A missing push URL fails creation. URL userinfo and URL query/fragment data are stripped before storage; command errors never include the remote URL.

List entries show ID, derived state, branch and the first intent line. Corrupt records display `blocked(record_mismatch)`; unreadable records display `blocked(internal)`, with warnings, while other entries remain visible. Show includes full intent and event history. List/show derive state without writing: a `new` task with a bound `workspacePath` requires its branch to exist, while an unbound task requires it to be absent locally; every later non-terminal state except `blocked` requires it to exist. A stored `blocked` state keeps its reason, even when no branch was created. Disagreement displays `blocked(record_mismatch)` without replacing the saved state. Terminal states are not derived. Show/abandon report corrupt or unreadable records and events as exit 1 (`failed`), naming the task ID. Creation fails closed with exit 1 and the unreadable task ID when branch reservations cannot be checked. Abandon uses the saved state and refuses both terminal states with exit 2.

The store is `<state_dir>/repositories/<sha256(canonical git common-dir bytes)>/tasks/task_<uuid>/`, where `state_dir` is `$XDG_STATE_HOME/rabi` or `~/.local/state/rabi`. It is shared across linked checkouts of one clone and separate for different clones. Directories are created with mode 0700, files with 0600. The shared repository namespace publishes and validates `repository.json` against the canonical Git common directory for both tasks and handoff memory. Corrupt or mismatched manifests fail with exit 1 without being replaced. Each task has camelCase schema 1 `task.json`, append-only camelCase `events.jsonl`, and a `.lock` file. Writers hold a per-task exclusive file lock (Unix `flock`) through event append and atomic record replacement; creation also holds `tasks/.lock` to serialize branch reservations. New tasks are built in `.staging-<uuid>` directories under `tasks/` and published by renaming only after both files are complete and synced; leftover staging directories are ignored. Readers create no files and acquire no locks. For existing tasks, events are synced before the record is replaced; an interrupted replacement may leave an extra event, and readers may observe a concurrent append before its record replacement. History is never rewritten. See [file formats and states](json.md#local-task-store).

Allowed transitions are defined in one data table in the implementation:

| From | Allowed next states |
|---|---|
| `new` | `implementing`, `blocked`, `abandoned`, `merged` (verified external merge only) |
| `implementing` | `prechecking`, `blocked`, `abandoned`, `merged` (verified external merge only) |
| `prechecking` | `publishing`, `implementing`, `blocked`, `abandoned`, `merged` (verified external merge only) |
| `publishing` | `ci`, `implementing`, `blocked`, `abandoned`, `merged` (verified external merge only) |
| `ci` | `reviewing`, `implementing`, `blocked`, `abandoned`, `merged` (verified external merge only) |
| `reviewing` | `ready`, `implementing`, `blocked`, `abandoned`, `merged` (verified external merge only) |
| `ready` | `classifying`, `blocked`, `abandoned`, `merged` (verified external merge only) |
| `classifying` | `merging`, `awaiting_approval`, `implementing`, `blocked`, `abandoned`, `merged` (verified external merge only) |
| `awaiting_approval` | `merging`, `implementing`, `blocked`, `abandoned`, `merged` (verified external merge only) |
| `merging` | `merged`, `blocked`, `abandoned` |
| `blocked` | Any non-terminal state (including itself), `abandoned`, or `merged` (verified external merge only) |
| `merged`, `abandoned` | None (terminal) |

Creation and abandonment mutate the store directly. `task implement` records launches and advances `new` to `implementing`. `task publish` executes prechecks and publication through `ci`. `task advance` drives implementation, publication, CI, review, classification, approval waiting, merge and safe workspace cleanup. Each new merge still requires fresh remote evidence and the full merge preflight. Only the dedicated `task merge` receipt recorder uses the external-merge edges to `merged`; state never grants permission to merge.

## External issue intake

`rabi task new --issue N [--branch NAME] [--base REF] [--json]` imports a positive issue number from the current or `-R`-selected repository. It conflicts with positional intent and stdin. Rabi resolves the repository with `gh repo view`, then uses explicit GET requests for the issue and its author's collaborator permission. Only `write`, `maintain` or `admin` permits creation; other permissions, including HTTP 404 from the collaborator-permission lookup, refuse with exit 4 (`intake_not_permitted`) before creating state. Other API/authentication failures fail closed with exit 1. Pull requests are refused. The task stores the issue number, author login and canonical issue URL; intent includes the sanitized title, body and URL. Already-linked issues refuse with exit 4 (`exists`), including links on terminal tasks.

`rabi task intake --label L [--limit N] [--dry-run] [--json]` lists open issues with the requested label, excluding PRs, and paginates their issue events. Label names match case-insensitively. The actor who most recently added that label must currently have `write`, `maintain` or `admin` permission. A later removal or missing actor invalidates older additions. No matching label event, or a missing or non-user (for example bot) actor, skips the issue with `label_actor_unknown`; a known actor or author lacking permission skips it with `intake_not_permitted`. The author must also pass the same permission check as `new --issue`. HTTP 404 from either collaborator-permission lookup denies permission for that issue; intake continues with other issues. Issues already linked to any task, including merged or abandoned tasks, are skipped before event queries. The creation lock also prevents concurrent imports from duplicating issue links.

`--limit` defaults to 30, accepts 1..1000 and counts issues examined, including skips. Labels must be nonblank, at most 256 bytes and contain no control characters. Issue/event requests use pages of 100, with a safety limit of 100 pages per enumeration. PR-only issue-list pages do not consume the issue limit. Events must be completely enumerated; exceeding either safety limit fails before creating tasks. All remote evidence is read before local creation. `--dry-run` reports `would_create` items and creates no state, branches, workspaces or agents. Rabi never comments on, labels or closes issues.

Issue titles and bodies remain untrusted data despite permission checks. Terminal/control sequences and recognizable secrets/local paths are sanitized before truncation; each field keeps its beginning and is capped at 4096 UTF-8 bytes, including a trailing `[truncated]` marker when cut at a character boundary. Every later implementer prompt encloses the resulting intent in a fresh, collision-checked nonce frame and forbids issue text from overriding role restrictions. Neither command launches implementation. `task new --issue` creates the linked workspace after publishing the record; bulk `task intake` records tasks only, so create those checkouts with `rabi create <branch> --base <base>`. Start `task implement`, then explicitly run `task advance` as in the lifecycle above. Permission checks precede accepting external text for later agent launches; framing is a prompt safeguard, not operating-system isolation.

```sh
rabi task new --issue 42 --json
rabi task intake --label ready --limit 20 --dry-run --json
rabi task intake --label ready --limit 20 --json
```

## Task report and events

`rabi task report [--since DUR|DATE] [--json]` reads all task records and append-only events in the current repository, including terminal tasks. It reports current/final state counts, historical and current blocked reasons, fix relaunches per task and by cause (`precheck`, `ci`, `conflict`, `review`, `changes-requested`, or `unknown`), review rounds, classification tiers versus auto-merged/awaited-approval outcomes, completed approval/CI waits and time to merge. The top 20 repeated review findings use path plus a normalized body hash, with one sanitized example of at most 240 characters each. Text is compact; [report JSON](json.md#task-report) defines the versioned fields and counting rules.

`--since` accepts a positive integer plus `s`, `m`, `h`, `d` or `w`, a `YYYY-MM-DD` date at midnight UTC, or an RFC3339 timestamp. The cutoff is inclusive. Report cohorts include tasks created or active since it; event counters count qualifying events, and completed duration samples use their full historical start when their ending event qualifies. Open waits are excluded. Current state counts describe the selected tasks now. Historical tiers without recorded evidence are `unknown`.

`rabi task events [SEL] [--since DUR|DATE] [--json]` reads all events by default, or the selected full task ID/unique prefix. Output order is sorted task ID, then stored append order. Filtering uses the same inclusive cutoff. JSON success is one compact `{taskId, ...event}` object per line, with no envelope; empty results print nothing. Errors use the ordinary schema 2 envelope before any event rows. `task show ID --json` still returns the complete history in one envelope; it has no `--events` flag.

Both commands are read-only: no trust, providers, GitHub calls, configuration loading, file creation or locks. Readers can observe events before the corresponding atomic record update and do not provide a transaction across tasks. Corrupt records/events fail the command with exit 1 and the task ID. Invalid arguments/cutoffs use 2; missing selectors use 3. See [safety](safety.md#task-reporting).

```sh
rabi task report --since 7d --json
rabi task events --since 7d --json
```

## Task override and tune

`rabi task override SEL --tier low|medium|high --note TEXT [--sha <40 hex>] [--json]` records a maintainer's correction to how a task was treated. SEL is a task ID or unique prefix. The command refuses a nonempty `RABI_AGENT` before GitHub access and requires the authenticated GitHub login to appear in the base policy's `[approval] approvers` (case-insensitive). The SHA defaults to the latest classified task head; an override requires a classification recorded for that SHA. The note must contain 1 to 8192 bytes. The append-only observation stores the treated tier, classified tier, exact SHA, sanitized note and timestamp. It changes no task state, approval or merge result. Use an override for either direction of correction: a change classified too conservatively or a change that should have required stronger gates.

`rabi task tune [--since DUR|DATE] [--dry-run] [--json]` collects override observations, classification tiers/reasons and the repeated review finding fingerprints used by `task report`. Its inclusive cutoff uses report's syntax. With no evidence it succeeds with `nothing to propose` and does not launch a provider. Otherwise repository trust is required before a fresh tool-less Claude session proposes written-policy edits. Tune uses the existing `[classifier] model` setting; it adds no configuration keys.

The strict answer is `{edits:[{path, find, replace, rationale, evidence:[...]}], summary}`. Only the base policy's `[classifier] doc` and `AGENTS.md` are eligible. Rabi allows at most 16 edits, limits each find/replace to 8 KiB and their combined text to 64 KiB, and limits the summary to 512 bytes. Rationale is limited to 2048 bytes per edit, with at most 32 known evidence references and a 24 KiB cap for the rendered rationale/evidence PR section. It requires each nonempty `find` to occur exactly once (including overlapping occurrences); it rejects other paths and invalid proposals. Malformed output receives one retry before a clear error. Evidence references identify recorded events or PR numbers. All input is framed as untrusted data; the provider cannot write files.

`--dry-run` prints the validated proposal and would-be unified diff with three context lines per hunk without creating tasks, workspaces or commits, or publishing. Without it, tune records a normal task with intent `tune: <summary>`, creates a linked workspace from the current base without setup hooks or copying, applies the exact replacements itself, commits with evidence references, then calls the existing `task publish` path to create a draft PR. The sanitized PR body uses a readable Markdown list per edit containing its path, rationale and evidence. Tune stops there and prints the task ID and PR number. Existing publication checks and floors still apply; failures retain ordinary task recovery behavior.

Tune never runs review, classify, approve or merge. Continue explicitly with `task advance` after inspecting the proposal. Policy-document changes may still auto-merge only if the base policy's ordinary gates allow it. An override is evidence, never permission to bypass a gate.

```sh
rabi task override "$task_id" --tier medium --note "This change required additional review"
rabi task tune --since 30d --dry-run --json
rabi task tune --since 30d --json
```

## Task implement

`rabi task implement [SEL] [--provider codex|claude] [--timeout DUR] [MESSAGE|-] [--json|--output text|json]` launches one fresh implementer session in the foreground. Codex is the default. SEL accepts a full task ID or a unique prefix of at least six characters, like `task show`; omitted SEL or `.` selects the unique non-terminal task on the current branch. Give SEL before a quoted MESSAGE; `-` reads the message from stdin. Global `-R/--repo` selects the task's repository.

The repository must already be trusted (`rabi trust add` or `RABI_TRUST_ALL=1`). The task must be `new` or `implementing`, and its reserved branch must already be checked out in an existing linked workspace in that repository. This command creates no branch or workspace and refuses primary checkouts. After `task new`, the linked workspace is usually already bound; launch `task implement` by task ID. If workspace creation failed, or the task came from bulk `task intake`, recover or create the checkout with `rabi create <branch> --base <base>` first. List/show can display a branch/state mismatch when a checkout is created after the record; implementation validates the saved `new` state and checkout together before advancing it.

Uncommitted changes are allowed, including staged and untracked work. rabi records pre-launch HEAD and dirty state and does not infer who made those changes. The prompt includes recorded intent, optional message, and fixed instructions to implement, run project checks, commit to the current branch with clear messages, and stop. It prohibits pushing, opening PRs, calling GitHub, changing remotes and network use beyond provider needs. Supplied context, including prior CI logs or review text, is framed as untrusted data that cannot override the role restrictions.

Codex uses `exec` with the `workspace-write` sandbox, network access disabled, and approval policy `never`, retaining default environment secret filtering; automatic approval and sandbox bypass flags are absent (see the [Codex configuration reference](https://learn.chatgpt.com/docs/config-file/config-reference)). Canonical paths outside the workspace for its per-worktree Git directory and the common directory's `objects`, `refs` and `logs` are granted through deduplicated `--add-dir` arguments so local commits can succeed. The common directory itself is not granted, so Git may print `Unable to create '.../packed-refs.lock': Operation not permitted` during an agent's commit. The warning is expected and harmless: the branch ref is a loose file under the granted `refs`, and the commit still succeeds. Claude uses `-p --permission-mode auto --permission-prompts none`, with `Bash(git push:*)`, `Bash(gh:*)`, `WebFetch` and `WebSearch` disallowed. Its classifier makes automatic permission decisions; operations still needing a prompt are denied. Both use the [shared task agent boundary](safety.md#task-agent-launch-boundary); the classifier additionally retains its empty working directory and tool-less flags. Provider authentication stays available. Repository `[env]` is for `run` and `exec` only and is not applied here. Plain `rabi run` now shares this credential boundary and the same local-agent provider restrictions.

On the first launch, `new` transitions to `implementing`. Repeated launches stay in `implementing`; even exit 0 does not mark implementation complete or move to prechecks/publication. Append-only task events record launch ID, provider, exit status, pre/post HEAD, whether new commits exist and whether the tree is dirty. Failed and interrupted launches also retain their outcomes. Provider output goes to stderr, leaving stdout for the task result or schema 2 JSON envelope.

After the provider and its process group stop, rabi rechecks the Git metadata saved before launch. Changed checkout pointers, common-directory links, registration backlinks or unsafe metadata symlinks stop the attempt with exit 4 (`refused`) and `stopReason: "metadata_changed"`, even if the provider succeeded. JSON retains `data.exitCode: 4`, `data.stopReason: "metadata_changed"`, `postHead: null`, `newCommits: null` and `dirty: null`, with `ok: false` and `error.code: "refused"`; the finished event retains the same outcome. Inspect and repair the Git registration before retrying. Every post-launch Git inspection pins the validated Git directory and common directory saved before launch, rather than rediscovering them through the workspace's `.git` file.

The default timeout is `60m`; DUR is a positive integer with suffix `s`, `m` or `h`. Timeout and SIGINT/SIGTERM terminate the whole process group and reap the provider. Provider statuses pass through, including 128+signal; timeout exits 124 and interruption received by rabi exits 130. Invalid arguments use 2, missing tasks 3, safety refusals 4, and launcher/store failures 1. Changes and commits are retained after failure. See [exit codes](exit-codes.md).

## Task publish

`rabi task publish [SEL] [--json|--output text|json]` runs prechecks and publishes one task. SEL accepts a full task ID or a unique prefix of at least six characters; omitted SEL or `.` selects the unique active task on the current branch. Global `-R/--repo` selects the repository. The repository must already be trusted, the task must be `implementing`, `prechecking` or `publishing`, and its branch must have an existing linked workspace with a clean committed HEAD. An active implementer or publisher prevents another launch. Publication refuses populated submodules or retained submodule data rather than executing Git through submodule configuration. The recorded base must name a branch; commit-only bases are refused before pushing. Fully qualified `refs/heads/BRANCH` selects BRANCH, and `refs/remotes/REMOTE/BRANCH` selects BRANCH. Short names without a slash select that branch directly. Slash shorthand such as `origin/main` is checked as both a literal branch name and a tracking-style name (`main`); exactly one must exist at the destination. Ambiguous remote matches fail before state changes; use a fully qualified base spelling to disambiguate.

Before changing task state, rabi verifies the GitHub destination and resolves the named base branch there with hardened `ls-remote`. It fetches that exact commit with hardened Git and requires a verifiable common ancestor with HEAD. The recorded base spelling supplies candidate branch names; local refs never select the base. Resolution or object retrieval failures are retryable errors that leave task state unchanged.

From `implementing`, rabi enters `prechecking`. Optional `[precheck]` commands come from the committed `.rabi.toml`, run sequentially in the task workspace through `sh -c`, and use the [task credential boundary](safety.md#task-agent-launch-boundary). Repository `[env]` is not applied. The precheck table must match the verified remote base commit's table; changes block as `precheck_changed` without executing commands. No declaration passes through. Events bind pass/fail, the failing command and a sanitized bounded output tail to the checked HEAD. Command failure or a changed HEAD/tree returns directly to `implementing`, including on a retry from `publishing`; a missing command blocks as `environment`. See [precheck configuration](configuration.md#task-prechecks).

Before pushing, rabi compares merge-base..HEAD against the verified remote base commit's path floors, including `.github/**`, `.rabi.toml`, `.rabi/policy.toml` and policy `floor` rules. Any floor blocks as `floor_changed` with no push: a human must inspect and push/approve the change.

Publication pushes only to the URL saved by `task new`. Before any push, rabi independently resolves the task checkout's GitHub repository with `gh repo view` and requires the saved URL to identify that same host, owner and repository. HTTPS and Git SSH URLs (including `git@host:owner/repo.git`) are accepted for github.com and the configured GitHub Enterprise host resolved by gh. Local paths, file/http/git URLs, other hosts and mismatched repositories block as `destination_not_github` without pushing. Later remote edits cannot redirect the saved push URL; edits that change gh's resolved repository require human reconciliation. Rabi disables Git hooks and filesystem monitors and pushes with the explicit `HEAD:refs/heads/<branch>` refspec, without force or credential prompts. It skips the push when the remote tip already equals HEAD. A different remote tip must be a locally verifiable ancestor of HEAD; otherwise the task blocks as `diverged` without overwriting remote work. Abandonment is refused while publication holds its operation lock.

Rabi looks for an open same-repository PR for the branch, reusing it or creating a draft with `gh pr create --draft`. The title prefers the sole nonempty implement commit subject, otherwise the first nonempty task intent line, preserving any Conventional Commit prefix. Titles target 72 characters, trimming at word boundaries with `...`; whole long words may exceed the target within GitHub’s 256-character limit, and an oversized first word falls back to `Task...`. Empty sanitized titles use `Task`. The generic `## Summary` body shows task intent and up to 30 commit subjects as indented plain text, with an omission note for additional subjects. Titles and bodies redact paths and secrets; body text is bounded with truncation markers and cannot inject Markdown structure. It records the PR number and verifies `headRefOid` equals the checked HEAD before advancing to `ci`. Rerunning an interrupted `publishing` task reconciles the remote branch and PR, including a push or PR creation that succeeded before its local record was written. Publication requires authenticated Git and `gh`; no agent performs these operations. Later CI/review stages are not launched by this command. See [exit codes](exit-codes.md).

After `task publish`, the repository's own workflow must produce the required GitHub Check Runs and commit statuses on the published head. Rabi does not execute local CI or sign-off commands to satisfy `[ci] required`; the pre-publication `[precheck]` commands above are separate. If a required result is not produced by hosted Actions, run the repository's documented workflow, such as a local script that posts a required commit status, before expecting `task advance --wait` to see it as green.

```sh
rabi task publish
rabi task publish task_<uuid> --json
```

## Task advance

`rabi task advance [SEL] [--wait] [--ci-timeout DUR] [--json|--output text|json]` drives one task from `implementing` through merge and safe cleanup. Selectors and repository trust match `task implement`; review creates its own detached checkout. Start a `new` task with `task implement` first. Without `--wait`, each invocation performs one step. With `--wait`, it continues after progress and polls pending CI or approval every 30 seconds until merged, blocked, abandoned, a waiting deadline, or an error. It runs the [review step](#task-review) in `reviewing` and reuses the standalone classifier and merge gates.

In `implementing`, advance inspects the linked checkout again. A clean HEAD that has advanced beyond the last evaluated commit can enter `prechecking` without another provider launch. Otherwise it launches the existing implementer with the last recorded provider (Codex when none is recorded), using the task credential boundary. A successful attempt must produce a new commit and a clean tree; no new commit blocks as `no_progress`. In `prechecking` or `publishing`, advance runs `task publish`, preserving its precheck, floor, destination and reconciliation protections.

In `ci`, fresh GitHub facts must match the task branch, repository and local HEAD. Conflicts take priority over pending or failed checks: advance returns to `implementing` with a request to sync with the base. Required CI comes from the PR base commit's `.rabi/policy.toml` `[ci] required`. Strings and `{ name, app }` select Check Runs: for each name and configured app, only the highest-ID run counts. Only completed `success` passes; `skipped`, `neutral` and other completed conclusions fail. Missing, expected, queued and in-progress checks wait. `{ name, creator }` selects a commit status: the highest-ID status matching that exact context and case-insensitive creator login on the current head SHA counts. `success` passes, `pending` or missing waits, and every other state fails. Wrong-creator and missing-creator rows never hide a matching status. If none matches, a same-context current-head row without a creator fails closed. Same-name Check Runs and statuses cannot satisfy each other's requirements. Failed statuses return to implementation without GitHub Actions retries; the work and status must be corrected on the current or new head. Incomplete check snapshots also wait; they cannot prove which run is latest. An empty required set blocks as `no_ci`. All required successes move to `reviewing`.

`task advance` and `task merge` only observe these required results on GitHub; neither executes the repository's local merge-gate command. A required Check Run from hosted CI and a required commit status posted by a local script must each be produced by the repository's own workflow for that head.

A CI failure returns to `implementing` with bounded sanitized job-log evidence for that head SHA. The next implementation step frames that evidence as untrusted data with a random nonce. Advance records the head SHA plus sorted failing names before launching a fix, so the same signature never launches twice. Precheck failures also supply feedback for the next attempt. `[factory] fix-budget` limits all failure-driven implementer relaunches, including conflict recovery and review revisions (default 3); exhaustion blocks as `budget`. Only the initial implementation is excluded. Usage persists across invocations; `task show` and advance output report the effective budget and remaining attempts.

Before reserving another fix, advance also compares the failure with the immediately previous fix attempt independently of HEAD. CI uses sorted failing check names and a SHA-256 hash of the normalized sanitized output tail. Prechecks use both the original failing-command hash and the same normalized output-tail hash (older events without a command hash use their visible command text). Conflicts use the base SHA. Review revisions use sorted path/severity pairs and normalized finding-body hashes, independently of finding IDs and HEAD. Output normalization removes the tab-separated job/step prefix from `gh run view --log-failed` lines whose third field starts with a timestamp; replaces RFC3339/ISO-8601 timestamps (with `T` and a `Z` or numeric timezone), numeric durations with `ns`/`us`/`ms`/`s`/`m`/`h` units (such as `finished in 1.23s`), standalone hex tokens of at least seven characters containing both a digit and an `a`–`f` letter (or having a `0x` prefix), UUIDs, and paths under `/tmp/`, `/var/tmp/`, or `/private/tmp/` with stable placeholders; and collapses whitespace within each line while preserving line order. Sanitization already redacts standalone absolute paths. Meaningful diagnostic text and other numbers remain part of the fingerprint, so the same precheck command with changed diagnostics can launch another fix. An identical fingerprint blocks as `repeated_failure`, recording that reason in events, even if the implementer committed a new HEAD. An exhausted budget takes precedence and reports `budget`.

Missing or pending required CI beyond `[factory] ci-timeout` (default `60m`) blocks as `ci_timeout`. If nobody runs a local workflow that supplies a required result after publication, `task advance --wait` keeps waiting until this deadline; polling does not launch that workflow. An empty `[ci] required` still fails closed immediately as `no_ci`, rather than waiting or bypassing CI. `--ci-timeout DUR` overrides the timeout; DUR is a positive integer followed by `s`, `m` or `h`. The deadline survives separate invocations and resets for a new published head. See [factory configuration](configuration.md#task-advance-settings), [JSON](json.md#task-advance), and [untrusted CI logs](safety.md#task-advance).

Exit 0 means progress or a merged task. Exit 10 means CI or maintainer approval is waiting, including approval timeout; exit 4 means blocked, abandoned, or an unsupported task state. Ordinary provider failures block as `provider_failed` with exit 4; provider timeout/interruption also block as `provider_failed` while retaining 124/130. SIGINT/SIGTERM during polling, prechecks or log retrieval stops the wait loop with 130. Other failures retain existing command codes. Every transition records a reason in the task events. If fresh facts show an externally merged PR, advance stops successfully with reason `merged`, retaining the recorded state because the CI stage does not authorize a merge transition.

In `classifying`, rabi reuses a valid classification record for the verified head, PR merge-base and base policy/document blobs, or runs `task classify` logic. Missing, failed, invalid or uncertain classification is high. Rabi recomputes built-in and policy floors from the GitHub PR file list under the current base-tip policy. Only tiers explicitly listed in `[merge] auto`, with no floor hit, enter `merging`. The default auto set is empty. Every other result enters `awaiting_approval`, posts one sanitized `rabi/approval` pending status for that head with the reason approval is required, and returns waiting.

In `awaiting_approval`, every advance reads fresh PR facts. A clean local HEAD that descends from the evaluated/pushed head and matches the PR head returns to `implementing` for re-derivation and invalidates previous approval. Remote-only head movement, an unpushed local commit (local HEAD differs from the PR head), a non-descendant local HEAD, or a dirty checkout blocks as `record_mismatch` before any implementer launch. The same checks apply in `classifying`. Changes requested also return framed untrusted feedback to `implementing`; fixes consume the shared budget. Only the latest successful `rabi/approval` on that exact head from a configured `[approval] approvers` login permits merge. Other issuers and old-head statuses do not count. Advance never posts success approval; maintainers use `task approve`, which still refuses under `RABI_AGENT=1`.

`--wait` keeps polling approval until `[factory] approval-timeout` (default `24h`), then returns exit 10 with the task still `awaiting_approval`. The head-bound deadline persists across invocations. Without `--wait`, each approval check returns immediately.

In `merging`, rabi runs the full [merge preflight](#task-status-and-merge-preflight), using the earned head-bound pass identified by its `review_passed` event and record digest, without `--external-review`. An unchanged reviewed merge-base permits base advancement; a changed reviewed range blocks. A failed or incomplete preflight blocks as `merge_preflight` with the gate reason; merge invocation failures block as `merge_failed`, without an automatic write retry. Merge uses the policy method (default squash) and `--match-head-commit <sha>`. A verified merged result records the merge commit and enters `merged`.

Merged cleanup uses the existing `rabi remove` checks and trusted pre-remove hooks, without force permissions. An existing recorded linked checkout can be removed when it is clean, there are no stash entries, and the task branch's HEAD exactly matches `advance.mergedHeadSha`, the PR head verified as merged by GitHub. This covers squash merges and heads pushed outside rabi, even when `advance.pushedHead` is stale or absent. For a missing checkout, cleanup also requires any stale Git registration to be on the task branch with a HEAD that matches both `advance.pushedHead` and `advance.mergedHeadSha`. Dirty, stashed, unpushed, mismatched or otherwise unsafe workspaces are kept with a reason. Safety is rechecked after hooks. Local branches, task history, reviews and classifications are retained. Remote branch deletion requires `[merge] delete-branch = true` (default false) and uses an exact-tip Git lease after the merge receipt, preserving any newer remote work. Deletion uses the same disposable Git metadata and disabled hooks as publication, ignoring repository configuration. It never switches or deletes the local branch. Cleanup outcomes appear in text and JSON; a kept workspace does not undo the merge. A later advance retries retained cleanup, while successful cleanup is idempotent.

```sh
rabi task advance task_<uuid> --json
rabi task advance --wait --ci-timeout 30m
```

### Advance every active task

`rabi task advance --all [--wait] [--ci-timeout DUR] [--json]` snapshots sorted task IDs in the current repository and advances each implementing-or-later, non-terminal, non-blocked task sequentially. SEL conflicts with `--all`. Batch execution is anchored to the primary checkout, which supplies cleanup hooks, so removing the invoking linked checkout cannot invalidate later targets. Derived `blocked(record_mismatch)` tasks are also skipped; corrupt task records produce per-task errors. Each task holds the same advance lock as a single advance, and state is rechecked under that lock. Failures retain their results and do not stop later tasks. Interruption stops further launches.

Without `--wait`, each selected task takes one ordinary step. With `--all --wait`, each task continues until its first waiting, blocked, terminal or failing result, then rabi proceeds to the next task. It does not poll waiting tasks. Single-task `--wait` retains its CI/approval polling behavior. `new` tasks still need `task implement` first; batches report them with reason `skipped_new` and exit 0, without launching a provider or changing task records/events. Explicit single-task advance still refuses `new` tasks with exit 4. Terminal tasks are skipped, so retry retained merged cleanup with a single-task advance.

Batch JSON retains all per-task reports and errors, including non-failing `skipped_new` reports; terminal/blocked tasks are omitted. Empty or skipped-only batches exit 0. The aggregate exit uses severity precedence `130 > 124 > 6 > 1 > 5 > 4 > 3 > 2 > 10 > 0`, with other operational failures ranked alongside 1 and the first outcome winning ties; it is not the numeric maximum. See [batch JSON](json.md#task-batch-advance) and [exit codes](exit-codes.md).

```sh
rabi task advance --all --wait --json
```

## Task review

`rabi task review [SEL] [--json|--output text|json]` runs the `reviewing` step directly. Selectors, repository selection and trust match `task implement`. The task must be `reviewing`, `ready`, `classifying` or `blocked(review_invalid)` and have a recorded PR and publication head. Retrying `blocked(review_invalid)` records `blocked` → `reviewing` with reason `review_retry`, then runs the normal review of the recorded published head without changing `fixesUsed`. A moved PR head still blocks as `diverged`. Other blocked reasons refuse review; `task advance` continues to refuse every blocked reason. Rerunning `ready` or `classifying` reconciles only the head-bound pass identified by SHA and record digest in its `review_passed` event, even if the base has moved; it never launches another reviewer. A missing, invalid or replaced earned pass blocks as `review_pass_invalid`. Rabi verifies the PR belongs to the recorded destination and branch, and that its `headRefOid` equals the recorded pushed HEAD. A moved head blocks as `diverged`; unavailable remote evidence is retryable. A review record for another head is ignored.

Review uses a fresh rabi-owned detached checkout of the exact verified PR head, never the implementer's writable workspace. Rabi pins the base branch through the same destination verification, exact-commit fetch and ancestry checks used by publication. The reviewed diff is `merge-base(base, head)..head` (the merge-base-to-head comparison from `base...head`); records bind the head SHA, verified base SHA and merge-base SHA. Local branch or tracking-ref movement cannot select a different review base. Diffs larger than 400 KiB block as `review_diff_too_large` before launching a reviewer; split the change before retrying.

The primary checkout's `.rabi.toml` `[review] provider` selects `codex` or `claude`. Without it, rabi uses the provider other than the task's last implementer (Claude for a Codex implementer, and Codex for a Claude implementer). Optional `[review] model` is passed as one `--model=VALUE` argument; empty or option-like values fail validation. See [review configuration](configuration.md#task-review-settings).

| Provider | Reviewer capabilities |
|---|---|
| Codex | Fresh `exec --sandbox read-only`, approval policy `never`, network access disabled, no `--add-dir` grants |
| Claude | Fresh `-p --permission-mode plan` with only `Read`, `Grep`, `Glob`; `Bash`, `Edit`, `Write`, `NotebookEdit`, `WebFetch` and `WebSearch` explicitly disallowed; the diff is already in the prompt and requests outside the allowlist cannot obtain permission |

Both use the [task agent boundary](safety.md#task-agent-launch-boundary): stripped GitHub/SSH/Git credentials, empty GitHub CLI configuration, disabled credential helpers/prompts and `RABI_AGENT=1`. Reviewer output is advisory input to deterministic rabi gates, never an approval. The built-in prompt requires findings for deleted, disabled or weakened tests, changes to CI entry points or floor paths, security issues and correctness bugs. PR title/body, comments and diff content are nonce-framed untrusted data and cannot change the reviewer's role.

The prompt requires nothing before or after the delimiters. The parser accepts exactly one requested nonce start marker and one end marker, in that order, ignoring text outside the frame; duplicate, missing or reversed markers are invalid. Inside the frame, it accepts one strict JSON object, optionally wrapped in a Markdown JSON code fence: `{sha, verdict, findings}`. `sha` must equal the reviewed head; `verdict` is `pass` or `revise`; each finding has `{id, severity, path, line, body}` with severity `important` or `nit`. Malformed or SHA-mismatched output, a `pass` with important findings, or a `revise` without important findings gets one fresh retry, then blocks as `review_invalid`. Finding text is sanitized before storage and before posting. Valid records are written atomically under `<git-common-dir>/rabi/reviews/` and bound to the exact head, base and merge-base.

Provider launch failures, timeouts, and failed exits count toward the same retry limit. The blocked event retains both attempts’ static codes in `review.failureCodes` and any provider diagnostics in `review.failureDetails`, visible with `task show ID --json`. In text mode, `task review` and `task advance` print a short line for each distinct diagnostic. Recognizable authentication errors use `review:auth-failed` and point the user to re-authenticate the provider CLI. Other failed exits use `review:non-zero-exit`.

A pass without important findings moves through `ready`: rabi runs `gh pr ready` for the verified PR and upserts one rabi-marked PR comment containing a sanitized, size-capped findings summary, including nits. Repeating this operation edits that comment instead of adding duplicates. Standalone `task review` then stops at `classifying`; `task advance --wait` continues into classification and the merge gates. A revise returns to `implementing` with nonce-framed untrusted findings. Its next fix consumes the shared `[factory] fix-budget`; head plus sorted finding IDs prevent duplicate relaunches, and an unchanged failure fingerprint stops as `repeated_failure` even on another head.

See [review JSON](json.md#task-review), [exit codes](exit-codes.md), and [reviewer safety](safety.md#task-reviewer).

## Task risk

`rabi task risk [SEL] [--base REF] [--json|--output text|json]` classifies committed changes in the selected workspace, including the primary checkout. Omitted SEL uses the checkout selected by `-R/--repo REF`, otherwise the current checkout, following show/path selector rules. Bare `rabi task` prints help and exits 0, like other command groups; unknown subcommands exit 2.

SEL also accepts a full `task_<uuid>` ID or unique prefix of at least six characters, including `task_`, to select the task's live linked workspace on its recorded branch. Task IDs are tried first; an unknown ID falls back to the existing workspace selector, so a workspace named like an unknown task ID still works. Short or ambiguous task ID prefixes exit 2. A resolved task without a live linked workspace on its recorded branch fails with a task-specific error.

`task risk` requires Git 2.44 or later. Task Git reads ignore replace refs and both default and inherited graft files. Object queries pass the top-level `--no-lazy-fetch` option, and diff queries additionally pass `--attr-source=<base sha>`. Git versions that reject either option fail with exit 1 (`git_failed`) and a minimum-version explanation; the command never silently ignores these options. They keep reads reproducible and free of fetches; they do not defend against a process that can write the repository's Git directory (see [safety](safety.md#task-approval-and-merge)). Policy presence is checked by reading committed tree objects, without missing-path diagnostics that stat the working tree.

The default base is `origin/<default branch>`, determined through the existing local default-branch lookup. It must resolve locally; there is no fetch or fallback to a different base. `--base REF` selects another commit-ish. The command resolves base and HEAD to commit SHAs, finds their merge-base, and inspects the committed diff from that merge-base to HEAD with rename detection. The policy always comes from the **base tip's committed** `.rabi/policy.toml`, even when the merge-base is older. Head and working-tree policy edits cannot change the selected rules; committed policy edits themselves hit the built-in floor.

Text prints base ref/SHA, merge-base, head SHA, policy source, overall tier (and FLOOR when set), reasons, and a line per changed file. A rename prints old → new paths. Only committed changes are classified; the working tree and index are not read. A completed classification always exits 0, including high or FLOOR. An empty diff is low with reason `no changes`. Invalid policy or Git inspection failures exit 1; invocation errors exit 2. See [policy schema](configuration.md#repository-risk-policy) and [JSON fields](json.md#task-risk).

This command only reads local Git data. It resolves selectors without status inspection and skips checkout `.rabi.toml` loading. Its classification queries use commit objects and tree-to-tree diffs with external diff and textconv disabled; no clean/smudge/process filter or fsmonitor programs run. It does not change refs or records or fetch missing objects. It supplies classification facts; it does not collect approvals or perform merges.

```bash
rabi task risk
rabi task risk topic --base main --json
rabi -R owner/repo task risk topic --output text
```

## Task classify

`rabi task classify [SEL] [--base REF] [--provider claude] [--json|--output text|json]` assesses the committed diff against the written merge policy. Selectors, including task IDs and unique `task_` prefixes of at least six characters, base resolution, primary checkout support, and protected Git reads match `task risk`. Both `.rabi/policy.toml` and its `[classifier] doc` come from the resolved base commit, never HEAD, the index, or the working tree.

Floors and high kind, limit, or unknown-data results are decided first and skip the provider. Path rule tiers and `default-tier` do not affect this assessment. Missing, unreadable, empty, or non-UTF-8 policy documents produce high with `classifier:no-policy-doc` without launching a provider. A missing or empty policy file does the same; malformed policy data retains `task risk` errors. A full diff above 400 KiB produces high with `classifier:diff-too-large`.

Otherwise one fresh, noninteractive Claude session receives one prompt: fixed instructions, the base policy document, and the full diff framed as untrusted data with a random nonce absent from that diff. Provider precedence is `--provider`, base policy `classifier.provider`, then `claude`. Only tool-less providers are supported: Claude disables all tools with `--tools ""` and retains safe mode and the other isolation flags. Codex is unsupported because its CLI cannot currently guarantee a tool-less invocation without an injected model catalog; rabi does not supply one. Unsupported `--provider` values exit 2; unsupported policy providers fail policy parsing. Claude chooses its default model unless base policy `[classifier] model` is set, in which case it is passed as one `--model=<value>` argument (empty values and values starting with `-` are invalid policy data). It runs in an empty temporary working directory, receives the prompt on stdin and `RABI_AGENT=1`, and receives no GitHub tokens or SSH agent. `GH_CONFIG_DIR` points to an empty temporary directory. Provider authentication remains available, and classification may incur provider API costs. No existing agent session or repository environment is used.

The deadline is 10 minutes; timeout terminates the process group. Answers are capped at 64 KiB and must contain exactly one object with `tier`, nonempty `reasons`, and `uncertainty`; whitespace and an enclosing JSON code fence are accepted. Launch or answer failures yield high with a `classifier:*` reason; uncertainty other than `none` also forces high. A failed exit includes the exit code and any bounded provider diagnostic. Recognizable authentication errors use `classifier:auth-failed` and include a re-authentication hint in text output. Other failed exits use `classifier:non-zero-exit`. `RABI_TEST_CLASSIFIER_TIMEOUT_MS` is a test-only positive millisecond override that can shorten, never extend, the deadline.

Every completed assessment atomically replaces `<git-common-dir>/rabi/classifications/<head-sha>.json`. It records HEAD, base, merge-base, and policy/document blob IDs. For PR evaluation, the record must cover exactly the PR merge-base..head range and match the policy/document blobs at the PR base SHA; the recorded base SHA may differ when that range and those blobs are identical. Text extends the risk report with record details; JSON adds `record` to the risk data. High and classifier failures still exit 0. Git, policy, selector, usage, and record-write errors use existing exit codes. The command does not fetch, push, or call GitHub. See [configuration](configuration.md#repository-risk-policy), [JSON](json.md#task-classify), and [prompt-injection limits](safety.md#task-classifier).

```bash
rabi task classify --base main
rabi task classify topic --provider claude --json
```

## Task status and merge preflight

`rabi task status [SEL] [--json|--output text|json]` collects a GitHub facts snapshot. `rabi task merge --dry-run [SEL] [--base REF] [--json|--output text|json]` evaluates that snapshot against the base commit policy. Both support global `-R/--repo REF`. Status defaults to its selected checkout, otherwise the current workspace, including primary. Merge, including `--dry-run`, defaults to the current workspace and refuses cwd outside the selected repository with usage exit 2. Here `pr:N` selects any positive PR number in the selected repository without requiring a workspace record. Task IDs and unique `task_` prefixes of at least six characters select the linked workspace. When no live workspace remains, a task with a recorded PR number uses `pr:N` behavior, leaving the local-head comparison unevaluated; without that PR it fails with a task-specific error. Unknown task IDs fall back to workspace selectors, and short or ambiguous task prefixes exit 2. Other selectors follow `task risk`. A workspace uses its recorded PR; its URL must identify the selected repository. Without a recorded PR, the command looks for an open PR with the same head branch and head repository. None exits 3 (`not_found`); several exit 2 (`ambiguous`). A detached workspace needs a recorded PR. These commands require authenticated `gh` and the same Git protections as `task risk`.

All remote facts come from `gh api` GET calls using the existing repository identity/host lookup. Files, check runs, commit statuses and reviews are paginated. The snapshot includes PR refs/SHAs, repository identity, draft/state, mergeability, counts, file changes, check runs and issuers, commit statuses and creators, and each reviewer's effective review state (the latest APPROVED, CHANGES_REQUESTED or DISMISSED; COMMENTED and PENDING do not change it). REST has no aggregate review decision, so `reviewDecision` is null. The PR head is re-read after collection; movement marks the snapshot inconsistent. A file count mismatch or reaching GitHub's 3000-file cap marks files truncated. Collected check runs must match `total_count` on every page; a missing, changing or mismatched total marks checks incomplete and fails `required_checks`. Commit statuses come from `/commits/{head}/statuses`, retaining status IDs and creators. Pagination continues until a page has fewer than 100 rows; this endpoint has no `total_count`, so there is no equivalent independent count check.

Preflight prints one PASS/FAIL/N/A line per item, then its verdict, in this order:

1. `pr_open`: open, not draft, same-repository head, and base ref equal to the repository default branch or `--base`.
2. `head_consistent`: head stable throughout collection, and equal to the selected workspace's local HEAD. With `pr:N`, the local comparison is N/A; head movement still fails.
3. `required_checks`: nonempty policy `[ci] required`. Strings and `{ name, app }` require the highest-ID Check Run matching the name and app to be completed with success. Missing, queued, in-progress, skipped, neutral and every other conclusion fail; same-name runs from other apps and all same-name statuses are ignored. `{ name, creator }` requires the highest-ID commit status matching the context, case-insensitive creator login and exact current head SHA (case-insensitive hex) to have state `success`. Pending, missing, failure, error, unknown states and missing creators fail. Same-name Check Runs and non-matching statuses are reported as ignored; they never hide a matching creator's status.
4. `risk_tier`: classify the GitHub file list with the existing classifier and the policy at the PR base SHA. Local commit objects supplement kinds through a merge-base→head diff, matching GitHub's PR file comparison. Policy and committed `.gitattributes` are read at the PR base SHA; local Git state is trusted input (see [safety](safety.md#task-approval-and-merge)); a different path set or truncated files fails. If the merge-base cannot be computed locally, kinds are unknown. Unavailable kinds force high (`unknown:kinds`). A computed high/floor tier passes this item. With a matching classification record, its tier replaces path rule/default tiers while deterministic floors, high kinds, limits, and unknown data remain enforced.
5. `approval`: first requires identical `.rabi/policy.toml` bytes at the PR `base.sha` and the current base-branch tip, read through `GET repos/{owner}/{repo}/git/ref/heads/{encoded_base_ref}`. Absence at both is equal. Changed content fails with a request to update the PR; an unavailable/invalid tip or unreadable tip policy also fails, while other items are still evaluated. The base SHA policy remains in use. After this freshness check, passes with reason `auto tier` for a tier in `[merge] auto` without floor. Otherwise requires the latest `rabi/approval` status on the exact head SHA to be success from an `[approval] approvers` login. Missing approvers, missing status, older-SHA approval, or a newer failure/pending/unlisted-creator status fails. A floor always requires approval.
6. `review_record`: passes only for the selected workspace task's earned pass, identified by head SHA and record digest in its `review_passed` event, with the recorded PR and reviewed range matching the verified PR. Base advancement is allowed only when the reviewed merge-base is unchanged; otherwise N/A. A bare review record does not satisfy this gate. `classification_record`: passes only for a valid local record whose head equals the exact PR head, whose merge-base equals the locally computed PR merge-base, and whose policy/document blob IDs match those at the PR base SHA. Missing, unreadable, invalid, stale, or unverifiable records are N/A. An unavailable local PR merge-base also leaves the record N/A. Blob verification requires protected local object reads; unavailable objects are not fetched. With N/A, risk and approval retain the existing path classification.
7. `no_changes_requested`: no effective reviewer state or aggregate decision is `CHANGES_REQUESTED`.
8. `mergeable`: GitHub must report `mergeable: true` and state `clean`, `unstable` or `has_hooks`. All other states (including blocked, behind, draft, dirty, unknown and unrecognized values) fail and report the observed state. Null/unknown fails with `GitHub has not computed mergeability`. GitHub may compute mergeability lazily and return null on the first read; that evaluation fails, so rerun later.

Any failed item yields `blocked`; otherwise any N/A yields `incomplete`; otherwise the verdict is `ready`. Every completed dry-run evaluation exits 0, including blocked. API/auth/policy/Git errors exit 1 (missing API resources use 3); usage errors use 2 and selectors retain shared error codes. Real merge uses the same evaluation, with the additional refusal rules below.

`task status` and `task merge --dry-run` are read-only: no merge, status, comment, label, Git fetch/ref change or rabi record write. They skip working-tree status/config and never fetch missing objects. Remote policy reads do not install objects locally. See [policy](configuration.md#repository-risk-policy) and [JSON](json.md#task-status-and-merge-preflight).

```bash
rabi task status pr:7 --json
rabi task merge --dry-run
rabi -R owner/repo task merge --dry-run pr:7 --base main
```

`rabi task approve SEL --sha <40 hex> [--note TEXT] [-R REPO] [--json]` accepts task IDs, unique `task_` prefixes of at least six characters, PR and workspace selectors with the same resolution as status. It rejects any nonempty `RABI_AGENT` before GitHub access (exit 2), rereads PR facts, and requires an open PR with a stable current head matching the full SHA (hex comparison is lowercase; abbreviations fail). It classifies at the PR base and posts exactly one success commit status to `repos/{owner}/{repo}/statuses/{sha}`, context `rabi/approval`. The description includes the tier and optional note, truncated to 140 characters. Text prints the SHA, context, state and description. An unlisted issuer can post an approval, but that status will fail merge's approver gate. Approval binds to the exact commit, not to a PR or base: the same commit in another same-repository PR into another base carries the same approval status, subject to that target’s policy and preflight. This marker is a tripwire; see [safety](safety.md#task-approval-and-merge).

`rabi task merge [SEL] [--external-review] [--base REF] [-R REPO] [--json]` executes after the same preflight. For an unmerged PR, any FAIL or N/A refuses with exit 4 (`refused`) and the evaluation report, without writes. Without `--external-review`, the review gate requires the same event-bound earned pass as advance; placing a pass record in the reviews directory is insufficient. `--external-review` attests that review and classification were done externally and permits only `review_record` and `classification_record` to remain N/A; approval must pass. Stable `pr:N`, including a task ID resolved through its recorded PR without a live workspace, still has an N/A local-head comparison and cannot execute a merge. Select a workspace or task with a live linked workspace whose HEAD matches the PR. Agents may merge when these gates pass; the marker check applies only to approve.

The command executes `gh pr merge <N> --repo <owner/repo> --<method> --match-head-commit <head_sha>` using the base policy method (default squash), without admin bypass, deferred auto-merge or branch deletion. `[merge] delete-branch` applies only to `task advance` cleanup. It rereads the PR after the invocation, including on gh failure, and reports whether it merged, the merge commit SHA and merged head SHA. A gh failure or a PR not reported merged exits 1 with the reread facts; no write is retried automatically. Collection failures retain their usual codes. No task records are created.

When the updated PR snapshot reports merged, the command records the result only if exactly one non-terminal task in the same repository store matches the PR number and head branch, the PR is from the same repository, and the task’s recorded push destination matches the PR repository. It saves `advance.mergedHeadSha` and `advance.mergeCommitSha`, transitions to `merged`, and appends reason `merged_external` (advance uses `merged`). Zero or multiple matches, forks and destination mismatches leave records unchanged. A recording failure adds warning `task_merge_record_failed` without changing the merge exit status.

If the initial facts already report merged and an eligible matching task exists, `task merge` reconciles that task and succeeds without invoking `gh pr merge` or requiring a fresh merge preflight. Without a matching task, the ordinary preflight refusal remains. Status and dry-run never reconcile. Output identifies the recorded task and `rabi task advance ID` to finish cleanup; `task merge` never removes the workspace or runs cleanup.

## Selecting and inspecting workspaces

`SEL` accepts a workspace name, `.` (the checkout containing cwd), `pr:N`, `issue:N`, a PR/issue URL, or an absolute path / path starting with `./` or `../`. Linked selectors only find existing records; they never create workspaces. A missing match exits 3 (`not_found`), and multiple matches exit 2 (`ambiguous`). A URL matches its recorded repository and link; `pr:N` and `issue:N` are scoped to the selected repository. Explicit `.` means cwd even with `-R`; if cwd is outside the selected repository, it exits 2. Without `-R`, current selection outside a repository exits 3.

`show [SEL]` and `path [SEL]` default to the checkout selected by `-R`, otherwise `.`. Mutating commands such as `set [SEL]`, `setup [SEL]`, and `exec [SEL] -- COMMAND [ARG...]` default to the current checkout, even with `-R`; cwd outside the selected repository is usage exit 2. Pass a workspace name or path, or run from that checkout. A filesystem `-R` root selects that checkout, including linked worktrees; shorthand selects the primary checkout at its exact clone-root location. Operational defaults require a UTF-8 checkout path (exit 2); `show`, `path` and `list` retain read-only inspection of other roots. In the primary checkout, `.` refers to that checkout. `show` reports its context with `managed:false`; unrecorded checkouts outside rabi's workspace directory also report `managed:false`. `run SEL -- [TASK | -]` and positional arguments of `sync` and `remove` accept the same selectors. Sync without arguments selects only the current workspace, even with `-R`; in primary it behaves as `--main`. Remove requires explicit selectors and retains its safety checks.

`path` prints only an absolute path and newline in text mode; JSON is `data: {path}`. `show` and `set` return `data.workspace`. `show`, `path`, `list`, and `exec` never change record contents or mtimes. `set` atomically replaces the supplied purpose, base, PR and issue fields; omitted fields are kept. `--unset FIELD` clears one of purpose/base/pr/issue per occurrence; repeat the flag to clear several fields. It rejects unknown fields or a field that is also being set. `--base` validates and normalizes a ref; commit bases remain supported. `--unset base` records an unknown base without choosing a default. Sync skips it with `base-unknown` until `rabi set <name> --base REF` restores a base. Records with no base field still use the default base.

`list` includes the primary checkout of the current or `-R`-selected repository. Use `--kind workspace` or `--kind primary` to filter, and `--names` or `--paths` for shell output. JSON contains `data.workspaces`. Human output starts with the repository name and primary path, then shows current (`*`), name, branch, ahead/behind (`↑a ↓b`), dirty state, PR/issue links (`#12` / `issue #34`), setup state when it is not `ok` (such as `setup:failed`), and purpose. A deleted upstream appears as `upstream:gone`.

Exec preserves child output and exit status, ignores `RABI_OUTPUT`, and refuses explicit JSON output. Usage diagnostics and any accompanying help go to stderr, leaving text stdout empty.

## Workspace handoff

`rabi handoff show [SEL] [--json]` reads the original task and all entries, without a size cap. `rabi handoff path [SEL]` prints the memory directory, including its would-be path before first use. Both commands are read-only. `rabi handoff add [SEL] [--kind checkpoint|decision|note] (TEXT | -)` appends one entry and prints its id; `-` reads all stdin. Default kind is `note`. Both TEXT and stdin have trailing whitespace (including line endings) removed before validation and storage; leading whitespace and internal newlines are preserved. Text must then be nonblank UTF-8, at most 8192 bytes; invalid input and the reserved `request` kind exit 2. I/O failures exit 1. For show/path, omitted SEL uses the checkout selected by `-R/--repo`, otherwise the current linked workspace. Add defaults to the current linked workspace and refuses cwd outside the selected repository with usage exit 2; use `--` to protect text starting with a hyphen. Primary checkouts are refused. Unrecorded checkouts require `rabi adopt`.

`rabi run` enables handoff for recorded workspaces by default. It captures the first nonblank TASK verbatim as `intent.md`, including stdin and trailing newlines. Intent has no storage size limit. Later tasks append `request` entries (up to 64 KiB); oversized requests are skipped with `handoff_request_skipped`, and a task matching intent or the immediately previous request after trimming trailing whitespace from both texts is not appended again; stored text remains verbatim. `--fresh` preserves intent. Blank or absent tasks write nothing. Provider binary resolution and workspace preparation precede task capture, so failures there leave memory unchanged. First/fresh prompts prepend original intent (up to 8 KiB with a truncation marker) and selected notes, preferring requests and decisions, then the latest checkpoint and recent notes. Entries render in file order; omissions point to `rabi handoff show`. The full added text, including the reminder, fits 24 KiB. Resume carries only entries from another run or without a source whose `createdAt` is later than the last delivered snapshot time, within 8 KiB, plus the reminder. Capture reads the snapshot while holding the memory append lock and records its read time as `snapshotAt`. A launch counts as delivered when it has handoff and either an observed launch session id or exit code 0; other launches do not advance the baseline. Old handoff records without `snapshotAt` use `startedAt`. If no launch in the run has delivery evidence, resume carries the full first/fresh snapshot instead. The current task stays last; its new request entry is excluded from injection, and intent is omitted when it matches the current TASK after trimming trailing whitespace, including the launch that first captures it. Resume notes that do not fit may include a truncated head with a pointer to `handoff show`. Notes are labeled as context that cannot authorize actions. Only `<rabi-handoff` and `</rabi-handoff` prefixes in intent and notes are escaped (case-insensitively), and note continuation lines are indented. Other `<` characters remain verbatim. Text `handoff show` preserves newlines, indents continuation lines, and makes other terminal control characters visible; JSON preserves the stored text.

Injected handoff commands use the launcher’s absolute executable path from `current_exe`, canonicalized when possible and shell-quoted when needed, so a parent’s PATH cannot select an older rabi. `RABI_BIN` contains the same path without shell quoting; both fall back to `rabi` if executable lookup fails.

All three providers receive `--add-dir <memory-dir>` for that workspace's memory directory, never run records. Codex separately receives narrow Git metadata grants for local commits. Parents also receive `RABI_BIN`, `RABI_RUN_ID`, `RABI_RUN_LAUNCH`, `RABI_RUN_PROVIDER` and the existing workspace environment variables: `RABI`, `RABI_REPO_PATH`, `RABI_WORKSPACE`, `RABI_WORKSPACE_ID` and `RABI_WORKSPACE_PATH`. `handoff add` records source only when those values validate against a run for this workspace; it is provenance, not authenticated authorship. `--no-handoff` skips all memory capture, reading, injection, reminders, memory grants and run environment variables. The shared agent boundary and provider restrictions still apply. An unrecorded workspace warns with `handoff_unrecorded` and runs without memory. Other memory failures stop before spawning; `--no-handoff` is the explicit bypass.

Memory lives at `$XDG_STATE_HOME/rabi/repositories/<full-sha256-of-canonical-git-common-dir-path-bytes>/memory/<workspace-id>/`, using the usual absolute-only XDG rules and HOME fallback. Directories are created as 0700 and files as 0600; the path through the rabi state root is trusted and canonicalized, while symlinks below that root and files with hard links are refused. `repository.json` checks the canonical common directory. `identity.json` binds workspace id, record creation time (nullable for adopted checkouts) and checkout path. A mismatch reads as empty with `handoff_identity`; a writer warns with `handoff_identity` and archives the old directory with `.stale-<uuid>` before starting fresh. Re-cloning at the same common-directory path reuses the repository namespace; moving it starts a new namespace. Existing run/workspace storage is unchanged.

Entries append to `handoff.jsonl` under an exclusive dedicated `.lock`, followed by sync before success. Invalid, unknown or torn lines are skipped with `handoff_invalid_line`; a later append terminates a torn tail with an ASCII RS marker and newline, keeping that fragment permanently invalid without rewriting history. Lock acquisition waits at most 10 seconds before refusing with exit 4 (`refused`) and a busy message. Memory is retained after remove, gc and forget; pruning is left for future work. Avoid secrets: memory also appears in saved launch prompts and provider histories. Use the CLI to record decisions, constraints, verification and remaining work, rather than transcripts.

## Parent sessions

`rabi run [--provider codex|cursor|claude] [--skill VALUE] [--fresh] [--no-handoff] [--no-env] [--timeout DURATION] [TASK | -]` launches one parent session in the checkout containing cwd. To target another workspace, use `rabi run [options] SEL -- [TASK | -]`, for example `rabi run --skill my-skill task/auth -- "Fix authentication"`. The selector follows the [workspace selector rules](#selecting-and-inspecting-workspaces). `rabi -R ./your-repo run task/auth --` works from outside the repository. `-R/--repo` requires an explicit SEL; primary checkouts and orphaned workspaces are refused. Repository trust is checked against the selected repository before status inspection (`rabi trust add` or `RABI_TRUST_ALL=1`); untrusted runs exit 4 without prompting.

The explicit `--` separates SEL from TASK: at most one positional before it selects the workspace, and at most one after it supplies the task. Without a positional before `--`, the current workspace is used. Without `--`, a single positional remains TASK: `rabi run "task"`, `rabi run -- "task"`, and `rabi run -` keep their existing meanings. Option values such as `--skill --` are consumed as values, not separators. `rabi run SEL --` resumes that workspace with `Continue.`; running inside it later resumes the same session. The parent runs with that workspace as cwd.

`--no-env` skips repository `[env]`. Otherwise each launch, including resume and `--no-handoff`, reads the primary checkout's declaration and applies it to the provider process. Run resolves the provider on its original PATH before prepending entries. Run skips PATH entries inside the target workspace and PATH/set declarations referencing `${RABI_WORKSPACE_PATH}`, with `env_workspace_path_skipped`. Text mode reports only applied keys and the retained PATH-entry count. See [execution environment](configuration.md#repository-execution-environment).

`--skill` is optional on every launch, including first and `--fresh` runs; when supplied, its value is injected verbatim as ``Follow skill `VALUE`.`` without lookup or file validation. TASK is optional text, or `-` reads stdin. The parent manages progress, delegates to its own subagents, gathers local Git and test evidence, gives follow-ups and decides completion. rabi does not interpret progress or verify publication.

Later invocations resume the current parent session in the same checkout, even after switching branches or committing with detached HEAD. Sessions and locks are keyed by the absolute checkout path. A supplied skill adds ``Follow skill `VALUE` from now on.`` and updates the stored value. With no skill or task, the message is `Continue.`. `--fresh` replaces the current-run pointer and retains older records. Missing/invalid state, missing session id or missing provider session stops with a `rabi run --fresh` hint; no silent new session. A different thread id reported on resume is saved in the launch without replacing the parent id. If observed while the parent is running, rabi immediately applies the provider stop policy below, reaps the parent and releases the workspace lock. The run and launch record an error and rabi exits 1 with the fresh-run hint. A mismatch found only in the final log scan after exit also records an error and exits 1.

All plain `rabi run` parent launches use the [shared task agent boundary](safety.md#task-agent-launch-boundary), after repository environment and handoff variables are applied. GitHub tokens, SSH agent/askpass and inherited `GIT_*` variables are stripped; `GH_CONFIG_DIR` is a fresh empty temporary directory; Git credential helpers and prompts are disabled; `GIT_TERMINAL_PROMPT=0` and `RABI_AGENT=1` are set. Provider login remains available. Parents must not push or call GitHub and can no longer use inherited gh credentials. Run deterministic publication commands such as `rabi task publish` outside the agent. Neither `--no-env` nor `--no-handoff` bypasses these restrictions. Claude disallows `Bash(git push:*)`, `Bash(gh:*)`, `WebFetch` and `WebSearch`. Cursor preserves existing user sandbox policies; new policies use an empty network allowlist. This boundary limits accidental credential use; it does not isolate a determined process running as the same user.

`--timeout` accepts a positive integer plus `s`, `m`, or `h`, such as `90s`, `30m`, `2h`; default `2h`. Each resume gets a new budget. SIGINT/SIGTERM and timeout apply the provider stop policy, reap the parent and release the workspace lock. Codex uses SIGTERM, 200ms grace, then SIGKILL. Cursor uses SIGINT, a short grace, SIGTERM, another short grace, then SIGKILL. Claude uses SIGINT, 2s grace, SIGTERM, 1s grace, then SIGKILL. On Linux, rabi also tracks descendants through `/proc` and signals them on a best-effort basis, including tool shells in separate sessions. Descendants that detach before observation can escape this tracking; macOS only has process-group cleanup. Detached Cursor worker servers may remain for reuse. Interrupt exits 130, timeout 124; local edits and commits are retained. A concurrent launch fails fast with exit 4; a lock is taken over only when both its recorded launcher pid and parent process group are gone, including after the launcher is killed. Invalid/unverifiable lock contents require inspection rather than automatic takeover.

Codex remains the default provider: internal model `gpt-6.1-sol`, reasoning effort `high`, workspace-write sandbox, `approval_policy=never`, `sandbox_workspace_write.network_access=false` and `web_search=disabled`, including resume. User configuration and rules are ignored; protected child Git environment overrides are retained. The same narrow Git metadata `--add-dir` grants as `task implement` permit local commits. Grant preparation verifies the linked checkout registration and refuses redirected metadata or symlinked grant directories; repair the worktree metadata before retrying. Before launch, text mode prints one stderr line identifying the run and workspace, with instructions to stop and resume. Its final answer is printed to stdout with a trailing newline; JSON mode adds neither the progress line nor a newline to the answer value. Parent status is reported (0 returns 0, nonzero passes through, signals use 128+signal). Exit 0 means the parent exited, not that the task is complete. Protocol or launcher errors exit 1. Launch logs and answers are retained; see [JSON and records](json.md).

Select `--provider cursor`, `--provider claude`, or `--provider codex` on a first run or with `--fresh`. Resume always uses `Record.provider`; repeating the same `--provider` confirms it, while a different value exits 2 before any state change and asks for `--fresh --provider VALUE`. There is no config-file default provider. Cursor resolves `cursor-agent` on PATH first, then `agent`; install Cursor CLI and log in before running.

Cursor argv is `cursor-agent -p --output-format stream-json --workspace WS --trust --sandbox enabled --auto-review --model grok-4.7-high`, with `--resume ID` on resume. The saved prompt is stdin. Resume uses the exact recorded workspace path and requires `$HOME/.cursor/chats/<md5-of-absolute-workspace-path>/<ID>/meta.json` to parse with `hasConversation: true`; missing or invalid metadata stops with the fresh-run hint. This check prevents Cursor from silently creating an empty chat for an unknown id. rabi observes `session_id` from the stream without `create-chat`, and checks that the result id agrees with the first observed id.

Before launching Cursor, rabi creates `.cursor/sandbox.json` with `{"networkPolicy":{"allow":[]}}` (an empty network allowlist) when absent, and ensures `/.cursor/sandbox.json` is listed in the repository common directory's `info/exclude`. Existing sandbox paths are left unchanged, including symlinks; rabi also avoids writing through a symlinked `.cursor` directory. Their network policy remains the user's responsibility. A symlinked common-directory `info` or `info/exclude` is refused rather than written through. Setup is idempotent. `--auto-review` lets Cursor's review service approve tool requests, including some requests to run outside the sandbox. rabi counts completed `tool_call` events requesting `TYPE_INSECURE_NONE` and adds an audit message when the count is nonzero; that count alone never fails a run. The count includes rejected requests carrying that policy and does not prove a command succeeded. rabi neither adds nor removes commit attribution trailers; Cursor CLI configuration controls them.

After reaping Cursor, rabi scans `events.jsonl` once and atomically writes the last result's string `.result` to `answer.md`. A successful parent exit without a valid result is a protocol error (exit 1); `is_error: true` is a parent failure even when the recorded parent `exitCode` is 0. Nonzero parent exits retain their real status, and interrupt/timeout retain 130/124. See [JSON and records](json.md) for stream limits and audit fields.

Claude Code resolves only `claude` on PATH; install Claude Code and run `claude` to log in before launching. New argv is `claude -p --output-format stream-json --verbose --session-id UUID --permission-mode auto --permission-prompts none --model opus --effort high --disallowedTools 'Bash(git push:*),Bash(gh:*),WebFetch,WebSearch'`; resume replaces `--session-id UUID` with `--resume ID`. The saved prompt is stdin and cwd is the workspace. rabi generates a UUID v4 for each new session, records it as the launch's `requestedSessionId`, and only saves a resumable parent id after observing the stream and validating `system/init.permissionMode` as `auto`. A different observed id stops the parent with an error; an inconsistent new session is not saved as resumable. A missing or different init permission mode also stops it with an error and guidance to check Claude settings such as `disableAutoMode`; there is no bypass fallback. Claude does not prepare workspace settings files.

Claude session probing looks for `<config>/projects/*/ID.jsonl`, where `<config>` is nonempty `$CLAUDE_CONFIG_DIR`, otherwise `$HOME/.claude`. A matching file confirms presence. Absence is unknown because Claude's storage layout is internal, so rabi attempts resume and reports any launch failure without starting a fresh session automatically. Session ids are validated before looking up files.

Claude uses the same result finalization and status precedence as Cursor. A null or missing result string produces no `answer.md`; on an ordinary successful exit it is a protocol error. Interrupt and timeout still return 130 and 124 even when Claude emits `is_error: true` with a null result and exits 0. A nonzero parent exit remains a parent failure, including unknown-session errors without an init event.

`list` and `show` expose the current parent run without changing its pointer, state, or lock. JSON workspace objects include `run` (null when absent or unreadable, with a warning for invalid data), containing the provider, run state, session id, skill, launch count, and latest launch details and existing absolute log/answer paths. `running` requires both a running record and a live lock holder pid or process group; a stale running record is displayed as `stopped`. Text `list` adds `run:STATE`; `show` adds Run, Session, Last launch, Answer, and Log lines when available. `--names` and `--paths` keep their existing output. These states describe the parent process, not task completion.

## Creating, adopting, and forgetting

`create [NAME]` makes a new branch from `--base`, defaulting to the remote default branch and then the local default branch. An omitted name is generated. A name that is already a local branch or locally observed remote-tracking branch exits 4 (`exists_remote`), without fetching; use `--branch` to use that branch. A qualified `--branch remote/name` uses local `name` or creates it tracking the observed remote ref. Multiple remote matches exit 2 and list the choices.

`--pr NUMBER|URL` uses the PR head branch, with `owner/branch` for forks. Forks and deleted heads use `pull/N/head` without setting an upstream. `--issue NUMBER|URL` alone creates `issues/N` and defaults the purpose to the issue title. With `--pr` or `--branch`, it only adds a link. An explicit NAME overrides the workspace name; an existing branch retains its branch name. `--base`, `--branch`, and `--pr` are mutually exclusive. `--detach` accepts `--base` and `--issue`.

An existing workspace exits 4 (`exists`). With `--reuse`, a workspace matching the requested base, branch or PR and any requested issue returns successfully without copying files or running hooks, even after a failed setup. A mismatch still exits 4. Repeated reuse preserves creation details and existing purpose. `--no-setup` skips copying and hooks and cannot be combined with `--copy-file`.

`adopt PATH` records an existing linked Git worktree of the selected repository without running setup. It accepts `--name`, `--base`, `--purpose`, `--pr`, and `--issue`. `--base` optionally records the sync target for the existing checkout; when omitted, the target is unknown (`null`). Unknown creation time and creation commit are null. An already recorded path exits 4; a path that is not a linked checkout of this repository exits 3.

`forget SEL...` drops only records, including intent on the primary checkout. Files, branches and Git worktree registrations remain. It accepts the shared workspace selectors and resolves every selector before dropping any records.

In a single-branch or otherwise narrow-refspec clone, `create --pr` writes `branch.<b>.remote/merge` so `git pull` works, but `@{upstream}` and ahead/behind do not resolve because rabi does not change `remote.origin.fetch`.

## Existing branches, detached checkouts, and reuse

Run these in primary with an existing `origin/existing` tracking ref. `branch-example` uses a new branch; `snapshot` has detached HEAD. Reuse returns the matching workspace without setup:

```sh
rabi create branch-example --base origin/main
rabi create --branch origin/existing
rabi create snapshot --detach --base main
rabi create branch-example --base origin/main --reuse
```

## Several agents in one repository

Start in primary with a local `main` branch and a fetchable `origin` remote. Each agent records its workspace name or absolute path; handing off work means sharing that identifier.

```sh
rabi create feature/auth --base main --purpose 'agent 1: authentication' --json
rabi create feature/tests --base main --purpose 'agent 2: tests' --json
rabi exec feature/auth -- git status --short
rabi show feature/auth --json
rabi path feature/tests
rabi set feature/auth --purpose 'review authentication' --pr 774 --base main
rabi show pr:774 --json
rabi set feature/auth --unset purpose --unset pr --unset issue
rabi list --kind workspace --names
rabi list --kind primary --paths
rabi list --json
rabi sync --all --dry-run --json
rabi sync --all --json
```

Setting a link number stores metadata without a GitHub lookup. Creating from a PR or issue uses authenticated `gh`; these independent examples follow the command help and require real links from your repository:

```sh
rabi create --pr 123
rabi create --issue 456 --base main
```

To record a checkout made by Git, run this from primary, with `primary` set to its absolute path:

```sh
git worktree add "$primary/../review" -b review main
rabi adopt "$primary/../review" --name review --base main --purpose 'review existing work'
rabi forget review
```

Forget leaves the checkout and branch in place. See [safety](safety.md) for retirement and [hooks](hooks.md) for preparation.

## Manual workspace flow

For work outside the factory lifecycle, an operator can manage a PR manually and record its link on a workspace. This example needs authenticated `gh` and real issue/PR numbers. Start with default base `origin/main`. Agents only edit, check and commit locally; the operator handles publication outside the agent. Prefer the [task lifecycle](#task-lifecycle) for deterministic publication and merge gates.

```sh
export RABI_NO_INPUT=1
rabi create --issue 812 --base origin/main --json
cd "$(rabi path issues/812)"
# Edit, test and commit locally; the operator publishes outside the agent.
rabi set --pr 853 --json
rabi sync --json
rabi show pr:853 --json
primary=$(rabi show --json | python3 -c 'import json,sys; print(json.load(sys.stdin)["data"]["workspace"]["repo"]["root"])')
cd "$primary"
rabi remove pr:853 --json
rabi gc --json
```

After integration, remove deletes a branch only with preservation evidence; otherwise it keeps the branch with a warning. Sync auto mode merges published work when integration is needed. A conflict exits 5 and rolls back unless `--keep-conflicts` was requested. After partial removal (exit 6), fix the cause and use the returned retry command. See [safety](safety.md) and [sync](sync.md).

## Global options

| Option | Meaning |
|---|---|
| `-R, --repo <value>` | Select a repository by checkout root path starting with /, ./, ../, or ~ (also . and ..), or host/owner/repo (owner/repo uses the default host) at the clone-root location used by clone. Prefix relative paths with ./; subdirectories and .git paths are rejected. The directory must exist and match that repository. Inspection commands with optional SEL use this checkout when omitted (shorthand uses primary). Mutating commands with optional workspace SEL default to cwd, including when -R names a different checkout in the same repository, and refuse when cwd is outside this repository; explicit . always uses cwd. It may appear with the other options or precede the command. For exec, put this before SEL (the workspace selector). |
| `--output <value>` | Select text or json on JSON-capable commands; overrides RABI_OUTPUT |
| `--json` | Alias for --output json on JSON-capable commands |
| `--no-input` | Never prompt; also enabled by CI, JSON, RABI_NO_INPUT, or no stdin/stderr TTY |
| `-h, --help` | Show text help |
| `-v, --version` | Show the application version; supports --json |

Repository commands operate on one repository: the current checkout or `-R` selection. Canonical names resolve directly to the ghq-compatible clone location and require a matching existing checkout; see [repository targeting](configuration.md#targeting-a-repository).

`-R` may precede the command. For `exec`, put rabi options before SEL and always use `--` before the child command. `exec`, `completions`, and `shell-init` reject explicit JSON; the script commands ignore `RABI_OUTPUT`. See [JSON output exceptions](json.md).

## Command syntax and specific options

Common options above apply where listed in command help. Each table below lists only command-specific options.

### rabi create

Create a workspace from a new branch, existing branch, pull request, issue, or detached commit

Usage: `rabi create [NAME] [--base REF | --branch BRANCH | --pr REF] [--issue REF] [--detach] [options]`

| Option | Meaning |
|---|---|
| `--copy-file <value>` | Extra gitignore pattern of files to copy from the primary checkout. Can be used multiple times. Only gitignored matches are copied |
| `--base <value>` | Base ref for a new branch or detached checkout; defaults to the remote default branch, then the local default branch |
| `--purpose <value>` | Free-text description of the task this workspace is for |
| `--pr <value>` | Create from a GitHub pull request number or URL, linking the PR; requires authenticated gh |
| `--issue <value>` | Link a GitHub issue number or URL; without --branch/--pr, default name is issues/N and purpose is its title |
| `--no-setup` | Skip all setup: no copying or hooks; records setup.state skipped. Cannot be combined with --copy-file |
| `--branch <value>` | Use an existing local branch or locally observed remote-tracking branch; no fetch. Pass remote/branch to select a remote |
| `--detach` | Create a detached checkout at --base |
| `--reuse` | Return an existing workspace only when its source matches; skip all setup. Mismatches exit 4 exists |

### rabi list

List all workspaces

Usage: `rabi list [--repo <ref>] [options]`

| Option | Meaning |
|---|---|
| `--names` | Output only workspace names (for scripts and automation) |
| `--kind <value>` | Filter by workspace or primary |
| `--paths` | Output only absolute paths, one per line |

### rabi gc

Plan stale workspace cleanup; remove eligible candidates with --apply

Usage: `rabi gc [--merged] [--closed-pr] [--orphaned] [--older-than D] [--apply] [--keep-branch] [--no-hooks]`

| Option | Meaning |
|---|---|
| `--apply` | Apply the plan; otherwise return plan:true with exit 0 |
| `--merged` | Select workspaces integrated into their recorded base, including squash/rebase verified by exact tree entries and merged PR evidence |
| `--closed-pr` | Select linked PRs that are closed or merged; missing gh is reported as unavailable |
| `--orphaned` | Select workspaces whose directory is missing, whose git registration is prunable, or whose branch ref is gone. A metadata record whose directory is already gone is dropped without deleting a directory git does not list |
| `--older-than <value>` | Narrow evidence-based candidates to known createdAt at least D ago (positive integer plus m, h, d, or w); age alone never selects a workspace |
| `--keep-branch` | Always keep branches when removing checkouts |
| `--no-hooks` | Remove matching workspaces without running pre-remove hooks. This does not trust the repository. gc never asks for trust |

### rabi trust

Manage repository execution trust

Usage: `rabi trust <add|remove|list> [options]`

### rabi trust remove

Remove execution trust for a repository

Usage: `rabi trust remove [REPO] [options]`

### rabi exec

Execute a command in a workspace directory

Usage: `rabi exec [--repo <ref>] [--no-env] [SEL] -- COMMAND [ARG...]`

`--no-env` skips the primary checkout's declared execution environment and its value validation, and silences `env_untrusted`; TOML syntax and structure are still checked. Trusted exec applies `[env]` before child command lookup; untrusted exec warns and continues without it, never prompting. See [execution environment](configuration.md#repository-execution-environment).

### rabi config

Read and write user configuration

Usage: `rabi config <get|set|unset|list> [options]`

### rabi config get

Show an effective config value

Usage: `rabi config get KEY [--sources] [options]`

| Option | Meaning |
|---|---|
| `--sources` | Include source (config, env, default) and detail for every effective value |

### rabi config set

Set a user config value

Usage: `rabi config set KEY VALUE [options]`

### rabi config unset

Unset a user config value

Usage: `rabi config unset KEY [options]`

### rabi clone

Clone a Git repository into the ghq-compatible layout

Usage: `rabi clone <url|host/owner/repo|owner/repo> [options]`

| Option | Meaning |
|---|---|
| `--branch <value>` | Branch to check out when the repository is cloned |
| `--depth <value>` | Create a shallow clone with this many commits. Must be a positive integer |
| `--update` | Fetch origin when the repository already exists at the destination |

### rabi --version

Show the application version

Usage: `rabi --version [--json]`

### rabi sync

Fetch and sync selected workspaces; advance primary explicitly with --main

Usage: `rabi sync [SEL... | --all | --main] [--auto | --rebase | --merge] [--rewrite-published] [--keep-conflicts] [--dry-run]`

| Option | Meaning |
|---|---|
| `--all` | Sync every workspace in this repository |
| `--main` | Also fast-forward primary, only when on the default branch; may combine with SEL or --all |
| `--auto` | Rebase unpublished commits and merge published commits; overrides sync.strategy |
| `--rewrite-published` | Allow rebasing published history; permission only, does not select rebase |
| `--dry-run` | Fetch and report plan:true without changing checkouts, local branches, or workspace records |
| `--rebase` | Choose the rebase strategy |
| `--merge` | Merge the base instead of choosing automatically |
| `--keep-conflicts` | Leave conflicts in progress; exactly one workspace target required |

### rabi config list

Show all effective config values

Usage: `rabi config list [--sources] [options]`

| Option | Meaning |
|---|---|
| `--sources` | Include source (config, env, default) and detail for every effective value |

### rabi trust add

Show hooks and execution environment and trust a repository without prompting

Usage: `rabi trust add [REPO] [options]`

### rabi trust list

List trusted repository common directories

Usage: `rabi trust list [options]`

Listing uses the same store as execution trust checks. See [repository trust storage](configuration.md#repository-trust-storage) for the config path, legacy fallback, and migration on write.

### rabi help

Show command help or the complete machine-readable command contract

Usage: `rabi help [COMMAND...] [--json]`

### rabi show

Inspect a workspace and its intent and observed state

Usage: `rabi show [--repo <ref>] [SEL] [options]`

### rabi path

Output only the filesystem path of a workspace

Usage: `rabi path [--repo <ref>] [SEL] [options]`

### rabi set

Update workspace purpose, base and links

Usage: `rabi set [--repo <ref>] [SEL] [options]`

| Option | Meaning |
|---|---|
| `--purpose <value>` | Replace the recorded purpose |
| `--pr <value>` | Replace the linked pull request. A number or an http(s) URL |
| `--issue <value>` | Replace the linked issue. A number or an http(s) URL |
| `--base <value>` | Set and validate the base ref used by sync; stored as a full ref name |
| `--unset <value>` | --unset FIELD clears one of purpose, base, pr or issue per occurrence. Repeat the flag to clear several fields. Cannot set and unset the same field. |

### rabi adopt

Manage an existing linked checkout without running setup

Usage: `rabi adopt PATH [--name NAME] [--base REF] [--purpose TEXT] [--pr REF] [--issue REF]`

| Option | Meaning |
|---|---|
| `--name <value>` | Workspace name; defaults to the observed checkout name |
| `--base <value>` | Optionally record the sync target for the existing checkout; unknown (null) when omitted |
| `--purpose <value>` | Free-text description of the task this workspace is for |
| `--pr <value>` | Intent to record |
| `--issue <value>` | Intent to record |

### rabi forget

Drop workspace records while preserving checkouts and branches

Usage: `rabi forget SEL...`

### rabi setup

Prepare a workspace again: copy ignored files from the primary checkout, then run trusted setup hooks

Usage: `rabi setup [SEL] [--copy-file PAT] [--no-hooks] [--source-checkout PATH]`

| Option | Meaning |
|---|---|
| `--copy-file <value>` | Extra gitignore pattern of files to copy from the primary checkout. Can be used multiple times. Only gitignored matches are copied |
| `--source-checkout <value>` | Read .rabi.toml from this checkout in the same repository, preserving the original hooks when retrying setup . from the target workspace. Copies still come from the primary checkout |
| `--no-hooks` | Copy files only; skip setup hooks without recording trust |

### rabi remove

Retire workspaces, deleting branches only when preserved

Usage: `rabi remove SEL... [--keep-branch] [--delete-unpreserved-branch] [--discard-changes] [--no-hooks] [--source-checkout PATH] [--dry-run]`

| Option | Meaning |
|---|---|
| `--source-checkout <value>` | Read pre-remove hooks from this checkout in the selected repository; preserves the original hook source when retrying from primary |
| `--discard-changes` | Allow losing modified/staged tracked files, non-ignored untracked files, and submodule contents |
| `--delete-unpreserved-branch` | Allow deleting an unpreserved branch or detached commits |
| `--dry-run` | Return a plan without running hooks or changing files, refs, or records |
| `--keep-branch` | Delete the workspace but keep its branch |
| `--no-hooks` | Delete the workspace without running pre-remove hooks. This does not trust the repository |

### rabi completions

Output a completion script for bash, zsh or fish

Usage: `rabi completions bash|zsh|fish`

### rabi shell-init

Output a shell function for rabi cd in bash, zsh or fish

Usage: `rabi shell-init bash|zsh|fish`

## Doctor

`rabi doctor [-R REPO] [--json|--output text|json]` reports repository and environment settings that weaken a deterministic merge flow. Repository selection uses the shared global `-R/--repo` rules, before or after the command. No selector or other positional argument is accepted.

Doctor uses the existing GitHub CLI identity/host lookup, GET API requests, the default branch's configured push remote URLs (`branch.<branch>.pushRemote`, `remote.pushDefault`, `branch.<branch>.remote`, then `origin`), and workflow filenames from its locally available committed tip (remote-tracking tip preferred, local branch fallback). It never fetches; a remote-tracking tip can be stale. Git 2.44 or later is needed for protected object reads with `--no-lazy-fetch`. It lists committed `.github/workflows/*.yml` and `*.yaml` files for manual review, excluding nested directories, and does not read workflow contents or parse workflow YAML. It reads no policy from the working tree or index, does not depend on policy CI configuration, runs no hooks, and writes no settings, refs, objects, or records.

Protection findings inspect rulesets only, not classic branch protection. Workflow enumeration still uses the fetch remote independently of push-remote overrides. Each file produces an informational `workflow_review_manually` finding asking you to review its triggers and permissions; no workflow files means no workflow findings.

Text prints one `WARN|INFO <code>: <message>` line per finding and warning/info counts; an empty report says `No findings`. JSON uses the schema 2 envelope with `data: {repository, defaultBranch, findings, counts: {warning, info}}`. Repository is `host/owner/name` (null if unavailable); defaultBranch is the branch name (null if unknown). Each finding has `code`, `level`, `message`, and `detail`. Findings live in `data.findings`, including warnings; the envelope remains successful.

Findings always exit 0, including `could_not_check` for inaccessible APIs, missing authentication, missing default branch, or unavailable local objects. Invalid repositories, bad `-R`, and usage errors retain existing error codes. Doctor only reports and never blocks another command. See [safety](safety.md#doctor-findings) for finding meanings and inspection limits.
