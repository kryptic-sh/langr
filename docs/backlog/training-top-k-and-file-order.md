# Training accepts `--top-k 0` and depends on file order

2026-12-23

Both in `src/train.rs`, found by reading the code, not reproduced.

- **`--top-k 0` trains a useless model.** `train` does not validate `top_k`: at
  zero it empties every posterior and reports success, and the model only
  answers `und`.
- **Training can depend on directory order.** `count_lang_dir` reads files in
  `read_dir` order and stops at `max_tokens_per_lang`, so a capped language
  counts different files on different filesystems, against the exact rebuild
  `MODEL_CARD.md` describes.
