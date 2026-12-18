# Redesign C ("big type and pills")

The approved design lives on the Doop canvas https://doop.design/c/8bCm0fU4yo. The style guide
there is `redesign-kade` (section "Direction C"). Read frames with the Doop MCP
(`get_frame_screenshot`, `get_frame`) when a detail is unclear. Frame ids:

| Screen | Frame |
|---|---|
| Files, Browse (default view) | `uLkyUoHJfY` |
| Files, Compare | `2c9164Hqrh` |
| Server browser | `eBQYhEQoMa` |
| Tunnels | `bsGaRA7yQg` |
| Sync folder dialog | `qbqJlI1Nnp` |
| Backups | `_2_G312aHg` |
| Settings | `iy5kbOOieR` |
| Colour themes on Compare | `5jVm2dH4lM` cobalt, `1l8Ek3I1uN` signal, `iB4oke7c-4` pine, `I9X6LNWjVD` night |

## Rules that do not bend

- This Mac (left) and the server (right) are always visible side by side. Browse is the default
  Files view; Compare is the second view.
- Keep Kade's palette system: `data-palette` (pine, haven, duin, schemer) x `data-scheme` (light,
  dark) in `src/lib/themes.css`. The design's accent ("hot") is the palette's `--accent`; the
  design's ground, card, ink, muted and line map to `--snow`, `--paper`, `--granite`, `--lichen`,
  `--mist`. If `--snow` is too close to `--paper` for white cards to read (it is in Pine light:
  #f6f7f4 on #ffffff), add one `--ground` token per palette and scheme rather than reusing
  another token, and record its contrast in `docs/plans/themes.md`. Do not add the Doop colour themes (cobalt, signal, night) as palettes.
- Accent means "goes up to the server" (upload, Start sync). Ink (`--inverse`) is the neutral
  action and "comes down" (download, Connect, Restore, Add tunnel). Green (`--online`) is only
  connected / listening. Red and amber keep their meaning.
- Copy comes from the product's existing strings (`src/lib/locales/nl.ts` keys). New strings get
  a Dutch translation in the same file.
- No feature is dropped silently. Every function of a replaced component is ported or listed in
  the phase report as a deliberate drop with its reason.

## Visual language

- Font: Archivo variable with width axis (`@fontsource-variable/archivo/wdth.css`), replacing
  Instrument Sans for UI. Monospace stays only where the old UI used it for typed data, if at all.
- Screen title: 64px, weight 850, `font-stretch: 80%`, letter-spacing -0.035em, line-height 0.92.
  Section titles 26px weight 850 width 80%.
- Shapes: pills (`border-radius: 999px`) for buttons, chips, mode tracks, selection rows; 24px
  radius for cards; no hairline-boxed panes.
- Ground is `--snow`; content sits on `--paper` cards with no border.

## Shell

- Top bar (replaces Sidebar and TabBar): anchor mark, "Servers" pill (opens the server
  browser), one pill per open tab (ink when active, green dot when connected, close on hover),
  Ctrl K search field, Backups (history icon), Settings. The active screen's round button is ink.
- Connection screen header: the connection name as the screen title; under it a line with green
  "Connected", protocol, user and sign-in method, and a Disconnect link. Right side: the hero
  action for the current view.
- Mode track: Files, Terminal, Tunnels (count), Status as a pill track (the same switch the old
  TabToolbar offered, including its disabled states and tooltips for FTP).
- Server browser: workspace pills with counts (switch, manage), the workspace name as title,
  Import and New connection, a wide search, Recent pills, then connections as cards grouped by
  group, four per row, each group ending with an "Add to <group>" card. A card: protocol chip,
  name, user@host, sign-in method chip, tunnel count chip, "Open in a tab" + Open when a tab is
  open, otherwise Connect; Edit. Empty state for a workspace without connections.

## Phases

Each phase is one branch commit series that builds, passes `cargo test`, `cargo clippy` (no new
warnings) and `npx -y pnpm@10 check` (0 errors), and is checked in the real window before the
next starts.

1. Folder memory (done separately): last local and server folder per connection, per machine;
   "Link this folder".
2. Shell: font, top bar, server browser, connection header, mode track, Backups/Settings entry
   points. Remove Sidebar and TabBar once every function is ported.
3. Files Browse: two cards side by side with breadcrumb (last segment bold), go up, refresh,
   show-hidden round buttons, columns Name / Size / Modified, footer with count and path or
   user@host, ink pill selection, the hero action naming the selection ("Download laravel.log"
   + "into ~/Sites/acme", or "Upload … " in the accent). View switch Browse / Compare (Compare
   disabled until phase 4).
4. Compare: one list joining the two current folders by name. Files compare by size and
   modification time (tolerance 2 s, 60 s for FTP); folders show only presence (in both / only
   here / only on server). Status chip, suggested move per row (upload / download via the
   existing `tabs.send`), counts and filter pills, hero "Upload N newer items" / "Download N from
   server". Non-recursive; opening a folder opens it on both sides.
5. Tunnels, Sync folder dialog, Backups (own screen, not a dialog), Settings restyle.
