# Captionr brand assets

Captionr's mark is **Vector C**: an open C that frames two caption lines and a
small violet caption node, set in a dark circular badge.

![Vector C preview](vector-c/preview.png)

## Files

- `vector-c/captionr-mark.svg` — master artwork, 1024 × 1024 with transparent
  corners. The app UI imports this file directly.
- `vector-c/captionr-mark-mono.svg` — grayscale badge for one-color contexts.
- `vector-c/exports/` — PNG exports at 16, 24, 32, 48, 64, 128, 256, 512, and
  1024 px, plus grayscale exports at 32, 64, 128, 256, and 512 px.
- `vector-c/preview.png` — brand sheet and size check.

The generated app, tray, and package icons live in `src-tauri/icons/`. Do not
edit those PNGs by hand; regenerate them from the master with
`bash scripts/export_brand_assets.sh`.

## Color

| Role | Color |
| --- | --- |
| Graphite badge | `#1B1D27` midtone, fading to `#03040A` |
| Caption silver | `#C9D4E6` midtone, `#F3F7FF` highlight |
| Caption node | `#7D69F5` to `#C1CBFF` |

The node is the only saturated accent. Keep it violet; the rest of the mark is
graphite and cool silver.

## Usage

- Use the full badge for app icons, tray icons, package artwork, and the app's
  sidebar, onboarding, and loading marks.
- Use the grayscale variant where color is not available or when the mark sits
  beside another accent color.
- Keep clear space around the badge of at least one eighth of its diameter.
- Recommended minimum size is 24 px; the 16 px export is intended for favicon
  and tiny-icon slots.
- Do not stretch, rotate, add text inside the badge, or replace the violet node.

The app imports the master SVG, so the in-app mark and the brand kit cannot drift
apart. The `captionr` desktop entry and package use the generated icons in
`src-tauri/icons/`.
