# Backlog

Open work only, one line per item: its title, linked to its file in this
directory, and its issue number if it has one. The commit that closes an item
deletes its file and its line.

## Waiting on the owner

- [Keep binary-only dependencies out of library builds](binary-only-dependencies.md)
- [Choose what replaces `bincode` 1.3](bincode-migration.md)
- [Answer the refactor plan's questions](refactor-plan-decisions.md)

## CI and packaging

- [Check the minimum Rust in CI](msrv-check.md)
- [Verify the release through the shared actions](release-verification.md)
- [Scope PR CI runs to the jobs a change needs](scope-pr-ci-jobs.md)

## Corpus, training and evaluation

- [`calibrate` can count a sample twice](calibrate-double-count.md)
- [`langr-corpus` does not report every failure](corpus-failures-unreported.md)
- [`langr-corpus` gets some language labels wrong](corpus-language-labels.md)
- [`fetch-tokenizer.sh` accepts any response](fetch-tokenizer-checks.md)
- [Training accepts `--top-k 0` and depends on file order](training-top-k-and-file-order.md)
