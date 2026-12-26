# Check the minimum Rust in CI

2026-12-14

No CI job builds on `rust-version` in `Cargo.toml`, so a change or a dependency
update can silently need a newer Rust. What is open here is an MSRV build job.

The [refactor plan](../plan/refactor.md) takes the resolver half: its move to
edition 2024 selects resolver 3, so dependency updates respect `rust-version`.
