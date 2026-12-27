# Magnolia

Desktop Linux OS by Quartz Systems. Mainline Linux kernel, reused C system libraries, and everything we write in Rust.
Read `docs/PLAN.md` for architecture and `docs/handoffs/` for the active work order.
Repo conventions follow `github.com/quartzsystems/papyrus`. When unsure, do what Papyrus does.

## Git
- Commit and push to `origin` whenever it makes sense, without asking. Commit at least once per checkpoint (CP), and only when `just check` passes.
- Commit only as Cody, using the git identity already configured on the machine. Never commit as Claude. Never pass `--author`, set `GIT_AUTHOR_*` or `GIT_COMMITTER_*`, or change `git config user.*`. If no identity is configured, stop and ask.
- Commit messages are one short line. No body, no description, no trailers, no `Co-Authored-By`, no "Generated with", no emoji.
- `ci/hooks/commit-msg` enforces this. Enable it with `git config core.hooksPath ci/hooks` if it is not set. Never bypass it with `--no-verify`.
- Never force-push or rewrite pushed history. Do not create tags or releases unless asked.

## Layout
- Source lives in `src/<category>/<crate>/`. The repo root holds only workspace files, `VERSION`, `LICENSE`, `README.md`, `justfile`, `ci/` and `docs/`.
- Inside a crate, group files into category folders too. No flat `src/` with a dozen files.
- `src/core/*` never depends on Smithay or iced.

## Version
- The version is written only in the root `VERSION` file (MAJOR.MINOR.PATCH).
- `src/core/release` reads it at build time. Everything else, including `--version`, `/etc/os-release` and image file names, gets it from there.
- `Cargo.toml` versions stay at `0.1.0` and mean nothing. Never bump them. Never use `CARGO_PKG_VERSION`.

## License header
MIT, Quartz Systems. Every source file starts with this, after any shebang, followed by a blank line:

```rust
// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.
```

Use `#` for TOML, YAML, shell, justfile, systemd units and mkosi config. Exempt: Markdown, JSON, lockfiles, `LICENSE`, `VERSION`. `just check-headers` enforces it.

GLSL shaders use the `//` form, placed after `#version` if there is one.

## Third-party code
- This project is MIT, so GPL code cannot be copied into it. niri and cosmic-comp are GPL-3.0: do not copy or closely port from them.
- Smithay and its `anvil` sample are MIT. Adapted code needs a comment naming the source file, and Smithay's license text goes in `THIRD_PARTY_LICENSES`.
- Never use Apple or Microsoft names, logos, icons, fonts, wallpapers or sounds.

## Code
- Rust 2024 edition, toolchain pinned in `rust-toolchain.toml`.
- `unsafe` is denied workspace-wide. An exception is a small module with a `// SAFETY:` comment.
- No `unwrap`, `expect` or panicking index on anything that comes from a client, config, IPC or hardware. If the compositor crashes, the whole session dies.
- Libraries return `thiserror` types; binaries may use `anyhow`. Log with `tracing`.
- The product is "Magnolia", never "Magnolia OS". The id is `magnolia`.
- Never hardcode the name in source. Use `src/core/identity`. The only exception is binary names in `Cargo.toml`.
- Crates have plain names (`compositor`, `panel`). Installed binaries are prefixed (`magnolia-compositor`, `magnolia-panel`), and the control tool is `magnoliactl`.
- Git dependencies use a full `rev`, never a branch.

## Before every commit
`just check` must pass. Report what you ran and what you did not. Never call something working if you only compiled it.
