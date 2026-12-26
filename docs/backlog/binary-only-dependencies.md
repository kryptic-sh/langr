# Keep binary-only dependencies out of library builds

2026-12-23

Library users also build `clap` and `serde_json`, which only the binaries and
examples use. `anyhow` joins them once the typed error of the
[refactor plan](../plan/refactor.md) lands; until then the library uses it too.

The options:

- (a) A default-on `cli` feature that the binaries and examples require, so
  users opt out with `default-features = false`.
- (b) Leave it.

Recommended: (a), after the typed error. The owner decides.
