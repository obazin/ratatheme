# ratatheme

Edit colour themes in the terminal, keep them in one store, and sync each one to Rex, Ghostty, Neovim and bat so that it looks the same everywhere.

A theme is the 26 colours of a Catppuccin palette, under Catppuccin's names (rosewater to crust), plus the terminal's mapping onto them: which colour is the background, the cursor, and each of the 16 ANSI slots. Every target is rendered from that one description.

## Running it

Inside the dev shell (`direnv` or `nix develop`):

```sh
just run                                   # the editor, on the store
just sync                                  # every theme, every target
just sync "Antarctic Night" --target neovim,bat
cargo run -- list                          # the store's themes
```

The installed binary takes the same commands: `ratatheme`, `ratatheme sync [THEME…] [--target …]`, `ratatheme list`. `--store DIR` and `--config FILE` apply to all of them.

## The editor

The left column lists the palette; a `·` marks the colours `D` derives. The right side previews the theme, and under the preview the selected colour has one text field per parameter (hex; red, green and blue; OKLCH lightness, chroma and hue) and says where the terminal uses it. The previews are:

1. **Rust**: a source file highlighted by syntect with the bat theme the bat target writes, so it matches `bat` exactly.
2. **Markdown**: the same, for a Markdown file.
3. **ls -lah**: a GNU `ls -lah --color` listing with its default colours (`LS_COLORS` unset), in the terminal's ANSI colours, and the 16 colours as swatches.

The editor's own frame is drawn in the theme being edited.

| Key | Does |
| --- | --- |
| `j` `k` (arrows) | Select a colour; `g` `G` jump to the first and last |
| `h` `l` (arrows) | Lower or raise the focused component a step; `H` `L` (or Shift) take five |
| `Tab`, `Shift-Tab` | Focus lightness, chroma or hue |
| `Enter` or `#`, `e` | Edit the selected colour's fields, starting at hex (`e`: at the focused component). Typing replaces a field; `Tab` `Shift-Tab` (or `↓` `↑`) apply it and move to the next or previous one, so the colour and the other fields update live; `Enter` applies and closes, `Esc` puts the colour back. The whole edit undoes in one step |
| `[` `]` | Previous or next theme |
| `1` `2` `3` | Preview Rust, Markdown or the listing |
| `D` | Derive the 13 in-between colours from the others |
| `u` | Undo; consecutive steps on one colour and component undo together |
| `w` | Save the theme to the store |
| `s` | Save, then sync it to every target in the background |
| `n` | New theme: a copy of this one under a name you type |
| `q`, `Esc` | Quit; with unsaved changes, a second `q` confirms |

Steps are taken in OKLCH, so a lightness step looks the same on every hue: 0.01 lightness, 0.005 chroma or 2° of hue, five times that with Shift. A colour pushed out of gamut loses chroma rather than hue. Chroma stops at the gamut's edge, so the first step back down always shows; lightness and hue keep the chroma asked for, so stepping back restores a colour the gamut squeezed on the way. A typed lightness, chroma or hue is fitted to the gamut the same way.

### Derivation

`D` keeps 13 anchors (rosewater, the six terminal accents, text, both subtexts, surface1, surface2 and base) and recomputes the rest from them, the way Antarctic Night's Neovim port was made:

- flamingo, maroon, peach, mauve, sky, sapphire and lavender take the hue shift, saturation ratio and lightness change of the two terminal accents on either side of them in Catppuccin Mocha's hue circle, weighted by distance;
- the overlays are spaced evenly between surface2 and subtext0, and surface0 sits halfway between base and surface1;
- mantle and crust are darkened from base by Catppuccin Mocha's lightness steps.

## The store

One `<slug>.toml` per theme, by default in `~/nix-config/themes/`:

```toml
name = "Antarctic Night"
appearance = "dark"

[palette]
rosewater = "#f0e4d8"
# … all 26 colours, in Catppuccin's order

[terminal]          # optional: this is the default, Catppuccin's mapping
background = "base"
foreground = "text"
cursor = "rosewater"
cursor_text = "base"
selection_background = "surface2"
selection_foreground = "text"
ansi = ["surface1", "red", "green", "yellow", "blue", "pink", "teal", "subtext1",
        "surface2", "red", "green", "yellow", "blue", "pink", "teal", "subtext0"]
```

A terminal colour is a palette colour by name, or a fixed `#rrggbb`.

### Colour space

Hex values are written as they are, with no conversion, so a colour looks the same everywhere only when every terminal reads hex values in the same colour space. ratatheme's OKLCH maths reads the values with the sRGB transfer curve, which Display P3 shares.

- **Rex** reads its theme colours and the colours programs send as Display P3, so inside Rex a hex value looks the same in the terminal, in Neovim and in bat.
- **Ghostty** reads them as sRGB unless its configuration sets `window-colorspace = display-p3`. Without that line the same theme looks less saturated in Ghostty than in Rex.
- **Rex's "Force Theme Palette for Text"** (Settings, or `rex do client.setting.terminal.colors.palette value=false`) replaces every RGB text colour with the nearest of the theme's terminal colours when it is on. Neovim and bat then lose the palette colours the terminal has no slot for: mauve and lavender are drawn in the text colour, peach in yellow, sky in teal, flamingo in pink. Turn it off for Neovim and bat to look as the previews show.

## Targets

| Target | Writes | Applies by |
| --- | --- | --- |
| Rex | `~/.config/rex/themes/<name>`, a Ghostty theme file | `rex do client.theme.import path=…`, only when the file changed |
| Ghostty | `~/.config/ghostty/themes/<name>` | nothing: reload Ghostty's config (⌘⇧, on macOS) |
| Neovim | `lua/custom/<slug>.lua`, `colors/<slug>.lua` and `lua/lualine/themes/<slug>.lua` in `~/.config/nvim` | reloading the scheme in every running Neovim that shows it, over its server socket |
| bat | `~/.config/bat/themes/<name>.tmTheme` | `bat cache --build`, only when the file changed |

A file whose contents are unchanged is not rewritten. A file is replaced whole, so a home-manager link at that path becomes a plain file.

The Neovim module calls the configuration's `custom.recoloured-catppuccin` loader, which applies Catppuccin's highlight groups (Mocha's for a dark theme, Latte's for a light one) with the palette and registers it for lualine. The running instances are found through their sockets under `$TMPDIR/nvim.$USER/`, `$XDG_RUNTIME_DIR` and, on macOS, the per-user temporary folder, so a sync from inside a Nix dev shell still reaches them.

The bat theme is Catppuccin's own `.tmTheme` (`templates/catppuccin.tmTheme`, from [catppuccin/bat](https://github.com/catppuccin/bat), MIT) with each colour replaced by its name and filled in from the palette.

## Configuration

`~/.config/ratatheme/config.toml` is optional; every key in it is too:

```toml
store = "~/nix-config/themes"
rex = "~/.config/rex/themes"
ghostty = "~/.config/ghostty/themes"
neovim = "~/.config/nvim"
bat = "~/.config/bat/themes"
targets = ["rex", "ghostty", "neovim", "bat"]   # what sync writes
```

## Not yet

- Re-importing a theme into Rex under a name it already has may add a second copy instead of updating the first; the Rex target only imports when the file changed.
- Bulk operations (lighten every colour above a lightness, shift the background's hue) and a home-manager activation step running `ratatheme sync`.
- Renaming or deleting a theme from the editor.

## Checks

`just check` runs the tests, Clippy with warnings denied, the formatting check and rustdoc. `just build` builds the package with Nix.
