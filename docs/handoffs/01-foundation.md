# Magnolia handoff 01: Foundation (M1)

Read `CLAUDE.md` and `docs/PLAN.md` first.

## Goal
A new repo that builds, tests itself without a GPU, and runs a floating-window Wayland compositor, with snapping, in a window on an existing desktop.

**Done when:** `just nested` opens the compositor, a terminal and Firefox run, move, resize and snap inside it, and `just check` passes on a machine with no GPU.

## Out of scope
DRM/KMS, XWayland, layer-shell, blur and other effects, panels, greeter, portals, kernel, images. Do not create empty crates for them.

## Environment
- A Linux machine or VM with a Wayland or X11 desktop for `nested`. A VM is fine. The headless tests need no display.
- Tools: `just`, `cargo-deny`, `cargo-nextest`, `shellcheck`.
- System packages (Arch names): `base-devel wayland wayland-protocols libxkbcommon pixman mesa libinput systemd-libs seatd foot`
- Record the Debian equivalents in the README once CI installs them successfully.

## Pinned dependencies
Checked on 2026-12-27.

| Crate | Version | Notes |
|---|---|---|
| smithay | git rev `907cdaa774f9d7d62a2767a4de98bd4c6780df12` | 2026-12-22, MSRV 1.88. Type-checked with the features below |
| calloop | same version Smithay uses | Import through `smithay::reexports` |
| toml | 0.9 | Config |
| clap | 4.6 | `ctl`, compositor |
| proptest | 1.12 | Layout tests |
| insta | 1.49 | Config error snapshots |
| serde, serde_json, tracing, thiserror, anyhow | current | |

Smithay: `default-features = false`, features `desktop`, `wayland_frontend`, `renderer_pixman`, `renderer_gl`, `backend_winit`.

Use Smithay's `anvil` **at the same rev** as the reference. Tutorials and older compositors target different APIs.

### UI crates: known conflict, matters in M2
Do not add iced to this workspace. At the pinned rev Smithay requires `winit` `=0.31.0-beta.5`, while `iced_layershell` / `iced_sessionlock` 0.19.1 fail to compile with beta 3, 4 or 5 (non-exhaustive match on `NativeKeyCode`). Turning off Smithay's winit feature does not help, because Cargo still resolves optional dependencies.

Tested and compiles: a **separate workspace** for the UI crates with every `winit*` 0.31 crate pinned to `=0.31.0-beta.2`, alongside iced 0.14, zbus 6, ashpd 0.14, greetd_ipc 0.10 and oo7 0.7. M2 creates it, or stays in one workspace if upstream has fixed this by then. It lives at `src/desktop`, which the root workspace must `exclude`. Keep `src/core/*` free of Smithay and iced so both sides can use it by path.

## Layout for this milestone
```
VERSION  LICENSE  README.md  CLAUDE.md  identity.toml
Cargo.toml  rust-toolchain.toml  rustfmt.toml  deny.toml  justfile
.gitattributes  .gitignore  .github/workflows/ci.yml
ci/headers.sh  ci/version.sh  ci/hooks/commit-msg
src/core/{release,identity,config,ipc,layout}/
src/system/ctl/
src/compositor/compositor/
  src/
    main.rs
    backend/    mod.rs headless.rs winit.rs
    state/      mod.rs clients.rs outputs.rs
    handlers/   compositor.rs shm.rs dmabuf.rs xdg_shell.rs decoration.rs seat.rs selection.rs output.rs
    input/      keyboard.rs pointer.rs bindings.rs grabs/
    shell/      window.rs workspace.rs focus.rs snap.rs
    render/     pipeline.rs elements.rs titlebar.rs borders.rs cursor.rs screenshot.rs
    ipc/        server.rs
  tests/
```

---

## CP1: Workspace
Reuse Papyrus (`github.com/quartzsystems/papyrus`, MIT, ours) instead of inventing new tooling:

| From Papyrus | Change |
|---|---|
| `src/core/release` | Rename the `PAPYRUS_*` variables |
| `ci/headers.sh` | Add `.glsl`/`.frag`/`.vert`; drop the SQL case |
| `ci/version.sh` | As is, if the `CHANGELOG.md` flow is kept |
| `deny.toml` | Allow the Smithay git source. Add licenses only after checking each one is MIT-compatible |
| `rust-toolchain.toml`, `.gitattributes` | Drop the musl target |

- Workspace: `resolver = "3"`, `members = ["src/core/*", "src/compositor/*", "src/system/*"]`, `exclude = ["src/desktop"]`, edition 2024, shared lints. Every crate sets `[lints] workspace = true`, `license = "MIT"`, `publish = false`, `version = "0.1.0"`.
- `VERSION` contains `0.1.0` and is the only version that counts.
- `identity`: reads `identity.toml` at build time and exposes `NAME` and `ID`. Values: `name = "Magnolia"`, `id = "magnolia"`. Config paths, socket names and `XDG_CURRENT_DESKTOP` derive from it.
- Binaries: `magnolia-compositor` (crate `compositor`) and `magnoliactl` (crate `ctl`).
- `ci/hooks/commit-msg` and `.claude/settings.json` are already in the repo. Keep them, and cover the hook in `shellcheck` and `check-headers`.
- `justfile`: `check`, `fmt`, `test`, `headless`, `nested`, `check-headers`, `check-version`. `check` runs fmt, clippy with `-D warnings`, deny, tests, headers, version and shellcheck. GitHub Actions runs `just check`.

**Accept:**
- `just check` passes.
- Editing `VERSION` changes the output of every binary's `--version` with no other edits.
- Removing one license header makes `just check-headers` fail.
- Changing `id` changes every derived path, proven by a test.

## CP2: Config
- `$XDG_CONFIG_HOME/<id>/config.toml`. Missing file means defaults.
- Sections: `input` (keyboard layout, repeat, pointer acceleration), `windows` (snap gap, border width, title bar height, accent color, `effects`), `bindings`, `startup`.
- Unknown keys are errors that show the line and the closest valid key.
- Invalid config never stops the compositor. At startup use defaults; on reload keep the running config. Report the error through the log and IPC.

**Accept:** round-trip test, snapshot tests for at least five bad configs.

## CP3: Headless compositor
- Calloop event loop, one virtual output (default 1920x1080 at 60 Hz), pixman renderer.
- Globals: `wl_compositor`, `wl_subcompositor`, `wl_shm`, `wl_seat`, `wl_output`, `xdg_wm_base`, `wl_data_device_manager`, `xdg-output`, `xdg-decoration` (prefer server side), `viewporter`.
- Bind the first free `wayland-N` socket.
- Render through one `pipeline` that can draw the scene below any given window into an offscreen texture. M2 needs exactly this for blur, so do not draw straight to the output with no way to split the scene. Prove it with a test-only pass that captures the scene below a window.
- IPC: Unix socket in `$XDG_RUNTIME_DIR`, mode 0600, one JSON object per line. Requests: `version`, `outputs`, `windows`, `workspaces`, `action`, `screenshot`, `config-errors`, `quit`. Types live in `core/ipc` and are shared with `ctl`.
- `ctl` exposes each request, with `--json`.
- Test client under `tests/`: maps a toplevel filled with a solid color.

**Accept:** a test starts the compositor, maps a red client, takes a screenshot over IPC, and finds red pixels inside the reported window rectangle. Killing the client with SIGKILL removes the window and the compositor keeps running.

## CP4: Nested mode and input
- `winit` backend with the GLES renderer and dmabuf support, sharing state and handlers with headless.
- Keyboard through xkbcommon, pointer motion, buttons, scroll, client cursors.
- Click to focus, activation state, popups with grabs and correct dismissal.
- Resizing the host window resizes the output.

**Accept:** in `nested`, `foot` takes typing, text selection and scrolling. Firefox renders, and its menus open and close correctly.

## CP5: Windows, snapping and workspaces
Floating windows with snap layouts, the model both macOS and Windows 11 use.

**`layout` crate** (pure geometry, no Smithay):
- Snap zones: halves, quarters, thirds, two-thirds plus one-third, maximize.
- Given a work area, gap and zone, return a rectangle. Given a pointer position near an edge or corner, return the zone it would snap to.
- Snap groups: windows snapped side by side share an edge, and dragging it resizes both.
- Placement for new windows: centered, then offset so they do not stack exactly.
- Property tests: zones of one layout never overlap and, with gaps, exactly fill the work area; every size is positive; a tiny work area shrinks the gaps instead of producing invalid sizes; unsnapping restores the previous rectangle.

**Compositor:**
- Raise on click, z-order, minimize, maximize, fullscreen, restore. Dialogs stay above their parent.
- Move by title bar or `Mod`+drag. Resize from edges and corners.
- Dragging to an edge shows a preview, and releasing snaps. Dragging a snapped window away restores its old size.
- Windows always keep part of the title bar reachable, including after the output shrinks.
- Plain server-side title bar with close, maximize and minimize. Keep button side, order and size in one struct, because the final look may put them on the left or the right.
- Four workspaces by default.
- Minimized windows must be reachable: Mod+Tab cycles all windows and restores them, since there is no panel yet.
- Resizes wait for the client to acknowledge the new size, with a timeout, so a hung client cannot stall others.

Default bindings (`Mod` is Super; **Alt in nested mode**, because the host desktop usually grabs Super):

| Keys | Action |
|---|---|
| Mod+Enter | Terminal |
| Mod+Q | Close window |
| Mod+Tab | Next window |
| Mod+Left/Right | Snap to half; repeat to cycle half, third, two-thirds |
| Mod+Up/Down | Maximize / restore, then minimize |
| Mod+Shift+arrows | Snap to quarter |
| Mod+F | Fullscreen |
| Mod+1..4 | Workspace |
| Mod+Shift+1..4 | Move window to workspace |
| Mod+Shift+R | Reload config |
| Mod+Shift+E | Exit |

Every binding is also an IPC `action`, so tests use the same code path.

**Accept:** property tests pass. A headless test opens four clients, snaps them to quarters, checks rectangles over IPC, resizes one shared edge, restores one window, moves one to workspace 2, closes one, and checks again.

## CP6: Robustness and docs
- Headless tests: client that never acknowledges a configure, client destroyed mid-resize or mid-drag, zero-size buffer, 200 windows opened and closed, malformed and oversized IPC input.
- After the 200-window test, window and surface counts return to zero.
- README, titled `# Magnolia`: what it is, packages, how to run nested, default bindings, how to take a screenshot.
- `docs/handoffs/01-notes.md`: deviations from this handoff, known bugs, and anything M2 needs to know.

**Accept:** `just check` passes from a clean clone.

---

## Working notes
- Work through the CPs in order. Commit and push as you go, following the Git rules in `CLAUDE.md`. Do not start a CP until the previous one meets its acceptance checks.
- If the pinned Smithay rev cannot do something listed here, stop and say so instead of switching revs.
- If a requirement here is wrong or much harder than it looks, stop and explain the options.
- Nested mode needs a human to look at it. State clearly which CP4 checks Cody still has to do by hand.
