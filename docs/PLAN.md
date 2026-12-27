# Magnolia: implementation plan

Goal: a Linux desktop OS good enough to be Cody's daily driver, with our own compositor, shell, login and system tools, all in Rust.

Rule: every line *we* write is Rust. C is allowed only in things we reuse (kernel, glibc, systemd, Mesa, libinput, PipeWire, firmware). Build glue such as mkosi config and kernel config fragments is exempt.

## 1. Decisions

| # | Topic | Decision | Status |
|---|---|---|---|
| D1 | Kernel | 7.3 LTS | Settled |
| D2 | Base distro | Arch, pinned to a dated Arch Linux Archive snapshot | Default, confirm before M6 |
| D3 | Init | systemd, permanently | Settled |
| D4 | Name | Magnolia (id `magnolia`), set in `identity.toml` | Settled |
| D5 | Window model | Floating with snap layouts | Default, confirm before M1 CP5 |
| D6 | License | MIT, Quartz Systems | Settled |
| D7 | XWayland | `xwayland-satellite` as a separate process | Default |
| D8 | UI toolkit | iced 0.14 with `iced_layershell` / `iced_sessionlock` | Default |
| D9 | Apps | Flatpak first; Distrobox for dev tools; awkward apps baked into the image | Settled |
| D10 | GPU | VM first, then an Intel integrated GPU. NVIDIA is out of scope for now | Settled |
| D11 | Look | Frosted glass. macOS-like or Windows 11-like arrangement | Glass settled, arrangement open (needed before the M2 panel work) |
| D12 | Accent | One theme token, pink by default | Exact color open |
| D13 | Version | Root `VERSION` file only | Settled |

**D1.** 7.3 is a longterm branch, listed as supported to October 2028. The version is set only in `src/image/kernel/kernel.toml`; track the newest 7.3.y. Build from the signed kernel.org tarball with Arch's config plus small fragments, and verify the signature. The image keeps the previous known-good kernel as a second boot entry.

**D5.** macOS and Windows 11 are both floating-window desktops with snapping on top, so this choice is right for either look. Automatic tiling can be added later as a per-workspace mode.

## 2. Architecture

```
 firmware -> systemd-boot -> signed UKI (kernel 7.3 + initrd + cmdline)
                                |
                             systemd (PID 1, logind, udev)
                                |
             +------------------+-------------------+
             |                                      |
      greetd -> greeter                    system services
             |                     NetworkManager, BlueZ, UPower,
        user session               polkitd, PipeWire, Flatpak
             |
        compositor  <-- IPC socket --> ctl, panel, settings
             |
   Wayland   +-- shell: panel, launcher, notifications, OSD, wallpaper
             +-- session: lock, idle, polkit agent, portal backend
             +-- xwayland-satellite -> X11 apps
             +-- apps: ours, Flatpak
```

Design rules:
- **The compositor does as little as possible.** Panel, launcher, notifications, lock UI and wallpaper are ordinary clients. If the panel crashes, systemd restarts it and no windows are lost.
- **Layout is a pure library.** Rectangles in, rectangles out, no Wayland types. That makes snapping testable.
- **Three backends, one compositor:** `headless` (software rendering, for tests), `winit` (window on an existing desktop, for development), `tty` (DRM/KMS, real use).
- **Privileged protocols are gated.** Screen capture, layer-shell, session-lock, clipboard managers and virtual input are refused to sandboxed clients through `security-context-v1`.
- **Standard protocols first.** Our IPC only covers what Wayland protocols do not.

## 3. Repo layout

Same conventions as Papyrus: `src/<category>/<crate>/`.

```
VERSION  LICENSE  README.md  CLAUDE.md  identity.toml
Cargo.toml  rust-toolchain.toml  deny.toml  justfile
ci/                      headers.sh, version.sh, check scripts
docs/                    PLAN.md, handoffs/
src/
  core/                  release, identity, config, ipc, layout
  compositor/            compositor
  desktop/               second Cargo workspace, from M2
    ui/                  theme, widgets
    shell/               panel, launcher, notifications, osd, wallpaper
    session/             greeter, lock, idle, polkit-agent, portal
    apps/                settings
  system/                ctl, updater, installer
  image/                 kernel, mkosi, systemd, greetd (config, not crates)
```

- Crates are created in the milestone that needs them, not up front.
- `src/desktop` is its own workspace because the compositor and iced currently need incompatible `winit` betas (details in handoff 01). The root workspace excludes it. Both use `src/core` by path. This was test-built, including both sides picking up a change to `VERSION`. If upstream fixes the conflict, merge them; no folders move.

## 4. Reuse or build

| Area | Reuse | Build |
|---|---|---|
| Display | Smithay, Mesa, libinput, libseat | Compositor |
| UI | iced | Theme, widgets, all shell components |
| Login | greetd, PAM, logind | Greeter |
| Lock | PAM, `ext-session-lock-v1` | Lock client |
| Audio / network / Bluetooth | PipeWire + WirePlumber, NetworkManager, BlueZ | Panel applets and settings pages |
| Portals | xdg-desktop-portal, `ashpd` | Our backend; GTK backend as fallback |
| Secrets | `oo7` Secret Service (Rust) | Unlock at login |
| Core tools | uutils, sudo-rs, GNU versions kept as fallback | Nothing |
| Image | mkosi, ukify, systemd-boot, systemd-repart | Config only |
| Updates | systemd-sysupdate | Rust frontend and health check |
| Storage | Btrfs for `/home` and `/var`, LUKS2 | Nothing |

### Frosted glass
Only the compositor can see what is behind a window, so blur belongs there, not in the apps.

- Apps draw translucent surfaces and request blur with the standard `ext-background-effect-v1` protocol. Smithay provides the protocol handling; the blur shaders are ours.
- The compositor owns one material pipeline: backdrop blur (dual Kawase), tint, saturation, light noise, a thin edge highlight, rounded corners and shadow. Values come from theme tokens.
- Blurred backdrops are cached and only recomputed when something behind them changes.
- `effects = "auto" | "on" | "off"`. Auto turns blur off for software rendering, and off means a solid tint with readable contrast. Also needed for battery life and a "reduce transparency" setting.
- Apps that know nothing about blur stay opaque.
- The macOS-like or Windows-like choice changes the panel, dock and title bar arrangement, not this pipeline. That is why it can stay undecided until the panel is built.

### Updates and storage
A/B images: `/usr` is read-only and dm-verity protected, with two slots. An update writes the inactive slot and reboots into it. If the boot is not marked good, systemd-boot's boot counting falls back automatically. Btrfs snapshots protect `/home` and are separate from OS rollback.

Consequence: there is no `pacman -S` on the running system. Missing software comes from Flatpak, Distrobox, or a rebuilt image. `systemd-sysext` covers temporary additions.

## 5. Milestones

Each milestone gets its own handoff in `docs/handoffs/`. Do not start one until the previous exit test passes.

| M | Delivers | Exit test |
|---|---|---|
| **M1 Foundation** | Workspace, CI, config, IPC, compositor in headless and nested modes, floating windows with snapping | Use a terminal and a browser inside the nested window; smoke test passes in CI |
| **M2 Shell and glass** | Glass pipeline first, then layer-shell, popups, clipboard, fractional scaling, theme, panel, launcher, notifications | Launch and switch apps without a terminal; killing the panel loses no windows; blur stays correct while windows move behind it |
| **M3a Direct display, VM** | DRM/KMS, libinput, VT switching, multi-monitor, hotplug | Runs from a TTY in a VM with virtio-gpu, resizes and hotplugs cleanly |
| **M3b Direct display, Intel** | Real hardware: VRR where the panel supports it, hardware cursor, touchpad gestures, suspend, frame timing | Full day on the Intel machine; survives 20 suspend cycles and monitor hotplugs |
| **M4 Session** | Greeter, lock, idle, polkit agent, systemd user session, OSD and media keys | Cold boot to desktop; killing the lock client leaves the screen locked |
| **M5 Compatibility** | XWayland, portal backend, screen sharing, Flatpak, input methods, explicit sync, color temperature | Steam game, screen share in a browser call, and a Flatpak file picker all work |
| **Gate** | Cody runs the desktop full time on an existing distro | Two weeks with no fallback to another desktop |
| **M6 Image** | Kernel package, mkosi image, UKI, QEMU boot test | `just image && just vm` reaches the greeter, and CI checks it |
| **M7 Install and update** | Installer, LUKS2 with TPM unlock, Secure Boot, A/B updates, rollback | A deliberately broken update rolls back without user action |
| **M8 Polish** | Settings app, accessibility pass, wallpapers, docs, release process | Clean install to working desktop with no terminal |

M3a and M4 can finish entirely in a VM. M3b needs the Intel machine and must pass before the gate.

The desktop comes before the image on purpose: M1 to M5 run on any existing distro, so they are usable and debuggable long before we own the boot process.

### VM first, Intel second
- **VM:** virtio-gpu, with 3D acceleration where the host supports it. Without it, rendering falls to the CPU, so test with `effects = "off"` and do not judge performance there.
- **Intel:** uses the in-kernel driver and Mesa. No out-of-tree modules to build or sign, so the kernel and image stay simple.
- **Glass on integrated graphics:** this is the performance target. Blur shares memory bandwidth with everything else, so measure it on the Intel machine at its native resolution. If it misses frames, lower blur quality before dropping the effect.
- **Fallback:** a boot entry that uses basic display output, so a graphics problem never means no way in.

**NVIDIA later.** Not planned until there is a machine to run it on. It would add: open kernel modules built and signed against our exact kernel, NVIDIA userspace in the image, and a test pass on the card. Nothing in M1 to M8 should block it: keep buffer allocation and sync behind the backend, and handle failed allocations without crashing.

## 6. Testing

- **Unit and property tests:** layout, config, IPC encoding.
- **Headless integration:** the real compositor with software rendering, driven by a small test client, checked through IPC and screenshots. No GPU needed, so it runs in CI.
- **QEMU (M6+):** boot the image with virtio-gpu and assert that greetd is active over the serial console.
- **Real hardware (M3b+):** written checklist in `docs/hardware.md`, run by Cody. CI cannot cover GPU, suspend or hotplug.

## 7. Main risks

| Risk | Handling |
|---|---|
| Smithay's API changes often | Pin a full git rev; upgrade as its own task, never mixed with features |
| Upstream patches | Smithay strongly advises against LLM-written contributions and requires disclosure. Write upstream fixes by hand |
| `iced_layershell` is a small project on `winit` betas | Own workspace with exact pins; fall back to libcosmic if it stalls |
| Blur cost | Cache backdrops, limit blurred area, measure frame time on the Intel GPU in M3b |
| Lock screen bypass | Compositor blanks all outputs whenever locked, even if the lock client dies |
| iced accessibility is limited | Check screen reader support in M2, before building more UI on it; revisit D8 if it is unacceptable |
| Arch snapshot goes stale | Scheduled snapshot bump that must pass the QEMU test |
| Scope | The gate after M5. If the desktop is not pleasant to use, do not start the image |
