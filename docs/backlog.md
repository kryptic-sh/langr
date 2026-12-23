# Backlog

## Write a refactor plan: file sizes, seams and names (asked by the owner, 2026-12-23)

`AGENTS.md` now carries the org-wide rules on file size, seams, splitting and
naming. Write the plan that brings this repo in line with them, as
`docs/plan/NN-file-splits.md`, listed in `docs/plan/00-index.md`. No split
starts before the plan is reviewed.

No file is past the limits (1,500 production or 3,000 test lines) at `8c47caf`,
so the plan may turn out to be a short list, or to find nothing to do. The
largest are `src/bin/corpus.rs` (509), `src/train.rs` (234), `src/detect.rs`
(165) production lines.

The plan needs:

- **Seams.** Read each file whole and list its responsibilities; name each new
  module for what it owns. The line counts say where to look, not where to cut.
- **Long functions** that need cutting at their steps, whatever their file's
  size (not measured yet).
- **Names** that break the naming rules, listed from a read of the CLI flags,
  constants, tests and modules (not checked yet; a search of `src` and
  `examples` found no environment variable read). Existing names that break the
  rules are renamed too, each in a commit of its own.
- **Order:** one slice per file, set against the other open plans and branches
  that touch the same files.

## Ignore `/test/` and keep repository docs out of the crate

- `langr-corpus` writes held-out third-party text to `test/` by default
  (`--test-out`), and `.gitignore` has no `/test/` line.
- `exclude` in `Cargo.toml` lists neither `/AGENTS.md` nor `/docs`, so both ship
  in the published crate.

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
