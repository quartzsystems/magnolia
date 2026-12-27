# Magnolia

A desktop Linux OS by Quartz Systems, written in Rust. Early development: see
[docs/PLAN.md](docs/PLAN.md) for the architecture and milestones.

## Packages

- Arch: `base-devel wayland wayland-protocols libxkbcommon pixman mesa
  libinput systemd-libs seatd foot`
- Debian and Ubuntu, to build and run the tests: `build-essential pkg-config
  libwayland-dev libxkbcommon-dev libpixman-1-dev libegl-dev libgles-dev
  xkb-data`. Add `foot` for a terminal.
- If the desktop you run it on uses X11: `libxkbcommon-x11` (Debian:
  `libxkbcommon-x11-0`).
- Tools: Rust through `rustup`, `just`, `cargo-deny`, `cargo-nextest`,
  `shellcheck`.

## Try it

`just nested` opens the compositor in a window on your desktop. `Mod` is Alt
there, and Super everywhere else.

| Keys | Action |
|---|---|
| Mod+Enter | Terminal (`foot`) |
| Mod+Q | Close window |
| Mod+Tab | Next window |
| Mod+Shift+R | Reload config |
| Mod+Shift+E | Exit |

On WSL, start it through X11, which gives the window a normal title bar:

```
env -u WAYLAND_DISPLAY just nested
```

If windows stop appearing at all, run `wsl --shutdown` in Windows and open the
terminal again.

`magnoliactl` controls the compositor from a terminal inside it, for example
`cargo run -p ctl -- screenshot picture.png`. See `--help` for the rest.

`just headless` runs it without a display.

## Development

```
git config core.hooksPath ci/hooks
just check
```
