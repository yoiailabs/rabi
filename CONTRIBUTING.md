# Contributing to Phantom

Build with the Rust version pinned in `rust-toolchain.toml` and Git 2.44+
on macOS or Linux. Development targets `main` in `yoiailabs/rabi`.
The executable and Cargo package are `phantom`.

```sh
cargo run --locked -- --help
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
sh tests/install/run.sh
```

`mise.toml` has optional `fmt`, `clippy` and `test` aliases. It does not
install tools. When updating the Rust toolchain, update the repeated pins in
both workflows as well. Only change `rust-version` when the MSRV changes.

## Code and tests

- Separate parsing, workspace logic and Git invocation. Use `Result` for
  errors, not panics. Avoid shell interpolation. The rabi-specific command
  examples in [AGENTS.md](AGENTS.md) describe the previous product; for
  Phantom use `phantom help` and [the CLI reference](docs/commands.md).
- Add focused tests with temporary Git repositories (`tests/cli.rs`). Run
  them with `cargo test --locked --test cli`. Include refusal paths, stream
  handling, file preservation and simultaneous use where applicable.
- Keep `README.md` and `README.ja.md` aligned, including identical code blocks.
  Check examples against the CLI. Update [the reference](docs/commands.md),
  [the bundled skill](skills/phantom/SKILL.md) and the Unreleased changelog
  as appropriate. Run `cargo test --locked --test docs`.
- Use English for code, documentation (except the Japanese README), issues and
  pull requests. Use conventional commits. Never commit tokens or private data.

## Pull requests

### Review process

This process applies to this repository. Use [REVIEW.md](REVIEW.md) for review output and [risk-tiers.md](risk-tiers.md) for merge decisions; these are development practices.

1. Implement and run the required checks above. Classify the full proposed change under [risk-tiers.md](risk-tiers.md), judging behavioral and security impact. Before opening a draft PR against `main`, obtain a read-only review of the full diff against its merge-base, including the task, completion criteria, repository guidance, and actual check results.
2. Findings use [Important], [Nit], or [Pre-existing], with file:line evidence and bug class grouping. Respond to every finding: fixed, or declined with a reason. Fix the whole bug class. Resolve every Important before merging; a declined Important requires reviewer agreement.
3. After fixes, rerun affected checks and have the changes reviewed. Verify prior findings and responses as well as any new issues. Review must cover the current HEAD before merge.
4. For changes to trust, hooks, delete/remove (including gc), or sync behavior, use the focused security review practice in [REVIEW.md](REVIEW.md). This is not a separate merge gate; address findings under the same response and Important rules.
5. Assess the final committed HEAD and record the risk assessment using the YAML block in [risk-tiers.md](risk-tiers.md). When a PR is requested, open a draft using the four template sections: Summary, Testing, Risk, How to revert. Include commands and observed results, verification gaps, reviewed HEAD SHA, review results, and the risk assessment.

By default, automation may approve and merge low/medium changes after required CI is green, review passes, every finding has a response, and no Important remains unresolved; a maintainer is informed afterwards. Only the escalation conditions in [risk-tiers.md](risk-tiers.md) require high with `human_review: "yes"` and approval by a maintainer for the exact full HEAD SHA. A failed, incomplete, or uncertain assessment or review is high. Security issues and bugs must be fixed regardless of tier. A new HEAD requires reassessment, updated checks and review, and renewed approval for high.

All merges use `--match-head-commit` with the verified full SHA. Approval recording, `rabi task merge`, and floors follow [risk-tiers.md](risk-tiers.md).

## Distribution boundaries

This rebuild is source-only. Do not bump versions in feature PRs. A future
breaking release needs a separate major version PR (`chore(version): vX.Y.Z`)
that updates Cargo.toml and Cargo.lock together. Review it under the same
policy. Merging does not tag or publish.

The existing packaging workflow's PR path builds and smoke-tests four targets;
only a separate, explicitly authorized manual dispatch against a reviewed draft
can publish. New archive names use `phantom-cli-v...` so the installer cannot
mistake old `phantom-v...` or `rabi-v...` archives for this CLI. Keep checksums,
attestations, draft identity and immutable-release checks intact. Never change
an existing published release or tag. See the [historical release procedure](https://github.com/yoiailabs/rabi/blob/v8.2.4/CONTRIBUTING.md)
for rabi. Its governance tooling is separate from Phantom's user commands.
