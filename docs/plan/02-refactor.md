# 02 — Refactor: seams, names and idiom

## Status

Planned on 2026-12-23, at the owner's request. Nothing is done, and no slice
starts before the owner says so. The rules are in [AGENTS.md](../../AGENTS.md).

## Survey

All Rust files, scripts and workflows were read in full. No file is past the
limits, and none is over 1,000 production lines. Two files hold a second
responsibility. Production / inline-test lines:

| File                | Lines    | Verdict                                                                                        |
| ------------------- | -------- | ---------------------------------------------------------------------------------------------- |
| `src/bin/corpus.rs` | 509 / 0  | to `src/bin/corpus/main.rs`, with `sources` (what to download) and `flores` (the eval tarball) |
| `src/train.rs`      | 234 / 0  | `train/count.rs` (reading and counting the corpus); estimating the table stays                 |
| `src/detect.rs`     | 165 / 61 | leave: the detector and its scoring                                                            |

The rest need no split.

## Long functions

| Function                    | Cut into                                                                |
| --------------------------- | ----------------------------------------------------------------------- |
| `main` in the corpus binary | `collect_jobs` (still runs `fetch_flores`), `run_jobs`, `print_summary` |
| `train`                     | `token_entry`: one token's posterior and weight                         |

`score` and `fetch_flores` stay whole: each is one loop and its result.

## Names

| Old                     | New                     | Kind                    | Users see it | Why   |
| ----------------------- | ----------------------- | ----------------------- | ------------ | ----- |
| `--train`               | `--train-sentences`     | `langr-corpus` flag     | yes          | rule  |
| `--min`                 | `--min-sentences`       | `langr-corpus` flag     | yes          | rule  |
| `--langs`               | `--lang`                | `langr-corpus` flag     | yes          | rule  |
| `TAG` (in `ci.yml`)     | `LANGR_TAG`             | environment variable    | no           | rule  |
| `--retries`             | `--attempts`            | `langr-corpus` flag     | yes          | taste |
| `--max-tokens`          | `--max-tokens-per-lang` | `langr-train` flag      | yes          | taste |
| `--min-count`           | `--min-token-count`     | `langr-train` flag      | yes          | taste |
| `sample-corpus/de` `en` | `deu` `eng`             | directories (ISO 639-3) | yes          | taste |
| `sample-corpus/es` `fr` | `spa` `fra`             | directories (ISO 639-3) | yes          | taste |

- The rows marked "taste" happen only if the owner says so (decision 3).
- `--train` and `--min` gain their unit. A repeatable flag is singular (comma
  lists still work). Every variable the project defines takes its prefix.
- An old flag is rejected by clap, so nothing is silently ignored. A user
  changes scripts to the new spelling.
- A model trained from a renamed sample corpus would emit `fra`, not `fr`. A
  model trained before keeps `fr`, and nothing warns a caller that compares
  codes. The changelog entry must say this.

## Rust idiom

- **Edition.** `Cargo.toml` has `edition = "2021"`; `rust-version` 1.91
  allows 2024.
  - One pattern is an error in 2024: `.filter(|(_, &v)| v > 0.0)` in `score`
    becomes `.filter(|&(_, &v)| v > 0.0)`.
  - rustfmt's 2024 style changes `lib.rs`, `detect.rs`, `model.rs`,
    `tokenizer.rs`, `train.rs` and the `corpus`, `pack` and `train` binaries
    (mostly import order; checked with `rustfmt --edition 2024 --check`).
  - 2024 selects resolver 3, so dependency updates respect `rust-version`.
- **Lints.** No `[lints.clippy]`. Add the shared list. Reading finds one
  `use_self` (`LangModel::load`); clippy decides the rest.
- **Errors.** The library returns `anyhow::Result` from 9 public functions
  (`grep -n -- '-> Result' src/detect.rs src/model.rs src/tokenizer.rs src/train.rs`,
  less the private `count_corpus` and `count_lang_dir`). See the next section.
- **Stringified errors.** `map_err(|e| anyhow!(…))` drops the source at 4 sites
  (`grep -rn 'map_err(|e| anyhow' src`): two in `Encoder` go to the typed error,
  two in the corpus binary to slice 7. `run_job` also keeps only
  `e.to_string()`, which loses every cause.
- **Missing context.** `count_corpus` and `count_lang_dir` pass I/O errors up
  with no path.
- **`unwrap` on input.** `file_stem().unwrap()` in `eval` and `calibrate`
  becomes `let … else`.
- **Panic on a model file.** `score` indexes `languages[0]`, and nothing checks
  the numbers in a model. Slice 0.
- **Discarded `Result`.** `eval` drops `read_dir` entry errors with
  `filter_map(|e| e.ok()…)`; they are propagated. `write_lines` drops its
  `BufWriter` unflushed, losing the last write's error: it calls `flush()`, with
  context naming the file.
- **Types.** `--source` is a string matched by hand: it becomes a `ValueEnum`.
  The attempt count becomes `NonZeroUsize`, so `run_job` needs no empty
  `last_err` for zero attempts.
- **Repeated defaults.** The `langr-detect` binary writes `0.15` instead of
  `DEFAULT_MULTILINGUAL_THRESHOLD`; `langr-train` repeats every value of
  `TrainConfig::default`. Both read the source of the value.
- **Docs.** No public fallible function has an `# Errors` section.
- **`Debug`.** The public `Detector` and `Encoder` have none.

No `unsafe`, no lint `allow`, and no clone that only quiets the borrow checker.

## The typed error and the public changes

A new private module `error`, re-exported as `langr::Error` and
`langr::ModelDefect`. Both enums are `#[non_exhaustive]`.

| `Error` variant | Fields           |
| --------------- | ---------------- |
| `LoadTokenizer` | `path`, `source` |
| `Tokenize`      | `source`         |
| `ReadModel`     | `path`, `source` |
| `DecodeModel`   | `path`, `source` |
| `ModelVersion`  | `path`, `found`  |
| `InvalidModel`  | `path`, `source` |
| `WriteModel`    | `path`, `source` |
| `ReadCorpus`    | `path`, `source` |
| `LanguageCount` | `found`          |

`ModelDefect` has `TokenPostLen`, `TokenWeightLen`, `LangIdOutOfRange`,
`BadWeight` and `BadProbability`, with the numbers the messages print. Errors
from `tokenizers` and `bincode` are
`Box<dyn std::error::Error + Send + Sync + 'static>`, so neither crate's types
enter the public API. Serializing a `LangModel` cannot fail, so `save` uses
`expect` with that reason and there is no variant for it.

Every public change in this plan:

| Item                                                           | Change                                       | Slice |
| -------------------------------------------------------------- | -------------------------------------------- | ----- |
| `LangModel::load`, `LangModel::validate`                       | refuse non-finite numbers and negative `p`   | 0     |
| `Error`, `ModelDefect`                                         | added                                        | 6     |
| `Detector::load`, `Detector::detect`, `Detector::detect_batch` | return `Error`                               | 6     |
| `LangModel::save`, `LangModel::load`                           | return `Error`                               | 6     |
| `LangModel::validate`                                          | returns `ModelDefect`                        | 6     |
| `Encoder::from_file`, `Encoder::encode`, `train`               | return `Error`                               | 6     |
| `Detector`, `Encoder`                                          | gain `Debug` that prints sizes, not the data | 6     |

- `?` into `anyhow::Error` keeps working.
- `Display` gives only the top message and `source()` gives the cause. The
  tokenizer messages stop embedding it, and a caller that printed `{e:#}` for
  the whole chain must walk `source()` or convert to `anyhow::Error`.
- `anyhow` stays in `[dependencies]`: the binaries use it.
- Slice 6 is breaking, so the release that carries it is 0.2.0.

## Slices, in build order

Every slice is one coder and one review. Each move, cut or rename is its own
commit. A slice that users can see adds its `CHANGELOG.md` entry, under
`Breaking` where the public API or a flag changes.

0. **Fix the `detect` panic,** before any tag. Write the failing tests first.
   `score` skips a weight or probability that is not finite, and returns
   `Detection::undetermined` when no language is left. As a second guard,
   `validate` refuses a non-finite weight and a non-finite or negative
   probability; `Detector::new` and `Deserialize` skip it, so it cannot be the
   only guard. _Proof:_ a zero posterior and a NaN weight no longer panic; a
   model from `--add-k NaN` fails to load. _Keep:_ zero probabilities
   (`--add-k 0`) and tiny negative weights valid. `train` can produce the latter
   by rounding, and `score` already skips them.
1. **`TAG` and package contents,** one commit each. Rename `TAG` to `LANGR_TAG`
   in `ci.yml`. Add `/AGENTS.md` and `/docs` to `exclude` and `/test/` to
   `.gitignore`, and delete that backlog entry. _Proof:_
   `grep -n 'TAG' .github/workflows/ci.yml` shows every use renamed, since both
   users run only on a tag; `cargo package --list` names neither file.
2. **Corpus binary** (`corpus.rs`), four commits:
   1. `git mv` to `src/bin/corpus/main.rs`, with the `[[bin]]` path and the
      `src/bin` sentence in AGENTS.md.
   2. Move `Decomp`, `Job`, `SourceSpec`, `FIXED_SOURCES`, the three language
      tables, `fixed_source_jobs`, `tatoeba_jobs` and `discover_tatoeba` to
      `corpus/sources.rs`.
   3. Move `flores_alias` and `fetch_flores` to `corpus/flores.rs`.
      `write_lines` stays in `main.rs`.
   4. Cut `main`.

   _Proof:_ old/new line comparison for the moves; the pieces put back for the
   cut; `--help` and an unknown `--source` behave as before. _Keep:_ the binary
   name, `required-features`, the summary text and the early exit of a
   `flores`-only run.

3. **Training** (`train.rs`), two commits: move `LangCounts`, `count_corpus` and
   `count_lang_dir` to `src/train/count.rs`, then cut `token_entry`. It takes
   `tok`, `langs`, `denom`, `h_max` and `top_k`; the early filter stays in the
   closure. _Proof:_ line comparison and pieces put back; `langr-train` on
   `sample-corpus` writes a byte-identical model before and after (fetch
   `tokenizer.json` first); a new test of `token_entry`, seen to fail with the
   renormalizing removed. _Keep:_ the `langr::train` paths.
4. **Renames,** one commit each: `--train`, `--min`, `--langs`, then whichever
   taste renames the owner takes. Update README, `MODEL_CARD.md` and the
   binary's docs for the corpus flags. The `langr-train` flags need no README
   change. The sample-corpus rename also updates the README output that shows
   `fr` and `en`, and the `en/ fr/ ja/` layout in the `src/train.rs` module doc.
   The commits that rename `--langs` and `--retries` also update the backlog
   entry on failed `langr-corpus` runs. _Proof:_ `--help`, and the old spelling
   is refused; for the codes, detection on the sample corpus prints them.
   _Keep:_ defaults.
5. **Edition 2024, then lints,** two commits. The pattern fix, the edition and
   `cargo fmt --all` go together, since CI checks formatting; update the
   minimum-Rust backlog entry (the resolver half is done, the CI job is not).
   Then add `[lints.clippy]` and fix what it finds. _Proof:_ clippy passes with
   `--all-features`. _Keep:_ `rust-version`.
6. **Typed error,** as above, with `# Errors` docs, `Debug`, a `ReadCorpus` path
   on every corpus I/O error, and the lib.rs and README examples naming
   `langr::Error`. If `thiserror` is chosen, add it with `cargo add`. _Proof:_ a
   test for each variant; assert `source()` on those with a `source` field, and
   the fields of `ModelVersion` and `LanguageCount`, which have none. The
   tokenize and training tests need a tiny tokenizer built in the test. _Keep:_
   `MODEL_VERSION` and the serialized layout.
7. **Idiom in the binaries and examples.** `Status::Errored` holds an
   `anyhow::Error`, printed with `{e:#}`. Do not add the URL where ureq's
   message has it: `.call()?` takes no context, and `discover_tatoeba` drops the
   URL from its own. Body reads do not name it, so they take `.with_context`. A
   ureq transport error then shows its cause twice, which is accepted.
   `--source` becomes a `ValueEnum` that keeps today's spellings (name
   `opensubtitles` and `cc100` explicitly), so a typo fails before any download.
   Also `let … else`, the dropped `read_dir` error, `NonZeroUsize` and the
   repeated defaults. `write_lines` flushes, with context; delete its backlog
   entry. Update the entry on failed `langr-corpus` runs: its zero-attempts part
   is fixed. _Proof:_ an unreachable `--tatoeba-url` shows the cause; a bad
   `--source` after `flores` downloads nothing; zero attempts are refused;
   `--help` shows the same defaults.

## What breaks silently here

- A `.rs` file placed directly in `src/bin/` is picked up as a binary. The
  corpus modules go in `src/bin/corpus/`.
- The `lib.rs` doctest ends in `Ok::<(), anyhow::Error>(())`, which still
  compiles after slice 6. Nothing flags it.
- The Rust block and commands in README and the commands in `MODEL_CARD.md` are
  never compiled or run.
- AGENTS.md's "This project" names the `src/bin` layout and the library's
  modules: slices 2 and 6 update it.
- `train` and the corpus binary have no tests, so a green run says little about
  slices 2, 3 and 4. Use the proofs above.
- No script or CI step lists tracked files or checks citations.

## Checks

Per slice: `cargo fmt --all -- --check`, then clippy, build, nextest and
doctests with the flags in AGENTS.md "This project". Before landing, the whole
list there. Only CI proves macOS, and only a tag proves the `LANGR_TAG` rename.
Nothing runs on Windows.

## Order against other plans and branches

- Slices 0 and 1, then the 0.1.1 bump and tag if decision 2 goes that way, then
  slices 2 to 7.
- [01](01-ci-and-release.md) is in progress and closes on the next tag.
- Open dependency pull requests, all touching `Cargo.toml` or `Cargo.lock`:
  - `ureq` 3 (CI red) changes the code slices 2 and 7 touch. Whichever lands
    second follows the code to its new file.
  - `bincode` 3 cannot pass: the release is only a `compile_error!`. It should
    be closed; the migration is in [the backlog](../backlog.md).
  - `tokenizers` and `sha2` are green and need only a rebase.
  - The `tar` patch needs a rerun: its macOS clippy job was cancelled.
- There are no other branches.

## Left alone

- `detect.rs`, `model.rs`, `schema.rs`, `tokenizer.rs`, `pack.rs`: one
  responsibility each. The language tables are lookup tables.
- The `main` functions of the examples: linear report scripts.
- `bench --max-bytes` and `Encoder::from_file`: clear as they are, and
  `from_file` matches `tokenizers`.
- `LangScore::lang` beside `Detection::language`: `lang` is the usual short form
  here, and renaming it changes the JSON output.
- `"und"` in `Detection::language`: a standard ISO 639 code, not a made-up
  sentinel.
- Public modules plus root re-exports give two paths to each item. No rule
  breaks.
- `LangModel::top_k` is unused by detection, but removing it changes the format.

## Decisions for the owner

1. **Error derive.** The project has none. (a) `thiserror` 2: a new direct
   dependency, but every build already compiles it through `tokenizers`. (b)
   Hand-written `Display` and `Error`. _Recommended: (a)._
2. **Release order.** (a) Tag 0.1.1 after slices 0 and 1, then ship the rest as
   0.2.0. (b) Ship everything in 0.2.0. _Recommended: (a)_, which gets the panic
   fix out and proves plan 01 on a small change.
   - Today's `main` differs from `v0.1.0` for users only in `rust-version` (1.84
     to 1.91), `authors`, the lockfile and the changelog: no library change.
     0.1.1 would add slices 0 and 1.
   - It needs a version bump and its changelog section first: `preflight` checks
     the tag against `Cargo.toml`.
   - A crates.io publish cannot be undone, only yanked.
   - Settle the token first. Plan 01 says the `release` environment's
     `CARGO_REGISTRY_TOKEN` is not set; the backlog says an org secret is what
     `publish-crates` reads until it is moved there.
3. **Taste renames.** `--retries` to `--attempts`, the two `langr-train` flags
   to their `TrainConfig` field names, and the sample corpus to ISO 639-3 codes.
   No rule clearly demands them. (a) Take them in slice 4. (b) Leave them.
   _Recommended: (a)_, since breaking renames are cheap before 1.0.
