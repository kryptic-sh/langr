# Scope PR CI runs to the jobs a change needs

2026-11-28, asked by the owner.

A pull request runs every check job in `ci.yml`, whatever files it touches; no
workflow filters by path. Run only the jobs whose inputs changed, judged from
the PR's changed files. Not started.

- **How, without a new dependency:** a first job lists the PR's changed files
  against its base (`git diff --name-only`) and maps them to the jobs that need
  them, and the other jobs read its outputs in their `if:`. Changes to
  `.github/`, the lockfile or a toolchain pin select everything. A path-filter
  action such as `dorny/paths-filter` would be a new dependency, which is the
  owner's call.
- **Keep:** pushes to the default branch, tags and scheduled runs still run
  everything. A skipped job says why in the run summary rather than passing
  silently. A job skipped by `if:` reports as skipped, so required checks and
  any release job's `needs` must tolerate it; the `ci-result` job is the one
  summary to require, and its `allow-skipped` must then name the scoped jobs.
