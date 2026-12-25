# Shelldon logo

A sea shell that opens onto a waiting cursor: the shell you already have, ready for the next command.

<picture><source media="(prefers-color-scheme: dark)" srcset="logo-dark.svg"><img src="logo.svg" width="360" alt="Shelldon logo"></picture>

| Use | File |
|---|---|
| Anywhere there's room | `logo.svg`, or `logo-dark.svg` on dark backgrounds |
| Narrow or square spaces | `logo-stacked.svg`, `symbol.svg`, `symbol-dark.svg` |
| 32 px and smaller | `symbol-small.svg`, `symbol-small-dark.svg`, `favicon.ico` |
| App icon, avatar | `icon.svg`, `icon-512.png` |
| One colour | `logo-black.svg`, `logo-white.svg`, `symbol-black.svg`, `symbol-white.svg` |
| Link previews | `social-preview.png` (1280 × 640) |

| Colour | Hex | Used for |
|---|---|---|
| Ink | `#16202C` | Shell and lettering on light backgrounds, icon background |
| Sand | `#F6EFE4` | Shell and lettering on dark backgrounds |
| Coral | `#F0563A` | The cursor, and nothing else |

- Leave space around it at least as wide as the cursor is tall.
- Use the full logo at 80 px wide or more; below that, use the small symbol.
- Don't stretch, tilt or outline it, recolour the shell in coral, or join the cursor to the shell.

`python3 docs/logo/build.py` redraws every SVG. The PNG and ICO files are exported from them.
