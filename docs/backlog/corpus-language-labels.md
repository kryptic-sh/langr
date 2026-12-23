# `langr-corpus` gets some language labels wrong

2026-12-23

Found by reading `src/bin/corpus.rs`, not reproduced.

- **Swahili gets two labels.** `flores_alias` maps `swh` to `swc`, and the
  released model has `swc` (`models/manifest.json`), while `CC100_LANGS` and
  `WIKIPEDIA_LANGS` map `sw` to `swh`. A mixed corpus trains two Swahili
  classes.
- **The FLORES script depends on archive order.** `fetch_flores` drops the
  script suffix and keeps the first file per language code, so a language
  shipped in two scripts (such as `zho_Hans` and `zho_Hant`) gets either one.
  Not checked against the tarball.
