# nerdtype

A monkeytype-style typing speed test that runs in your terminal, on a solid
near-black background with a soft animated blue ordered-dither glow in the
top-left corner.

![nerdtype](assets/test.png)

More previews: [big pixel-font text](assets/big-text.png) ·
[results screen](assets/results.png)

```
wpm 0   acc 100%   0/5

      the quick brown fox jumps over the lazy dog ...

   tab  restart     esc  quit
```

## Features

- Timed tests (`--time`, default 30s) or fixed word counts (`--words`).
- In-game config bar: switch between time presets (15/30/60/120s) and word
  presets (10/25/50/100) with the arrow keys, monkeytype-style. Custom CLI
  values also appear in the bar.
- Adjustable typing text size (1–3) with `⌥↑`/`⌥↓` (Option+Up/Down), `PgUp`/`PgDn`,
  or `--text-size N`. Size 1 uses the terminal font; sizes 2–3 use a built-in
  5×7 pixel font drawn with square half-block pixels (size 2: 6 cells wide × 4
  rows; size 3: 2× scale), so letters keep clean proportions and work in
  Ghostty and any truecolor terminal — no special protocol needed.
- Theming: 6 built-in presets (`Ctrl+T`), custom colors via a theme file, and a
  dither on/off toggle (`Ctrl+D`).
- Monkeytype-style punctuation and numbers toggles in the top bar (`Ctrl+P` /
  `Ctrl+N`, or `--punctuation` / `--numbers`): capitalised sentence starts,
  commas, periods, `?`/`!`, quotes, parentheses, colons, semicolons, hyphens,
  English contractions (it's, don't, …), and random 1–4 digit numbers.
- Live WPM, accuracy and timer/progress in the header.
- Per-character feedback: correct, wrong, overtyped extras, and a block caret.
- Monkeytype-style results screen: big block-digit WPM and accuracy on the
  left, a braille chart (WPM, raw, errors) on the right, secondary stats
  (test type, raw, characters, consistency, time), and buttons for next test,
  repeat test and quit.
- Solid near-black background with a 6-level blue ordered-dither glow that
  drifts and shimmers in the top-left corner. The glow is drawn with square
  half-block pixels (`▀`/`▄`), so the dither is twice as fine as a per-cell
  background while staying square.
- Handles terminal resizes; restores the terminal cleanly on exit.

## Build & run

```sh
cargo build --release
./target/release/nerdtype              # 30 second timed test
./target/release/nerdtype --time 60    # 60 second timed test
./target/release/nerdtype --words 25   # 25 word test
./target/release/nerdtype --text-size 2  # bigger typing text
```

## Keys

| Key | Action |
| --- | --- |
| type | start typing — timer starts on the first key |
| backspace | delete a character (at word start: previous word) |
| space | move to the next word |
| tab | restart with fresh words (next test) |
| r | repeat the same word set (on the results screen) |
| ← / → | previous / next mode preset |
| ↑ / ↓ | switch between time and words mode (remembers each value) |
| ⌥↑ / ⌥↓ (or PgUp / PgDn) | make the typing text bigger / smaller (1–3) |
| Ctrl+P | toggle punctuation |
| Ctrl+N | toggle numbers |
| Ctrl+D | toggle the dither background |
| Ctrl+T | cycle built-in themes |
| esc / ctrl+c | quit |

## Theming

Themes control the background, the dithered glow, the typing colors, caret,
buttons, chart, and UI labels.

### In-game

- **Ctrl+T** cycles built-in presets: `cobalt` (default), `mono`, `amber`,
  `matrix`, `sakura`, `gruvbox`.
- **Ctrl+D** turns the dithered background on/off (the solid `bg` color stays).
- The config bar shows the active theme name and dither state.

### Command line

```sh
nerdtype --preset amber          # start with a built-in theme
nerdtype --list-themes           # list preset names
nerdtype --theme mytheme.conf    # load a custom theme file
nerdtype --no-dither             # start with the dither background off
```

### Custom colors

Copy `theme.conf.example` to `~/.config/nerdtype/theme.conf` (it is loaded
automatically when present), or pass any file with `--theme <path>`. The format
is simple `key = value` lines with `#rrggbb` colors:

```ini
name = mytheme
bg = #0a0b0e          # solid background
glow = #3064e8        # brightest dither color (levels fade from bg to glow)
dither = true         # false = solid bg only
text = #9eaac6        # untyped characters
correct = #eef3fc
error = #ff5c6a
extra = #c64256
dim = #7a88a4
label = #ced7e8
main = #ffcc66        # accent: numbers, big stats, chart, keys
caret_bg = #ffcc66
caret_fg = #0a0e18
button_bg = #1c202a
active_bg = #3c3014
grid = #384052
```

Missing keys fall back to the cobalt defaults, and `caret_bg` defaults to
`main` when omitted. Unknown keys or invalid colors are reported with the line
number.

## Tests

```sh
cargo test                  # typing logic unit tests
python3 tests/pty_smoke.py  # end-to-end PTY smoke test (needs a release build)
```

The PTY test drives the real binary in a pseudo-terminal: completes a words-mode
test with a typo + backspace, checks the results screen, restarts with Tab,
auto-finishes a 2s time test, verifies clean exit/terminal restore, and resizes
the terminal mid-test.

## License

MIT — see [LICENSE](LICENSE).
