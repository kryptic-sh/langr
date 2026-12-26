# `langr-corpus` does not report every failure

2026-12-23

Found by reading `src/bin/corpus.rs`, not reproduced.

- **A truncated file can be reported as `Added`.** `write_lines` never flushes
  its `BufWriter`, so an error on the last write is dropped.
- **A failed run exits 0.** Failed downloads are only printed.
- **An unknown language is ignored without a word:** a `--langs` code that a
  fixed-list source does not have.
- **`--retries 0` reports every job as failed** with an empty message.

The [refactor plan](../plan/refactor.md) fixes the flush and the zero attempts,
not the rest.
