# Antarctic Night

A theme is **26 named colours** and the terminal's mapping onto them.
Edit it once, then *sync* it to every app.

## Targets

- [x] Rex and Ghostty, from one theme file
- [x] Neovim, through `custom.recoloured-catppuccin`
- [ ] bat, with Catppuccin's [scope rules](https://github.com/catppuccin/bat)

> Rex reads every colour as Display P3, so the same hex value
> looks the same everywhere.

### Sync

```sh
ratatheme sync "Antarctic Night"
```

| Target  | Applies by            |
|---------|-----------------------|
| Rex     | `client.theme.import` |
| bat     | `bat cache --build`   |

---

1. Pick a colour.
2. Nudge its ~~hue~~ lightness.
