# Colors on Android

The phone has no palette of its own. `crates/mystify/src/phone/colors.rs` makes 14 tokens from the theme
that the desktop uses, so the presets, `custom.css`, extensions and the color of the cover work there too.

## Tokens

| Token | For | Comes from (`css.rs`) |
| --- | --- | --- |
| `background`, `background_top` | Behind everything | `bg_bottom`, `bg_top` |
| `surface` | Tab bar, small player | `panel` |
| `raised` | Cards, fields, chips | `raised` |
| `pressed` | What is under the finger | `hover` |
| `overlay` | Sheets, menus, dialogs | `popup` |
| `text`, `muted`, `faint` | Names, details, hints and times | the same |
| `accent`, `on_accent` | Play button, open tab, what is on; and what is written on it | `accent`, `play_color` |
| `line` | Between rows. Decoration only | `panel_border` |
| `danger` | Deleting and errors, with a word or an icon | the red of the dialogs |
| `scrim` | Over the page while a sheet is open | black, 60 % |

If a theme leaves a color out, it is derived from the ones it has.

## Using them

```rust
let c = colors();                 // once per frame, then pass `&c` on
c.apply(ctx);                     // for the widgets of rust-glass
ui.painter().fill(row, 0., if pressed { c.pressed } else { c.background });
text(ui, name, &song.title, 16., Weight::Medium, c.text);
```

- **No other colors in pages.** If one is missing, add a token here.
- **No blur and no see-through surfaces.** Every token but `scrim` is opaque, and `apply` turns glass into
  plain surfaces. That is what keeps scrolling light.
- **Flat themes:** when `background_top` equals `background`, `c.flat` is on. Then there are no gradients
  and shadows, and nothing is drawn behind a page: the window is cleared to `background`. Draw gradients
  behind pages with `c.backdrop`, which knows that. The theme "Flat" (`themes::FLAT`) is only offered on phones.
- **Covers:** `c.wash(cover)` gives the color for the top of a page. Draw one gradient from it to
  `background`. Ask when the cover changes and keep the answer.
- **Changes of theme** need no animation of their own: when the theme fades, the tokens follow.
- **State is not color alone:** the open tab also has its label, and an error its icon.

## What the tests hold

`text`, `muted`, `faint`, `accent` and `danger` reach 4.5:1 on every surface, and `on_accent` on `accent`,
in every theme that comes with the app and in both layouts. A color that does not is moved towards white or
black until it does. To see the tokens:

```bash
MYSTIFY_PICTURE=colors.png cargo test -p mystify --lib phone_colors_picture -- --ignored
```
