# Magnolia UI

Design reference: the "Magnolia desktop UI" canvas (Desktop, Light theme, Login, Parts and sizes).
Where this file and the canvas disagree, this file wins.

## 1. Direction

- Menu bar across the top, dock at the bottom, floating windows with snap layouts.
- Everything floating above the wallpaper is Magnolia Glass.
- Pink (`#F27EA9`) means "selected, on, or focused". It is never decoration.
- Our own shapes: circular app icons in a softly rounded dock, and window controls that are separate circles of clear glass on the right.
- Our own assets only. No Apple or Microsoft names, icons, fonts, wallpapers, sounds or measurements traced from their UI. Magnolia is a public MIT product.

## 2. Sizes (logical px)

| Part | Value |
|---|---|
| Menu bar height | 28, flush to the top and sides |
| Dock icon / gap / padding | 58 / 10 / 11 top, 14 sides, 13 bottom |
| Dock corner / distance to edge | 22 / 12 |
| Running mark | 16 x 3 |
| Dock hover | up 8, scale 1.12 |
| Launcher icon | 60 |
| Title bar | 48 |
| Window corner / menu corner / panel corner | 16 / 14 / 18 |
| Menu row / list row | 32 / 30 |
| Window control | 24 circle, 9 gap, 16 from the right edge. Clickable area 30 |
| Snap gap | 8 |

If the dock does not fit the screen, shrink icons and gaps together down to 36, then scroll.

Change `title_bar_height` in `src/core/config` from 32 to 48.

### Wallpapers
- **Cascade** is the default: broad diagonal waves with a dark and a light version that switches with the theme. **Silk** and **Flowers** are alternatives.
- **Neighboring waves are always neighboring colors.** Colors move in one direction across the screen (dark: navy, violet, magenta, deep rose; light: periwinkle, lilac, orchid, coral pink). Never alternate dark and light bands.
- Matte only: large shapes, long gradients, no outlines, no shadows. Blend in OKLab.
- Ship the SVGs and render once per monitor at its real resolution, then keep that image. Dither when converting to 8 bits, or the long gradients show bands.
- The glass framework blurs this same image once for its cheap wallpaper backdrop.
- Steps between waves are equal in OKLab. The dark version has no pale colors and the light version has no near-white ones.
- The login screen uses the same wallpaper as the desktop.

### Menu bar alignment
Center what the eye sees, not the boxes. Line up the middle of the capital letters, each icon's visible shape and the Magnolia mark on the bar's center line, within half a pixel. Font line boxes and icon canvases are not symmetrical, so centering those leaves text high and icons low. Test it by measuring rendered pixels at 1x, 1.5x and 2x.

### Magnolia mark
`magnolia-mark.svg`, saved as `src/desktop/ui/icons/magnolia.svg`. An open magnolia from the side in three tones. Dark theme: `#C9487D`, `#F27EA9`, `#FFD6E4`. Light theme: `#8E1F50`, `#C73D76`, `#E9749F`. Shown at 20 px in the menu bar.

### Window controls
Right side of the title bar, in this order: maximize, minimize, close. Clear glass with a line glyph, no color. Hover brightens the glass; close turns pink. Hold maximize to pick a snap layout. When a window is not focused, the glyphs hide and the glass dims.

Apps that draw their own title bar may ignore this. Send the button order through the portal settings, so apps that follow the system put them on the right too.

## 3. Color and type

| Token | Dark | Light |
|---|---|---|
| accent | `#F27EA9` | `#F27EA9` |
| on-accent | `#2A1020` | `#2A1020` |
| text | `#FBF3F7` | `#2A1626` |
| text-quiet | `#D6C5CF` | `#442C3F` |
| card (inside glass) | white 5% | `#FFFCFE` 86% |
| glass tint, top | `#181016` 58% | `#FCF3F8` 76% |
| glass tint, bottom | `#120B10` 66% | `#F6E4EE` 80% |
| saturation behind glass | 1.55 | 1.35 |
| toggle that is on | accent 34% | accent 55% |
| rim, top to bottom | white 17% to 5% | white 80% to 24% |

- UI font: Manrope. Monospace: JetBrains Mono. Both are under the SIL Open Font License, so they can ship in the image with their license files.
- Menus and lists 13/600, window titles 15/800, search 17/600, small text 12/600.
- Text on glass must reach 4.5:1 against the lightest and darkest wallpapers in the test set, not just the default one.

## 4. Magnolia Glass

Our own framework, written from scratch in this repo. Smithay supplies the GL context, offscreen targets and shader compilation. The material, shaders, caching, protocol and widgets are ours.

### What we learned from Smooth
Studied at commit f8599a8 (github.com/fursonek/smooth). Its drawing code targets the Windows compositor, so none of it is used here. The ideas are:

- **Dark glass is nearly black, not colored.** Its tint keeps only a hint of the accent hue. Color comes from what is behind the glass.
- **Saturate after blurring** (about 1.55 dark, 1.35 light), because blur washes color out.
- **Light glass needs a stronger tint than dark**, or a dark wallpaper makes it look dirty.
- **The rim fades** from top to bottom instead of being an even outline.
- **Two shadows**, a soft one and a tight one, make panels sit on the desktop.
- **Panels are layered with faint white cards**, not with more blur.
- **One shape drives everything.** Backdrop, tint, rim and shadow all read the same position, size and radius, so nothing lags while a panel animates.
- **Three backdrops:** live blur, a pre-blurred wallpaper (much cheaper), and solid. We use the wallpaper one for glass with no windows behind it.

If any Smooth code is ever ported, take it only from its `motion`, `shapes` and `compose` crates, which are MIT or Apache-2.0, and add the notice. The rest is GPL-3.0 and cannot go in this repo.

### Pieces

| Where | Crate | Job |
|---|---|---|
| `src/core/material` | `material` | Tokens and the `Material` type. No GPU code, shared by both sides |
| `src/compositor/glass` | `glass` | Shaders, blur, caching. Draws the material |
| `src/desktop/ui/widgets` | `widgets` | `GlassPanel`, menu, button, toggle, slider for our apps |
| `src/core/protocols` | `protocols` | `magnolia-glass-v1` |

```rust
pub struct Material {
    pub blur: Blur,          // Thin 30, Regular 40, Thick 48
    pub saturation: f32,     // 1.55 dark, 1.35 light
    pub tint: [Rgba; 2],     // top, bottom
    pub rim: [Rgba; 2],      // top, bottom
    pub noise: f32,          // about 1%, hides banding
    pub shadow: Shadow,
}
```
Presets: `Bar`, `Dock`, `Menu`, `Panel`, `Window`. Apps pick a preset, never raw numbers, so the theme stays consistent.

### How one piece is drawn

1. Take the scene below the surface (the offscreen pass from handoff 01, CP3).
2. Blur it with a dual Kawase chain: halve the size a few times, then scale back up.
3. In one shader: saturation, tint gradient, noise.
4. In the same shader: a rounded-rectangle distance field gives the corner mask and a 1 px rim that fades downward, all antialiased.
5. Draw two shadows, a wide soft one and a tight contact one, outside the shape only, so it never darkens the glass.
6. Draw the app's own content on top.

### Rules that keep it correct

- **Damage grows by the blur reach.** If something moves near glass, repaint the glass as well as the thing. Missing this leaves trails.
- **Cache the finished backdrop** per surface and output. Reuse it until something below changes.
- **Stacked glass** blurs what is really under it, including other glass. Sample in z-order.
- **Sample past the edge.** Capture extra margin around the shape, or the blur darkens at its border.
- **Per output.** Radius and corners scale with each monitor.

### Protocol

- Any app can use the standard `ext-background-effect-v1`: it gets the `Regular` blur in the region it asks for.
- Our apps use `magnolia-glass-v1`, which adds a preset name and corner radius. The compositor resolves the preset, so a theme change needs no app updates.
- Apps that ask for nothing are never made translucent.

### Fallback

`effects = "auto" | "on" | "off"`. Off, software rendering and the "reduce transparency" setting all use a solid tint (`#1A1318` dark, `#F6EFF3` light) with the same rim, corners and shadow. Layout never changes.

### Speed targets

Measured on the Intel machine at its native resolution, at 60 Hz:
- Idle desktop: no frames drawn at all.
- Dragging a window under the dock: no missed frames.
- All glass on screen: under 4 ms of GPU time per frame.

These are targets, not measurements. If missed, use a smaller blur chain first, then fewer live backdrops, then solid.

## 5. Motion

- Springs, not fixed curves, so an animation can be interrupted and reversed without a jump.
- Dock hover 180 ms feel, menus 120 ms, windows opening 200 ms.
- "Reduce motion" replaces movement with a short fade.

## 6. Icons

- A 24 px grid, 1.9 px strokes, round caps, light 26% fill inside closed shapes.
- Tile: circle, two-stop vertical color, bright top edge, soft inner shade at the bottom.
- The toolkit draws the tile; only the glyph is a file. Sources go in `src/desktop/ui/icons/`.
- Third-party apps keep their own icon, scaled to fit inside a neutral glass circle, never recolored.

## 7. Build order (milestone 2)

| Step | Delivers | Exit test |
|---|---|---|
| G1 Material | `material` crate, both themes, token tests | Contrast checks pass in tests |
| G2 Glass | Blur and material shaders in the compositor, on a built-in demo surface | Matches the Dock and Panel presets on the canvas by eye |
| G3 Correctness | Damage, caching, stacking, fallback | Image tests: a window dragged behind glass leaves no trails |
| G4 Protocols | layer-shell, `ext-background-effect-v1`, `magnolia-glass-v1` | A test client gets glass; a normal app is unchanged |
| G5 Widgets | `src/desktop` workspace, glass panel, menu, toggle, slider | Widget gallery app in both themes |
| G6 Wallpaper and menu bar | Clock, app name, Magnolia menu, status items | Killing the bar loses no windows |
| G7 Dock | Pinned and running apps, click to focus, hover, trash | Launch and switch apps with no terminal |
| G8 Launcher, quick settings, notifications | The remaining panels | All work from keyboard alone |

The blur shader needs OpenGL, so G2 and G3 image tests run on Mesa's software driver in CI. They check that output is correct, not that it is fast.

### Menus for the front app
The menu bar can only show an app's menus if the app shares them. Our own apps will. Many Linux apps do not, so for those show the app name plus the basics the compositor can do: Close, Minimize, Window layout. Do not show empty File or Edit menus.
