# 01 — CI and release

CI and the release moved onto the shared actions of kryptic-sh/actions, pinned
by commit, with a version comment, in `.github/workflows/ci.yml`.

Moved: the check jobs onto `rust-setup`, `machete` and `cargo-deny`, with a new
`cargo-audit` job and a `package` dry run; the release into `preflight` (tag
against `Cargo.toml`), `github-release` and `publish-crates` (with a crates.io
check), a `rehearse-release` job on main, and the `ci-result` and
`tag-release-status` verdicts. The separate `publish.yml` is gone: the tag
check, the already-published skip and the rate-limit retries it did are now the
preflight job and `crates-publish`. `cron.yml` stays as the weekly cargo-deny
run, now through the shared action.

Unverified: no langr tag has gone through the actions, and the `release`
environment's `CARGO_REGISTRY_TOKEN` is not set yet (`docs/backlog.md`).

Closes when a tag releases through the actions and the version is on crates.io.
