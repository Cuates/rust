# App icon sources

The app icon is the "track selector": three rows for video, audio and subtitles. The video and
subtitle rows are kept (solid indigo border) and the audio row is removed (dotted border, dimmed).

## Files

```text
backend/icons/
├── source/
│   ├── icon-master.svg       # full design, 1024 x 1024, used for 128 px and larger
│   ├── icon-medium.svg       # sturdier outlines, one text line per row, used for 32 to 64 px
│   └── icon-small.svg        # three colored bars, used for 16 and 24 px
├── 16x16.png ... 1024x1024.png   # generated, listed in backend/tauri.conf.json
├── 128x128@2x.png            # 256 px copy for high-density displays
├── icon.png                  # 512 px copy used by Linux bundles
├── icon.ico                  # Windows, 16/24/32/48/64/128/256 px, each size from its own tier
└── icon.icns                 # macOS, inset version with a soft shadow
```

`frontend/static/favicon.png` (128 px) and `frontend/static/logo.png` (256 px, shown 32 px high in the
About window) are rendered from `icon-medium.svg`.

## How the files are produced

Each SVG is a full-bleed square. Render it in any SVG renderer at the target size and wrap it as follows:

| Output | Wrapper |
| ------ | ------- |
| Windows and Linux PNGs, `icon.ico`, favicon, About logo | Rounded corners with radius 22.46 percent of the width and transparent outside; 96 percent scale (4 percent margin) from 48 px up, full canvas below that |
| `icon.png`, `icon.icns` (macOS) | Same rounded square at 80.46 percent of the canvas (824 of 1024 px), centered, with a soft drop shadow (offset about 1 percent, blur about 1.2 percent, 40 percent black) |

Tier per size: 16 and 24 px use `icon-small.svg`, 32 to 64 px use `icon-medium.svg`, 128 px and larger use
`icon-master.svg`. `icon.icns` stores PNG data for 16, 32, 64, 128, 256, 512 and 1024 px.

macOS does not round or shadow icons for the app, which is why its file carries the margin and shadow.

## Rollback

Revert the commit that introduced these files. Every icon file returns to its previous version from git history.
