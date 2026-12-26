# Approval policy

By default, every PR may be approved and merged automatically by automation once required CI is green and review passes for the current HEAD. A maintainer is informed afterwards.

This default includes source code, documentation, policy and gate documents (`risk-tiers.md`, `CONTRIBUTING.md`, `REVIEW.md`, `AGENTS.md`, and the PR template), repository hook/env configuration, and GitHub-only release changes (version bumps, tags, and GitHub Releases). These are not escalation reasons by themselves.

Read the full proposed diff against its merge-base and relevant context. Escalate to **high** only when the change:

- Can affect pay-as-you-go cost paid by the repository or project: GitHub Actions minutes, workflows, runners, CI configuration, infrastructure, or paid APIs or services that the project pays for. Running coding agents or provider sessions (for example Claude Code or Codex) on the invoking user's own provider account is not a cost escalation by itself.
- Adds an integration with a new external service, network endpoint, or hosted service dependency. Existing GitHub/git usage is not new.
- May add personal or confidential information: secrets, tokens, credentials, real names, personal emails, local absolute paths, hostnames, or private repository names.
- Publishes to or writes to any external service other than GitHub.

Also escalate to high if the risk assessment or review could not be completed, failed, or is uncertain.

| Tier | human_review | Meaning |
|---|---|---|
| low | no | Not escalated; behavior-neutral changes may use this tier. Merge automatically after the gates pass. |
| medium | no | Not escalated; default for other changes. Merge automatically after the gates pass. |
| high | yes | Escalated; a maintainer must approve the exact HEAD SHA before merge. |

Security issues or bugs found by review or CI must be fixed before merge regardless of tier. Auto-approval never skips them. Respond to every finding and resolve every Important under [REVIEW.md](REVIEW.md).

Record the assessment in the PR Risk section when a PR exists. Keep all six keys, explain the changed behavior and evidence in `reason`, and describe any uncertainty.

```yaml
tier: <low|medium|high>
human_review: "<yes|no>"
reason: "<reason and evidence>"
affected_paths:
  - "<path>"
uncertainty: "<remaining uncertainty or none>"
assessed_sha: "<full git HEAD SHA>"
```

## Merge checks

Use the policy on the base branch to assess the proposed change. For changes under `.github/` or to the policy itself, explain why the change does or does not meet an escalation condition. In particular, check whether changes to workflows could affect billed usage.

Verify these GitHub checks on the exact PR head: `Rust fmt`, `Rust clippy`, `Rust test`, `Rust test (musl)`, `Installer (ubuntu-latest)` and `Installer (macos-latest)`. Also verify any applicable packaging checks and branch protection requirements. A missing check is not a pass.

Once review, required checks and any required approval are complete, use `gh pr merge --squash --match-head-commit <sha>` with the verified full HEAD SHA for every tier.

An assessment of uncommitted changes is provisional. Assess the final committed HEAD; a new HEAD requires reassessment and updated CI and review. Approval covers one full HEAD SHA, so high changes require renewed approval for a new HEAD.

## Merging escalated changes

After the gates pass, the designated maintainer (`aku11i`) must personally approve the exact HEAD on the GitHub PR. Verify that the maintainer's latest decisive review is an undismissed `APPROVED` review for the current full HEAD SHA (`commit_id`). If approval is missing or cannot be verified, do not merge. Automation must never submit approval on the maintainer's behalf, create an approval status or bypass branch protections.
