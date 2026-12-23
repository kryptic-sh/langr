# Verify the release through the shared actions

2026-12-14

`.github/workflows/ci.yml` publishes through kryptic-sh/actions, and no langr
tag has gone through them yet.

1. Set `CARGO_REGISTRY_TOKEN` in the `release` environment, as the owner decided
   for the publish secrets. The owner holds the value:
   `gh secret set CARGO_REGISTRY_TOKEN --env release -R kryptic-sh/langr`. The
   environment and its `v*` tag policy exist, but it holds no secret (checked
   2026-12-23), so `publish-crates` reads the org secret.
2. On the next tag, check that it releases through the actions and that the
   version is on crates.io.
