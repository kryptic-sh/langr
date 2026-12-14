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

- **The lockfile needs a newer Rust than `rust-version` declares.** Cargo.toml
  says `rust-version = "1.84"`, but after the 2026-12-14 dependency update
  several crates on default paths need 1.85 (`clap`, `getrandom` 0.4 through
  tokenizers and ahash, `unicode-segmentation` 1.14, `windows-sys` 0.101), and
  the optional `ureq` path needs 1.88 (`icu_properties` and `icu_normalizer` 2.4
  through url and idna). The old lock already needed 1.86 on that path. Clippy's
  `incompatible_msrv` lint already fails CI on main (since 2026-11-28) on
  `str::floor_char_boundary` in `Detector::detect` (`src/detect.rs`), stable
  since 1.91, so `CI result` stays red until this is settled. Edition 2021
  resolves without regard to `rust-version`, and no CI job builds on the
  declared minimum. Raise `rust-version` (to 1.91 for the code as it is), or
  replace the call and add a minimum-version check to CI; either is the owner's
  call.
- **The release through the shared actions is unverified until the next tag.**
  `.github/workflows/ci.yml` publishes through kryptic-sh/actions, which no
  langr tag has gone through yet. `publish-crates` needs a `release` environment
  restricted to `v*` tags and holding `CARGO_REGISTRY_TOKEN`. The environment
  and its tag policy exist (created 2026-12-14); the secret is an org secret
  today, and the owner moves it into the environment's secrets. Until then the
  org secret is what `publish-crates` reads.
