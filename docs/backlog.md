# Backlog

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

## Bugs found while planning the refactor (2026-12-23)

Found by reading the code. None is fixed, and none was reproduced by running the
program. Each fix needs a test seen to fail without it.

- **A bad model can panic `detect`.** `score` reads `languages[0]`, which is
  empty when every posterior is zero, negative or NaN, or a weight is NaN (NaN
  passes `w <= 0.0`). `LangModel::validate` ignores probabilities and weights,
  and `Detector::new` and the public `Deserialize` skip it.
  `langr-train --add-k NaN` writes such a model. Slice 0 of
  [plan 02](plan/02-refactor.md).
- **`langr-corpus` can report a truncated file as `Added`.** `write_lines` never
  flushes its `BufWriter`, so an error on the last write is dropped.
- **`--top-k 0` trains a model that only answers `und`.** `train` empties every
  posterior and reports success. `TrainConfig` is not validated: a negative or
  NaN `add_k` is accepted too.
- **Swahili gets two labels.** `flores_alias` maps `swh` to `swc`, and the
  released model has `swc`, while `CC100_LANGS` and `WIKIPEDIA_LANGS` map `sw`
  to `swh`. A mixed corpus trains two Swahili classes.
- **The FLORES script depends on archive order.** `fetch_flores` drops the
  script suffix and keeps the first file per language code, so a language
  shipped in two scripts (such as `zho_Hans` and `zho_Hant`) gets either one.
  Not checked against the tarball.
- **`scripts/fetch-tokenizer.sh` saves HTTP error pages.** `curl` runs without
  `-f`, so an error response becomes `tokenizer.json` and the script prints
  "done". It also fetches `main` and does not check the SHA-256 that
  `models/manifest.json` pins.
- **A failed `langr-corpus` run exits 0.** Failed downloads are only printed. A
  `--langs` code a fixed-list source does not have is ignored without a word.
  `--retries 0` reports every job as failed with an empty message.
- **Training can depend on directory order.** `count_lang_dir` reads files in
  `read_dir` order and stops at `max_tokens_per_lang`, so a capped language
  counts different files on different filesystems, against the exact rebuild
  `MODEL_CARD.md` describes.
- **`calibrate` can count a sample twice.** A bucket's upper edge is `lo + 0.1`,
  which in `f32` is above the next bucket's lower edge at 0.7 and 0.9.

## Migrate off `bincode` 1.3

`bincode` 1.3 is unmaintained (`RUSTSEC-2025-0141`, ignored in `deny.toml`).
`bincode` 3.0.0 is only a `compile_error!`, so the open dependency pull request
for it cannot pass and should be closed. The options are `bincode` 2 or another
serializer, which is a new dependency and the owner's call. A change to the
serialized layout bumps `MODEL_VERSION`; whether `bincode` 2 can keep the 1.3
layout is not checked here.

## Keep binary-only dependencies out of library builds

Library users also build `anyhow`, `clap` and `serde_json`, which only the
binaries and examples use. Options: (a) a default-on `cli` feature that they
require, so users opt out with `default-features = false`; (b) leave it.
Recommended: (a), after the typed error of [plan 02](plan/02-refactor.md). The
owner decides.
