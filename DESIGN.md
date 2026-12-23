# Anime Link Generator v2.0 — Design System (`DESIGN.md`)

## Surface Mode & Intent
- **Mode:** Operate (desktop productivity tool for Turkish anime community recommenders on Windows).
- **World:** *Bunkobon / Katalog Masası* — grounded in Japanese book-catalog cards, obi-strips, and editorial proofing galleys. Calm, tactile, workbench-precise; never generic neon-gamer or sterile template gray.
- **Physical Scene:** Late-evening and afternoon forum/Discord recommendation writing on Windows desktop. Ships **Sumi Ink Dark** as default with an equally crafted **Washi Paper Light** mode, dynamically synchronized with the native Windows DWM titlebar.

## Palette & Token Architecture
All surfaces share a single warm neutral hue family (`~32–35°`), shifting only lightness and opacity across elevation steps. Color is restrained (~60/30/10) with one committed accent (**Shu-iro** Japanese seal vermilion).

| Semantic Role | Token | Sumi Dark | Washi Light |
| :--- | :--- | :--- | :--- |
| Inset Input / Code Well | `--ink-well` | `#0E0D0C` | `#EAE5DC` |
| Canvas & Navigation Rail | `--ground-sumi` / `--folio-rail` | `#141311` | `#F4F1EA` |
| Raised Panel / Card Stock | `--card-stock` | `#1B1917` | `#FCFBF8` |
| Hover / Interactive Surface | `--shelf-hover` | `#24211E` | `#EEE9E0` |
| Primary Ink Text | `--ink-primary` | `#F2EFE9` | `#1B1916` |
| Secondary Ink Text | `--ink-secondary` | `#BDB6AB` | `#534D44` |
| Tertiary Ink Text | `--ink-tertiary` | `#8B8378` | `#777065` |
| Muted / Disabled Ink | `--ink-muted` | `#686158` | `#9C9488` |
| Brand Accent (Primary Action / Active) | `--shu` | `#D94E34` | `#C43E25` |
| Verified Match / Copied | `--jade` | `#4BA87A` | `#22784E` |
| Ambiguous Match / Score | `--kitsune` | `#D99B38` | `#A36A10` |
| Error / Destructive | `--beni` | `#DF5B5B` | `#BF3030` |

## Typography
- **UI Family:** Self-hosted `Figtree` variable font (`400–700`, Latin + Latin-Extended Turkish diacritics), bundled directly inside the single `.exe`.
- **Code & Data Family:** Self-hosted `JetBrains Mono` variable font (`400–600`, `tabular-nums`) used strictly for BBCode/Markdown outputs, MAL IDs, line numbers, scores, and keyboard hints.
- **Operate Scale:** `11px` micro/badges · `12px` controls/meta · `13px` body/nav · `13.5px` editor prose · `14.5px` section headers · `17–18px` view & catalog titles (`-0.025em` tracking).

## Depth, Spacing & Radii
- **Depth Strategy:** Subtle tonal elevation + whisper-quiet RGBA hairlines (`rgba(..., 0.055 / 0.095 / 0.16)`). Light mode adds soft 3-layer shadows on lifted panels; dark mode collapses to a single 1px hairline ring.
- **Spacing Grid:** Strict `4px` base unit (`4, 8, 12, 16, 20`).
- **Concentric Radii:** `--radius-panel: 10px` · `--radius-card: 8px` · `--radius-control: 6px` · `--radius-chip: 4px`.
- **Iconography:** Consistent `1.65px` stroke-width inline SVGs across all controls; zero emojis used as UI icons.
- **Motion:** Purposeful state transitions only (`130–180ms`, `cubic-bezier(0.23, 1, 0.32, 1)`), tactile `scale(0.975)` button press feedback, respects `prefers-reduced-motion`.

## Signature Interaction
- **Etkileşimli Eşleşme Denetçisi (Interactive Match Proofing Inspector):** Located beneath the Split Proofing Galley in *Mesaj Dönüştürücü*. Every detected title renders a proof row (`L03` line tag, written text, native dropdown of top 5 ranked API candidates with type/year/score, confidence badge, cache/provider badge, MAL link, and 1-click *Atla/Geri Al*). Changing any candidate or toggle re-renders the BBCode/Markdown output in Rust in `<1ms`.
