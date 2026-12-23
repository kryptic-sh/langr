# Choose what replaces `bincode` 1.3

2026-12-23

`bincode` 1.3 is unmaintained (`RUSTSEC-2025-0141`, ignored in `deny.toml`).
`bincode` 3.0.0 is only a `compile_error!`, so the open dependency pull request
for it (#4) cannot pass and should be closed.

The options are `bincode` 2 or another serializer, which is a new dependency and
the owner's call. A change to the serialized layout bumps `MODEL_VERSION`;
whether `bincode` 2 can keep the 1.3 layout is not checked.
