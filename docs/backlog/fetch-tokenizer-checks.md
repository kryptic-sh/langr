# `fetch-tokenizer.sh` accepts any response

2026-12-23

Found by reading `scripts/fetch-tokenizer.sh`, not reproduced.

- `curl` runs without `-f`, so an HTTP error page becomes `tokenizer.json` and
  the script prints "done".
- It fetches `main` and does not check the SHA-256 that `models/manifest.json`
  pins.
