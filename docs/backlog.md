# Backlog

## Scope PR CI runs to the jobs a change needs (asked by the owner, 2026-11-28)

A pull request runs every CI job, whatever files it touches. Run only the jobs
whose inputs changed, judged from the PR's changed files. Not started.

- **What exists:** pull requests run `ci.yml` in full; no workflow filters by
  path.
- **How, without a new dependency:** a first job lists the PR's changed files
  against its base (`git diff --name-only`) and maps them to the jobs that need
  them, and the other jobs read its outputs in their `if:`. Changes to
  `.github/`, the lockfile or the toolchain pin select everything; in a Cargo
  workspace a changed crate selects its reverse dependencies too. A path-filter
  action such as `dorny/paths-filter` would be a new dependency, which is the
  owner's call.
- **Keep:** pushes to the default branch, tags and scheduled runs still run
  everything. A skipped job says why in the run summary rather than passing
  silently, and since a job skipped by `if:` reports as skipped, required checks
  and any release job's `needs` must tolerate it; one summary job to require is
  the usual answer.

## CI

- **Nothing checks the minimum Rust.** No CI job builds on `rust-version`
  (1.91), and edition 2021 resolves dependencies without regard to it, so a
  dependency update can silently need a newer Rust. Options: an MSRV build job,
  or `resolver = "3"` / `[resolver] incompatible-rust-versions = "fallback"`.
- **The release through the shared actions is unverified until the next tag.**
  `.github/workflows/ci.yml` publishes through kryptic-sh/actions, which no
  langr tag has gone through yet. `publish-crates` needs a `release` environment
  restricted to `v*` tags and holding `CARGO_REGISTRY_TOKEN`. The environment
  and its tag policy exist (created 2026-12-14); the secret is an org secret
  today, and the owner moves it into the environment's secrets. Until then the
  org secret is what `publish-crates` reads.
