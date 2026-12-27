# Magnolia

A desktop Linux OS by Quartz Systems, written in Rust. Early development: see
[docs/PLAN.md](docs/PLAN.md) for the architecture and milestones.

## Development

Needs a Linux machine, `just`, `cargo-deny`, `cargo-nextest` and `shellcheck`.

```
git config core.hooksPath ci/hooks
just check
```
