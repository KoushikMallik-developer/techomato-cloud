# Techomato Cloud brand

## Logo

A plain cloud made of one rounded bar and two circles, filled with Techomato orange `#C8381F`.

- Source: [`desktop/public/favicon.svg`](../desktop/public/favicon.svg). The app icons in `desktop/src-tauri/icons/` are made from it.
- Use it flat in one colour. The README banner is the one place it carries a gradient (`#ED8C74` to `#C8381F`) on a dark background.
- Next to the name, the logo goes to the left of "Techomato Cloud", vertically centred.

## Colours

One accent colour, Techomato orange, on neutral Windows 11 surfaces. The whole shade ramp is in [`desktop/src/main.tsx`](../desktop/src/main.tsx).

| Use | Light theme | Dark theme |
|---|---|---|
| Accent: buttons, links, selected items | `#C8381F` with white text | `#ED8C74` with black text |
| Hover | `#A52D17` | `#E6775D` |
| Pressed | `#8C2613` | `#DE6247` |
| Window background (Mica) | `#F3F3F3` | `#202020` |
| Card background | `#FBFBFB` | `#2B2B2B` |

Every pair above reads at 4.5:1 or better. Green, yellow and red mean status only (healthy, warning, failed). Never use them as decoration. Badges and anything else outside the app use `#C8381F`.

## Type

Segoe UI Variable on Windows, then Segoe UI, Inter, Ubuntu and the system font. There are no custom fonts. Sizes and weights come from Fluent UI.

## Names

| Write | For |
|---|---|
| **Techomato Cloud** | the product, the desktop app, the title bar |
| **Techomato Core** | the background service on the server |
| **Techomato** | short form when the product acts: "Techomato creates these records" |
| `techomato` (lower case) | only in paths, commands and the Linux group: `/var/lib/techomato`, `sudo techomato-setup` |

## Voice

- Plain, short sentences, the way you'd explain it to a friend who runs their own server.
- Say what happens and what to do next: "Start recreates it (your buckets and files are kept)".
- British spelling: organised, recognises, cancelled.
- Use `·` to separate short facts in one line and `→` for menu paths: "Network → Domains & DNS".
- No exclamation marks, no marketing words in the app.

## Images

README screenshots are taken in the dark theme at 1360 × 860 with example data (203.0.113.7, 2001:db8::/32, example.com), never a real address. Take them again whenever a page they show changes.
