# SYNTARA design system

## Identity

- **Name:** SYNTARA — from *synthesis* and *ara* (an altar / a place of focus).
- **Mark:** an original geometric « S » inside a rounded square, with an orbit
  dot. It expresses a controlled orbit around a centre, not a chatbot.
- **Tone:** calm, premium, technical, low-noise. Long sessions must remain
  readable. The accent is rare; hierarchy comes from ink and space.
- **No borrowed identity:** no OpenMausBot, NOD, n8n, OpenAI or Anthropic logo,
  colour or mascot is used.

## Palette

| Token | Dark | Light | Use |
|---|---|---|---|
| `--bg` | `#06080F` | `#F5F7FB` | application background |
| `--panel` | `#0C1220` | `#FFFFFF` | sidebar, dialogs |
| `--card` | `#111B2E` | `#FFFFFF` | cards |
| `--ink` | `#E8EEF9` | `#0E172A` | primary text |
| `--ink-2` | `#AAB6CA` | `#4B5870` | secondary |
| `--ink-3` | `#74839B` | `#7C879C` | metadata |
| `--accent` | `#35E0C2` | `#0C9B86` | action, focus, live |
| `--violet` | `#8B7CFF` | `#5B4BD6` | agents, plans |
| `--amber` | `#F6C177` | `#A96B0B` | warning, approval |
| `--danger` | `#FF6B7A` | `#D43B4C` | destructive, error |
| `--success` | `#4ADE80` | `#128A4B` | completed, ready |

## Typography

- UI: system sans stack (Inter when installed), 13–15 px body, 23 px page
  titles, 30 px stats. No decorative font.
- Code and identifiers: system monospace.
- Three weights: 400 body, 500 labels, 600/650 titles. No 700.
- Sentence case in French/English; no all-caps except micro section labels.

## Shape and spacing

- 4 px base grid.
- Radius: 9 px controls, 10 px small, 12–14 px cards, 16 px modals.
- Borders are 1 px low-contrast lines. Shadows are rare and deep, never neon.
- Cards use a subtle vertical gradient; accents appear as a soft glow.

## Components

- `nav-item` with icon, label, optional approval badge.
- Stat card, list row, table, empty state.
- Buttons: default, primary (accent), violet, danger, ghost, small.
- Badges: status, risk, trust, identifier.
- Modal with backdrop, header, body, footer.
- Toast stack, SSE live badge, terminal, workflow canvas.
- States: loading, empty, error, disabled, pending approval, completed.

## Accessibility

- `prefers-color-scheme` is respected on first load when no choice is stored.
- Focus rings use the accent and are never removed.
- Text contrast targets 4.5:1 in both themes.
- Keyboard: Escape closes modals, Cmd/Ctrl+K opens the assistant, Enter sends,
  Shift+Enter inserts a newline, terminal forwards arrows/control keys.
- Reduced motion: transitions are short and opacity-based; no autoplay.

## Screens

Current screenshots live in `docs/assets/`:
`dashboard.png`, `agents.png`, `browser.png`, `computer.png`, `computer-container.png`, `mcp.png`, `connectors.png`, `plugins.png`, `marketplace.png`, `terminal.png`.
