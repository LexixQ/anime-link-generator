# Interface Design System — Anime Link Generator

- **Direction:** Bunkobon / Katalog Masası (Operate-mode desktop workbench)
- **Themes:** Sumi Dark (`#141311` canvas, `#1B1917` card, `#0E0D0C` inset) & Washi Light (`#F4F1EA` canvas, `#FCFBF8` card, `#EAE5DC` inset)
- **Accent:** Shu-iro vermilion (`#D94E34` dark / `#C43E25` light)
- **Depth Strategy:** Subtle warm tonal layering + RGBA hairlines (light mode 3-layer soft lift shadow, dark mode 1px hairline ring)
- **Spacing Base Unit:** `4px` (`4, 8, 12, 16, 20`)
- **Typography:** Self-hosted `Figtree` (400–700) + `JetBrains Mono` (400–600, tabular-nums); fixed Operate scale `11/12/13/14.5/17/18px`
- **Shell Proportions:** `216px` left nav rail (`204px` below `1080px`) + `50px` universal top format strip + fluid workspace; min window `960×620`, default `1260×780`

## Reusable Component Measurements
- **Nav Item:** `36px h · 0 10px pad · 6px radius · 13px/500 · 16px SVG icon`
- **Primary Button:** `34px h · 0 13px pad · 6px radius · 12.5px/600 · --shu bg`
- **Secondary / Ghost Button:** `34px h (sm: 28px, xs: 24px) · 6px radius · 1px --hairline-std`
- **Segmented Control:** `3px pad · --ink-well bg · 6px outer / 4px inner concentric radius · 26px item h`
- **Metadata Toggle Chip:** `28px h · 0 9px pad · 6px radius · --shu-soft active fill`
- **Panel / Card:** `10px radius · --card-stock bg · --shadow-card · 38px pane header`
- **Proof Row:** 6-col grid (`44px | 1fr | 1.8fr | 68px | 66px | 76px`) · `5px 8px pad · 6px radius`
- **Catalog Poster Frame:** `116×166px · 8px radius · 1px inset --image-outline`
