//! Frame composition: animated ordered-dither background + text UI.

use std::fmt::Write as _;

use crate::font::{self, glyph};
use crate::test::{Mode, Test, TEXT_SIZES, time_options, word_options};
use crate::theme::Theme;

// ---------------------------------------------------------------------------
// Colours / inks
// ---------------------------------------------------------------------------

/// Semantic foreground colours. The actual RGB values come from the active
/// theme (see `Palette`).
#[repr(usize)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Ink {
    Untyped = 0,
    Correct,
    Wrong,
    Extra,
    Dim,
    Label,
    Main,
    Accent,
    CaretFg,
    Grid,
}

const INK_COUNT: usize = 10;

/// Semantic explicit background colours (everything else uses the dithered
/// background or the text cell background).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Bg {
    None,
    Caret,
    Button,
    Active,
}

/// Number of palette levels used by the dithered background.
const BG_LEVELS: usize = 6;

/// Bayer 8x8 ordered-dither threshold matrix (0..63).
const BAYER: [u8; 64] = [
    0, 32, 8, 40, 2, 34, 10, 42, 48, 16, 56, 24, 50, 18, 58, 26, 12, 44, 4, 36, 14, 46, 6, 38, 60,
    28, 52, 20, 62, 30, 54, 22, 3, 35, 11, 43, 1, 33, 9, 41, 51, 19, 59, 27, 49, 17, 57, 25, 15,
    47, 7, 39, 13, 45, 5, 37, 63, 31, 55, 23, 61, 29, 53, 21,
];

// ---------------------------------------------------------------------------
// Cell buffer
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct Cell {
    ch: char,
    ink: Ink,
    bg: Bg,
}

impl Default for Cell {
    fn default() -> Self {
        Cell {
            ch: ' ',
            ink: Ink::Untyped,
            bg: Bg::None,
        }
    }
}

pub struct Buffer {
    pub cols: usize,
    pub rows: usize,
    cells: Vec<Cell>,
}

impl Buffer {
    pub fn new(cols: usize, rows: usize) -> Self {
        Buffer {
            cols,
            rows,
            cells: vec![Cell::default(); cols.max(1) * rows.max(1)],
        }
    }

    pub fn clear(&mut self) {
        for cell in &mut self.cells {
            *cell = Cell::default();
        }
    }

    fn put(&mut self, x: isize, y: isize, ch: char, ink: Ink, bg: Bg) {
        if x < 0 || y < 0 {
            return;
        }
        let (x, y) = (x as usize, y as usize);
        if x >= self.cols || y >= self.rows {
            return;
        }
        self.cells[y * self.cols + x] = Cell { ch, ink, bg };
    }

    fn text(&mut self, x: &mut isize, y: isize, s: &str, ink: Ink) {
        for ch in s.chars() {
            self.put(*x, y, ch, ink, Bg::None);
            *x += 1;
        }
    }
}

// ---------------------------------------------------------------------------
// Dithered animated background
// ---------------------------------------------------------------------------
//
// Each terminal cell is treated as a 1x2 grid of square "pixels" drawn with the
// upper/lower half-block characters (▀ / ▄). Terminal cells are about twice as
// tall as they are wide, so each half-cell pixel is square, and a cell mixes two
// adjacent palette colours to double the effective dither resolution.

struct BgParams {
    cols: usize,
    rows: usize,
    aspect: f32,
    cx: f32,
    cy: f32,
    t: f32,
    enabled: bool,
}

impl BgParams {
    fn new(cols: usize, rows: usize, t: f32, enabled: bool) -> Self {
        let aspect = (rows as f32 * 2.0) / cols.max(1) as f32;
        // Glow anchored near the top-left corner, drifting gently.
        let cx = 0.04 + 0.035 * (t * 0.17).sin();
        let cy = 0.02 + 0.04 * (t * 0.13).cos();
        BgParams {
            cols,
            rows,
            aspect,
            cx,
            cy,
            t,
            enabled,
        }
    }

    /// Glow intensity at a square subpixel (px in 0..cols, py in 0..2*rows).
    fn value(&self, px: usize, py: usize) -> f32 {
        let nx = px as f32 / self.cols.max(1) as f32;
        let ny = py as f32 / (self.rows * 2).max(1) as f32;
        let dx = nx - self.cx;
        let dy = (ny - self.cy) * self.aspect;
        let dist = (dx * dx + dy * dy).sqrt();
        let glow = (-(dist / 0.25).powi(2) * 2.6).exp();
        let ripple = 0.82 + 0.18 * (dist * 11.0 - self.t * 0.8).sin();
        (glow * ripple).clamp(0.0, 1.0)
    }

    /// True for cells outside the glow, where the background is the solid base.
    fn far(&self, x: usize, y: usize) -> bool {
        let nx = (x as f32 + 0.5) / self.cols.max(1) as f32;
        let ny = (y as f32 + 0.5) / self.rows.max(1) as f32;
        let dx = nx - self.cx;
        let dy = (ny - self.cy) * self.aspect;
        dx * dx + dy * dy > 0.42 * 0.42
    }

    fn cell_average(&self, x: usize, y: usize) -> f32 {
        (self.value(x, 2 * y) + self.value(x, 2 * y + 1)) * 0.5
    }
}

/// Returns `(mask, lower, upper)`: `mask` bit 0 is the top square pixel and bit
/// 1 the bottom one (set when that pixel uses the upper palette colour), plus
/// the two adjacent palette indices for the cell.
fn cell_pattern(bg: &BgParams, x: usize, y: usize) -> (u8, usize, usize) {
    if !bg.enabled || bg.far(x, y) {
        return (0, 0, 0);
    }
    let v = bg.cell_average(x, y);
    let scaled = v * (BG_LEVELS - 1) as f32;
    let lower = (scaled.floor() as usize).min(BG_LEVELS - 1);
    let upper = (lower + 1).min(BG_LEVELS - 1);
    let frac = (scaled - lower as f32).clamp(0.0, 1.0);
    if upper == lower {
        return (0, lower, upper);
    }

    let threshold = |sy: usize| -> f32 {
        let sx = x % 8;
        let sy = sy % 8;
        (BAYER[sy * 8 + sx] as f32 + 0.5) / 64.0
    };
    let mut mask = 0u8;
    if frac > threshold(2 * y) {
        mask |= 1;
    }
    if frac > threshold(2 * y + 1) {
        mask |= 2;
    }
    (mask, lower, upper)
}

/// Single background colour behind text glyphs (average of the cell's pixels).
fn text_bg_level(bg: &BgParams, x: usize, y: usize) -> usize {
    if !bg.enabled || bg.far(x, y) {
        return 0;
    }
    let v = bg.cell_average(x, y);
    ((v * (BG_LEVELS - 1) as f32).round() as usize).min(BG_LEVELS - 1)
}

// ---------------------------------------------------------------------------
// Frame serialization
// ---------------------------------------------------------------------------

/// Precomputed ANSI escapes for the active theme (one frame).
struct Palette {
    fg: [String; INK_COUNT],
    bg_levels: [String; BG_LEVELS],
    fg_levels: [String; BG_LEVELS],
    caret_bg: String,
    button_bg: String,
    active_bg: String,
}

impl Palette {
    fn new(theme: &Theme) -> Self {
        let mut fg: [String; INK_COUNT] = std::array::from_fn(|_| String::new());
        let inks = [
            (Ink::Untyped, theme.text),
            (Ink::Correct, theme.correct),
            (Ink::Wrong, theme.error),
            (Ink::Extra, theme.extra),
            (Ink::Dim, theme.dim),
            (Ink::Label, theme.label),
            (Ink::Main, theme.main),
            (Ink::CaretFg, theme.caret_fg),
            (Ink::Grid, theme.grid),
        ];
        for (ink, color) in inks {
            fg[ink as usize] = color.fg_esc();
        }
        fg[Ink::Accent as usize] = format!(
            "\x1b[1;38;2;{};{};{}m",
            theme.main.0, theme.main.1, theme.main.2
        );

        let mut bg_levels: [String; BG_LEVELS] = std::array::from_fn(|_| String::new());
        let mut fg_levels: [String; BG_LEVELS] = std::array::from_fn(|_| String::new());
        for i in 0..BG_LEVELS {
            let t = (i as f32 / (BG_LEVELS - 1) as f32).powf(1.8);
            let c = theme.bg.lerp(theme.glow, t);
            bg_levels[i] = c.bg_esc();
            fg_levels[i] = c.fg_esc();
        }

        Palette {
            fg,
            bg_levels,
            fg_levels,
            caret_bg: theme.caret_bg.bg_esc(),
            button_bg: theme.button_bg.bg_esc(),
            active_bg: theme.active_bg.bg_esc(),
        }
    }
}

/// Serializes the buffer into `out` as one synchronized ANSI update.
pub fn render_frame(buf: &Buffer, t: f32, theme: &Theme, out: &mut String) {
    out.clear();
    out.push_str("\x1b[?2026h");
    let cols = buf.cols;
    let rows = buf.rows;
    let bg = BgParams::new(cols, rows, t, theme.dither);
    let pal = Palette::new(theme);
    for y in 0..rows {
        let _ = write!(out, "\x1b[{};1H", y + 1);
        let mut last_bg: &str = "";
        let mut last_fg: &str = "";
        for x in 0..cols {
            let cell = &buf.cells[y * cols + x];

            if cell.bg != Bg::None {
                let bg_esc = match cell.bg {
                    Bg::Caret => pal.caret_bg.as_str(),
                    Bg::Button => pal.button_bg.as_str(),
                    Bg::Active => pal.active_bg.as_str(),
                    Bg::None => unreachable!(),
                };
                if bg_esc != last_bg {
                    out.push_str(bg_esc);
                    last_bg = bg_esc;
                }
                if cell.ch != ' ' {
                    let fg = pal.fg[cell.ink as usize].as_str();
                    if fg != last_fg {
                        out.push_str(fg);
                        last_fg = fg;
                    }
                    out.push(cell.ch);
                } else {
                    out.push(' ');
                }
            } else if cell.ch != ' ' {
                let bg_esc = pal.bg_levels[text_bg_level(&bg, x, y)].as_str();
                if bg_esc != last_bg {
                    out.push_str(bg_esc);
                    last_bg = bg_esc;
                }
                let fg = pal.fg[cell.ink as usize].as_str();
                if fg != last_fg {
                    out.push_str(fg);
                    last_fg = fg;
                }
                out.push(cell.ch);
            } else {
                let (mask, lower, upper) = cell_pattern(&bg, x, y);
                if mask == 0 {
                    let bg_esc = pal.bg_levels[lower].as_str();
                    if bg_esc != last_bg {
                        out.push_str(bg_esc);
                        last_bg = bg_esc;
                    }
                    out.push(' ');
                } else if mask == 3 {
                    let bg_esc = pal.bg_levels[upper].as_str();
                    if bg_esc != last_bg {
                        out.push_str(bg_esc);
                        last_bg = bg_esc;
                    }
                    out.push(' ');
                } else {
                    let bg_esc = pal.bg_levels[lower].as_str();
                    if bg_esc != last_bg {
                        out.push_str(bg_esc);
                        last_bg = bg_esc;
                    }
                    let fg = pal.fg_levels[upper].as_str();
                    if fg != last_fg {
                        out.push_str(fg);
                        last_fg = fg;
                    }
                    out.push(if mask == 1 { '▀' } else { '▄' });
                }
            }
        }
    }
    out.push_str("\x1b[?2026l");
}

// ---------------------------------------------------------------------------
// Layout helpers
// ---------------------------------------------------------------------------

fn center_x(cols: usize, width: usize) -> isize {
    (cols.saturating_sub(width) / 2) as isize
}

fn draw_segments(buf: &mut Buffer, cols: usize, y: isize, segs: &[(&str, Ink)]) {
    let total: usize = segs.iter().map(|(s, _)| s.chars().count()).sum();
    let mut x = center_x(cols, total);
    for (s, ink) in segs {
        buf.text(&mut x, y, s, *ink);
    }
}

fn wrap_words(words: &[String], max_w: usize, scale: usize) -> Vec<(usize, usize)> {
    let scale = scale.max(1);
    let mut lines = Vec::new();
    let mut start = 0usize;
    let mut width = 0usize;
    for (i, w) in words.iter().enumerate() {
        let wlen = w.len() * scale;
        let needed = if width == 0 { wlen } else { wlen + scale };
        if width > 0 && width + needed > max_w {
            lines.push((start, i));
            start = i;
            width = wlen;
        } else {
            width += needed;
        }
    }
    if start < words.len() {
        lines.push((start, words.len()));
    }
    lines
}

fn draw_hint(buf: &mut Buffer, cols: usize, rows: usize) {
    let size_key = if cfg!(target_os = "macos") {
        "⌥↑↓"
    } else {
        "PgUp/Dn"
    };
    if cols >= 96 {
        let segs = [
            ("←→", Ink::Untyped),
            (" mode   ", Ink::Dim),
            (size_key, Ink::Untyped),
            (" text   ", Ink::Dim),
            ("^P", Ink::Untyped),
            (" punctuation   ", Ink::Dim),
            ("^N", Ink::Untyped),
            (" numbers   ", Ink::Dim),
            ("^D", Ink::Untyped),
            (" dither   ", Ink::Dim),
            ("^T", Ink::Untyped),
            (" theme   ", Ink::Dim),
            ("tab", Ink::Untyped),
            (" restart   ", Ink::Dim),
            ("esc", Ink::Untyped),
            (" quit", Ink::Dim),
        ];
        draw_segments(buf, cols, rows as isize - 2, &segs);
    } else {
        let segs1 = [
            ("←→", Ink::Untyped),
            (" mode   ", Ink::Dim),
            (size_key, Ink::Untyped),
            (" text   ", Ink::Dim),
            ("tab", Ink::Untyped),
            (" restart   ", Ink::Dim),
            ("esc", Ink::Untyped),
            (" quit", Ink::Dim),
        ];
        draw_segments(buf, cols, rows as isize - 3, &segs1);
        let segs2 = [
            ("^P", Ink::Untyped),
            (" punctuation   ", Ink::Dim),
            ("^N", Ink::Untyped),
            (" numbers   ", Ink::Dim),
            ("^D", Ink::Untyped),
            (" dither   ", Ink::Dim),
            ("^T", Ink::Untyped),
            (" theme", Ink::Dim),
        ];
        draw_segments(buf, cols, rows as isize - 2, &segs2);
    }
}

type BarSeg = (String, Ink, Bg);

/// Number of rows the config bar occupies (2 on narrower terminals so all the
/// toggles and the theme name fit).
fn config_bar_rows(cols: usize) -> usize {
    if cols >= 130 { 1 } else { 2 }
}

fn bar_row(groups: &[Vec<BarSeg>], gap: usize) -> Vec<BarSeg> {
    let mut out: Vec<BarSeg> = Vec::new();
    for (i, g) in groups.iter().enumerate() {
        if i > 0 {
            out.push((" ".repeat(gap), Ink::Dim, Bg::None));
        }
        out.extend(g.iter().cloned());
    }
    out
}

fn draw_bar_row(buf: &mut Buffer, cols: usize, y: isize, segs: &[BarSeg]) {
    let total: usize = segs.iter().map(|(s, _, _)| s.chars().count()).sum();
    let mut x = center_x(cols, total);
    for (s, ink, bg) in segs {
        for ch in s.chars() {
            buf.put(x, y, ch, *ink, *bg);
            x += 1;
        }
    }
}

fn value_group(
    label: &str,
    label_ink: Ink,
    values: Vec<String>,
    active: Option<&str>,
) -> Vec<BarSeg> {
    let mut g: Vec<BarSeg> = Vec::new();
    g.push((label.to_string(), label_ink, Bg::None));
    for v in values {
        g.push(("  ".to_string(), Ink::Dim, Bg::None));
        let on = active == Some(v.as_str());
        if on {
            g.push((v, Ink::Accent, Bg::Active));
        } else {
            g.push((v, Ink::Dim, Bg::None));
        }
    }
    g
}

/// Monkeytype-style config bar: mode categories, presets, text size, toggles
/// and the active theme name, with active choices highlighted.
fn draw_config_bar(
    buf: &mut Buffer,
    cols: usize,
    y: isize,
    active: Mode,
    text_size: usize,
    punctuation: bool,
    numbers: bool,
    dither: bool,
    theme_name: &str,
) {
    let time_active = matches!(active, Mode::Time(_));
    let words_active = matches!(active, Mode::Words(_));
    let active_time = match active {
        Mode::Time(t) => Some(t.to_string()),
        _ => None,
    };
    let active_words = match active {
        Mode::Words(n) => Some(n.to_string()),
        _ => None,
    };
    let g_time = value_group(
        "time",
        if time_active { Ink::Accent } else { Ink::Dim },
        time_options(active).into_iter().map(|t| t.to_string()).collect(),
        active_time.as_deref(),
    );
    let g_words = value_group(
        "words",
        if words_active { Ink::Accent } else { Ink::Dim },
        word_options(active).into_iter().map(|n| n.to_string()).collect(),
        active_words.as_deref(),
    );
    let text_size_s = text_size.to_string();
    let g_text = value_group(
        "text",
        Ink::Dim,
        TEXT_SIZES.iter().map(|n| n.to_string()).collect(),
        Some(text_size_s.as_str()),
    );
    let toggle = |label: &str, on: bool| -> Vec<BarSeg> {
        vec![(
            label.to_string(),
            if on { Ink::Accent } else { Ink::Dim },
            if on { Bg::Active } else { Bg::None },
        )]
    };
    let g_dither = toggle("dither", dither);
    let g_punct = toggle("punctuation", punctuation);
    let g_nums = toggle("numbers", numbers);
    let g_theme = vec![
        ("theme".to_string(), Ink::Dim, Bg::None),
        (" ".to_string(), Ink::Dim, Bg::None),
        (theme_name.to_string(), Ink::Main, Bg::None),
    ];

    if config_bar_rows(cols) == 1 {
        let segs = bar_row(
            &[g_time, g_words, g_text, g_dither, g_punct, g_nums, g_theme],
            4,
        );
        draw_bar_row(buf, cols, y, &segs);
    } else {
        let row0 = bar_row(&[g_time, g_words], 2);
        draw_bar_row(buf, cols, y, &row0);
        let row1 = bar_row(&[g_text, g_dither, g_punct, g_nums, g_theme], 2);
        draw_bar_row(buf, cols, y + 1, &row1);
    }
}

// ---------------------------------------------------------------------------
// Typing screen
// ---------------------------------------------------------------------------

pub fn compose(
    buf: &mut Buffer,
    test: &Test,
    text_size: usize,
    theme: &Theme,
    cols: usize,
    rows: usize,
) {
    buf.clear();
    if test.finished {
        draw_results(buf, test, text_size, theme, cols, rows);
    } else {
        draw_test(buf, test, text_size, theme, cols, rows);
    }
}

fn draw_test(
    buf: &mut Buffer,
    test: &Test,
    text_size: usize,
    theme: &Theme,
    cols: usize,
    rows: usize,
) {
    let max_w = cols.saturating_sub(4).clamp(20, 88);
    let start_x = center_x(cols, max_w);

    // ---- config bar ------------------------------------------------------
    let bar_rows = config_bar_rows(cols);
    draw_config_bar(
        buf,
        cols,
        0,
        test.mode,
        text_size,
        test.punctuation,
        test.numbers,
        theme.dither,
        &theme.name,
    );

    // ---- header ----------------------------------------------------------
    let header_y = if rows >= 12 {
        (bar_rows + 1) as isize
    } else if rows >= 8 {
        bar_rows as isize
    } else {
        0
    };
    let mut hx = start_x;
    buf.text(&mut hx, header_y, "wpm ", Ink::Label);
    buf.text(
        &mut hx,
        header_y,
        &format!("{}", test.wpm().round() as i64),
        Ink::Accent,
    );
    buf.text(&mut hx, header_y, "   acc ", Ink::Label);
    buf.text(
        &mut hx,
        header_y,
        &format!("{:.0}%", test.accuracy()),
        Ink::Accent,
    );
    buf.text(&mut hx, header_y, "   ", Ink::Label);
    match test.mode {
        Mode::Time(limit) => {
            let remaining = if test.start.is_none() {
                limit as f64
            } else {
                (limit as f64 - test.elapsed).ceil().max(0.0)
            };
            buf.text(
                &mut hx,
                header_y,
                &format!("{:.0}s", remaining),
                Ink::Accent,
            );
        }
        Mode::Words(total) => {
            buf.text(
                &mut hx,
                header_y,
                &format!("{}/{}", test.word_idx.min(total), total),
                Ink::Accent,
            );
        }
    }

    // ---- words -----------------------------------------------------------
    let size = text_size.clamp(1, TEXT_SIZES[TEXT_SIZES.len() - 1]);
    if size <= 1 {
        // Normal size: crisp terminal glyphs drawn directly into the cell grid.
        let lines = wrap_words(&test.words, max_w, 1);
        let mut cur_line = 0usize;
        for (i, &(ws, we)) in lines.iter().enumerate() {
            if test.word_idx >= ws && test.word_idx < we {
                cur_line = i;
                break;
            }
        }
        let words_top = (rows / 2).saturating_sub(2) as isize;
        for offset in 0..3 {
            let li = cur_line + offset;
            if li >= lines.len() {
                break;
            }
            let (ws, we) = lines[li];
            let y = words_top + offset as isize;
            let mut x = start_x;
            for wi in ws..we {
                let caret_at_end = draw_word(buf, test, wi, &mut x, y);
                if caret_at_end {
                    // The caret consumes the separator cell after the word.
                    buf.put(x, y, ' ', Ink::CaretFg, Bg::Caret);
                    x += 1;
                } else if wi + 1 < we {
                    buf.put(x, y, ' ', Ink::Untyped, Bg::None);
                    x += 1;
                }
            }
        }
    } else {
        // Bigger sizes: 5x7 pixel font drawn with square half-block pixels so
        // the letters keep proper proportions (not condensed).
        //   size 2: 1 font pixel = 1 half-block pixel (6 cells wide, 4 rows)
        //   size 3: 1 font pixel = 2x2 half-block pixels (12 cells wide, 8 rows)
        let char_w = if size == 2 { 6usize } else { 12usize };
        let line_h = if size == 2 { 4usize } else { 8usize };
        let big_max_w = cols
            .saturating_sub(4)
            .clamp(20, if size == 2 { 160 } else { 190 });
        let big_start_x = center_x(cols, big_max_w);
        let lines = wrap_words(&test.words, big_max_w, char_w);
        let mut cur_line = 0usize;
        for (i, &(ws, we)) in lines.iter().enumerate() {
            if test.word_idx >= ws && test.word_idx < we {
                cur_line = i;
                break;
            }
        }
        let max_lines = ((rows.saturating_sub(bar_rows + 5)) / line_h).clamp(1, 3);
        let block_h = max_lines * line_h;
        let words_top = ((rows.saturating_sub(block_h)) / 2).max(bar_rows + 2) as isize;
        for offset in 0..max_lines {
            let li = cur_line + offset;
            if li >= lines.len() {
                break;
            }
            let (ws, we) = lines[li];
            let y = words_top + offset as isize * line_h as isize;
            let mut x = big_start_x;
            for wi in ws..we {
                let rendered = test.words[wi]
                    .len()
                    .max(test.inputs.get(wi).map(String::len).unwrap_or(0));
                draw_big_word(buf, test, wi, x, y, size);
                x += ((rendered + 1) * char_w) as isize;
            }
        }
    }

    // ---- bottom hint -----------------------------------------------------
    draw_hint(buf, cols, rows);
}

/// Draws one glyph in the 5x7 pixel font using square half-block pixels.
/// Size 2: 6 cells wide x 4 rows. Size 3: 12 cells wide x 7 rows (2x scale).
fn draw_pixel_char(
    buf: &mut Buffer,
    x: isize,
    y: isize,
    ch: char,
    ink: Ink,
    caret: bool,
    size: usize,
) {
    let g = glyph(ch);
    let bg = if caret { Bg::Caret } else { Bg::None };
    let fg = if caret { Ink::CaretFg } else { ink };
    if size == 2 {
        for cy in 0..4usize {
            for cx in 0..6usize {
                let top = 2 * cy < font::ROWS && g[2 * cy].as_bytes()[cx] == b'#';
                let bot = 2 * cy + 1 < font::ROWS && g[2 * cy + 1].as_bytes()[cx] == b'#';
                let sx = x + cx as isize;
                let sy = y + cy as isize;
                match (top, bot) {
                    (false, false) => {
                        if caret {
                            buf.put(sx, sy, ' ', fg, bg);
                        }
                    }
                    (true, false) => buf.put(sx, sy, '▀', fg, bg),
                    (false, true) => buf.put(sx, sy, '▄', fg, bg),
                    (true, true) => buf.put(sx, sy, '█', fg, bg),
                }
            }
        }
    } else {
        // Each font pixel covers 2 cells wide x 1 cell tall (square).
        for py in 0..font::ROWS {
            for px in 0..font::COLS {
                let on = g[py].as_bytes()[px] == b'#';
                let sx = x + (px * 2) as isize;
                let sy = y + py as isize;
                if on {
                    buf.put(sx, sy, '█', fg, bg);
                    buf.put(sx + 1, sy, '█', fg, bg);
                } else if caret {
                    buf.put(sx, sy, ' ', fg, bg);
                    buf.put(sx + 1, sy, ' ', fg, bg);
                }
            }
        }
    }
}

fn draw_big_word(buf: &mut Buffer, test: &Test, wi: usize, x: isize, y: isize, size: usize) {
    let target = &test.words[wi];
    let input = test.inputs.get(wi).map(String::as_str).unwrap_or("");
    let tbytes = target.as_bytes();
    let ibytes = input.as_bytes();
    let is_current = wi == test.word_idx && !test.finished;
    let completed = wi < test.word_idx;
    let char_w = if size == 2 { 6isize } else { 12isize };
    let caret_h = if size == 2 { 4isize } else { font::ROWS as isize };
    let mut cx = x;

    for i in 0..tbytes.len() {
        let ch = tbytes[i] as char;
        if is_current {
            if i < ibytes.len() {
                let ink = if ibytes[i] == tbytes[i] {
                    Ink::Correct
                } else {
                    Ink::Wrong
                };
                draw_pixel_char(buf, cx, y, ch, ink, false, size);
            } else if i == ibytes.len() {
                draw_pixel_char(buf, cx, y, ch, Ink::CaretFg, true, size);
            } else {
                draw_pixel_char(buf, cx, y, ch, Ink::Untyped, false, size);
            }
        } else if completed {
            let ink = if i < ibytes.len() && ibytes[i] == tbytes[i] {
                Ink::Correct
            } else {
                Ink::Wrong
            };
            draw_pixel_char(buf, cx, y, ch, ink, false, size);
        } else {
            draw_pixel_char(buf, cx, y, ch, Ink::Untyped, false, size);
        }
        cx += char_w;
    }

    // Overtyped characters beyond the target word.
    for j in tbytes.len()..ibytes.len() {
        draw_pixel_char(buf, cx, y, ibytes[j] as char, Ink::Extra, false, size);
        cx += char_w;
    }

    // Caret bar after the word when fully typed or overtyped.
    if is_current && ibytes.len() >= tbytes.len() {
        for dy in 0..caret_h {
            buf.put(cx, y + dy, ' ', Ink::CaretFg, Bg::Caret);
        }
    }
}

/// Draws one word and returns `true` if the caret should be placed in the
/// cell immediately after the word (at the separator position).
fn draw_word(buf: &mut Buffer, test: &Test, wi: usize, x: &mut isize, y: isize) -> bool {
    let target = &test.words[wi];
    let input = test.inputs.get(wi).map(String::as_str).unwrap_or("");
    let tbytes = target.as_bytes();
    let ibytes = input.as_bytes();
    let is_current = wi == test.word_idx && !test.finished;
    let completed = wi < test.word_idx;

    for i in 0..tbytes.len() {
        let ch = tbytes[i] as char;
        if is_current {
            if i < ibytes.len() {
                if ibytes[i] == tbytes[i] {
                    buf.put(*x, y, ch, Ink::Correct, Bg::None);
                } else {
                    buf.put(*x, y, ch, Ink::Wrong, Bg::None);
                }
            } else if i == ibytes.len() {
                buf.put(*x, y, ch, Ink::CaretFg, Bg::Caret);
            } else {
                buf.put(*x, y, ch, Ink::Untyped, Bg::None);
            }
        } else if completed {
            if i < ibytes.len() && ibytes[i] == tbytes[i] {
                buf.put(*x, y, ch, Ink::Correct, Bg::None);
            } else {
                // Wrong character, or the word was abandoned early.
                buf.put(*x, y, ch, Ink::Wrong, Bg::None);
            }
        } else {
            buf.put(*x, y, ch, Ink::Untyped, Bg::None);
        }
        *x += 1;
    }

    // Overtyped characters beyond the target word.
    for j in tbytes.len()..ibytes.len() {
        buf.put(*x, y, ibytes[j] as char, Ink::Extra, Bg::None);
        *x += 1;
    }

    is_current && ibytes.len() >= tbytes.len()
}

// ---------------------------------------------------------------------------
// Results screen (modeled after monkeytype's results layout)
// ---------------------------------------------------------------------------
//
//   wpm               ┌ chart: wpm line, raw line, errors, axes, legend ┐
//   <big number>      │                                                   │
//   acc               │                                                   │
//   <big number>      └───────────────────────────────────────────────────┘
//
//   test type      raw       characters     consistency     time
//   time 30        80        168/7/2/0      82%             30.0s
//   english
//
//   [ tab next test ]   [ r repeat test ]   [ esc quit ]

fn draw_results(
    buf: &mut Buffer,
    test: &Test,
    text_size: usize,
    theme: &Theme,
    cols: usize,
    rows: usize,
) {
    let wpm = test.wpm().round().max(0.0) as i64;
    let acc = test.accuracy().round().clamp(0.0, 100.0) as i64;
    let raw = test.raw_wpm().round().max(0.0) as i64;
    let elapsed = test.elapsed;

    let max_w = cols.saturating_sub(4).clamp(40, 92);
    let start_x = center_x(cols, max_w);

    // Config bar at the top; results content is centered below it.
    let bar_rows = config_bar_rows(cols);
    draw_config_bar(
        buf,
        cols,
        0,
        test.mode,
        text_size,
        test.punctuation,
        test.numbers,
        theme.dither,
        &theme.name,
    );

    // Vertical layout: 13 rows main, 1 gap, 3 secondary, 1 gap, 1 buttons.
    let total_h = 19usize;
    let top = bar_rows as isize
        + 1
        + (rows.saturating_sub(bar_rows + 1 + total_h) / 2) as isize;
    let main_y = top;

    // ---- main stats (left column) ----------------------------------------
    let left_w = 15usize;
    let mut x = start_x;
    buf.text(&mut x, main_y, "wpm", Ink::Dim);
    draw_big_number_at(buf, start_x, main_y + 1, &wpm.to_string(), Ink::Accent);

    let mut x = start_x;
    buf.text(&mut x, main_y + 6, "acc", Ink::Dim);
    draw_big_number_at(
        buf,
        start_x,
        main_y + 7,
        &format!("{}%", acc),
        Ink::Accent,
    );

    // ---- chart (right column) --------------------------------------------
    let gap = 4usize;
    let chart_x = start_x + left_w as isize + gap as isize;
    let chart_w = max_w.saturating_sub(left_w + gap);
    let plot_h = if rows >= 26 { 9usize } else { 5usize };
    draw_chart(buf, chart_x, main_y, chart_w, plot_h, test);

    // ---- secondary stats --------------------------------------------------
    let sec_y = main_y + 14;
    let col_w = (max_w / 5).max(1);
    let stats = test.char_stats();
    let char_s = format!("{}/{}/{}/{}", stats[0], stats[1], stats[2], stats[3]);
    let cons_s = format!("{:.0}%", test.consistency());
    let raw_s = format!("{}", raw);
    let time_s = if elapsed >= 60.0 {
        format!("{:.0}m {:.0}s", (elapsed / 60.0).floor(), elapsed % 60.0)
    } else {
        format!("{:.1}s", elapsed)
    };
    let test_type = match test.mode {
        Mode::Time(limit) => format!("time {}", limit),
        Mode::Words(n) => format!("words {}", n),
    };

    let cols_data: [(&str, String, &str); 5] = [
        ("test type", test_type, "english"),
        ("raw", raw_s, ""),
        ("characters", char_s, ""),
        ("consistency", cons_s, ""),
        ("time", time_s, ""),
    ];
    for (i, (label, value, sub)) in cols_data.iter().enumerate() {
        let cx = start_x + (i * col_w) as isize;
        let mut tx = cx;
        buf.text(&mut tx, sec_y, label, Ink::Dim);
        let mut tx = cx;
        buf.text(&mut tx, sec_y + 1, value, Ink::Main);
        if !sub.is_empty() {
            let mut tx = cx;
            buf.text(&mut tx, sec_y + 2, sub, Ink::Dim);
        }
    }

    // ---- buttons ----------------------------------------------------------
    let btn_y = sec_y + 4;
    draw_buttons(buf, cols, btn_y);

    // Show the key hint under the buttons when there is room.
    let hint_y = rows.saturating_sub(2) as isize;
    if hint_y > btn_y + 1 {
        draw_hint(buf, cols, rows);
    }
}

fn draw_buttons(buf: &mut Buffer, cols: usize, y: isize) {
    let size_key = if cfg!(target_os = "macos") {
        "⌥↑↓"
    } else {
        "PgUp/Dn"
    };
    let mut buttons: Vec<(&str, &str)> = vec![("tab", "next test"), ("r", "repeat test")];
    if cols >= 88 {
        buttons.push(("←→", "mode"));
        buttons.push((size_key, "text"));
    }
    buttons.push(("esc", "quit"));
    let widths: Vec<usize> = buttons
        .iter()
        .map(|(k, l)| k.chars().count() + l.chars().count() + 6)
        .collect();
    let gap = 2usize;
    let total: usize = widths.iter().sum::<usize>() + gap * (buttons.len() - 1);
    let mut x = center_x(cols, total);
    for (i, (key, label)) in buttons.iter().enumerate() {
        let put = |buf: &mut Buffer, x: &mut isize, s: &str, ink: Ink| {
            for ch in s.chars() {
                buf.put(*x, y, ch, ink, Bg::Button);
                *x += 1;
            }
        };
        put(buf, &mut x, "  ", Ink::Label);
        put(buf, &mut x, key, Ink::Main);
        put(buf, &mut x, "  ", Ink::Label);
        put(buf, &mut x, label, Ink::Label);
        put(buf, &mut x, "  ", Ink::Label);
        if i + 1 < buttons.len() {
            x += gap as isize;
        }
    }
}

// ---------------------------------------------------------------------------
// Braille line chart
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Default)]
struct PlotCell {
    wpm: u8,
    raw: u8,
    error: bool,
}

struct Plot {
    w: usize,
    h: usize,
    cells: Vec<PlotCell>,
}

impl Plot {
    fn new(w: usize, h: usize) -> Self {
        Plot {
            w,
            h,
            cells: vec![PlotCell::default(); w.max(1) * h.max(1)],
        }
    }

    fn braille(&mut self, px: isize, py: isize, raw: bool) {
        if px < 0 || py < 0 {
            return;
        }
        let (px, py) = (px as usize, py as usize);
        let cx = px / 2;
        let cy = py / 4;
        if cx >= self.w || cy >= self.h {
            return;
        }
        let bit = match (px % 2, py % 4) {
            (0, 0) => 0x01,
            (1, 0) => 0x08,
            (0, 1) => 0x02,
            (1, 1) => 0x10,
            (0, 2) => 0x04,
            (1, 2) => 0x20,
            (0, 3) => 0x40,
            (1, 3) => 0x80,
            _ => 0,
        };
        let cell = &mut self.cells[cy * self.w + cx];
        if raw {
            cell.raw |= bit;
        } else {
            cell.wpm |= bit;
        }
    }

    fn error(&mut self, cx: isize, cy: isize) {
        if cx < 0 || cy < 0 {
            return;
        }
        let (cx, cy) = (cx as usize, cy as usize);
        if cx < self.w && cy < self.h {
            self.cells[cy * self.w + cx].error = true;
        }
    }
}

fn draw_line(plot: &mut Plot, x0: isize, y0: isize, x1: isize, y1: isize, raw: bool) {
    let dx = (x1 - x0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let dy = -(y1 - y0).abs();
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    let (mut x, mut y) = (x0, y0);
    loop {
        plot.braille(x, y, raw);
        if x == x1 && y == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
    }
}

fn braille_char(mask: u8) -> char {
    char::from_u32(0x2800 + mask as u32).unwrap_or(' ')
}

fn draw_chart(buf: &mut Buffer, x: isize, y: isize, w: usize, plot_h: usize, test: &Test) {
    if w < 14 || plot_h < 3 {
        return;
    }
    let samples = &test.samples;
    let t_max = test.elapsed.max(1e-3);

    // Y scale: round the maximum up to a multiple of 10 (at least 10).
    let mut max_v = 0.0f64;
    for s in samples {
        max_v = max_v.max(s.wpm).max(s.raw);
    }
    let y_max = ((max_v / 10.0).ceil() * 10.0).max(10.0);

    let label_w = 4usize;
    let axis_x = x + label_w as isize;
    let plot_x = axis_x + 1;
    let plot_w = w.saturating_sub(label_w + 1);
    if plot_w < 8 {
        return;
    }
    let pw = plot_w * 2;
    let ph = plot_h * 4;
    let mut plot = Plot::new(plot_w, plot_h);

    let map_x = |t: f64| -> isize {
        ((t / t_max).clamp(0.0, 1.0) * (pw.saturating_sub(1)) as f64).round() as isize
    };
    let map_y = |v: f64| -> isize {
        let f = (1.0 - (v / y_max).clamp(0.0, 1.0)) * (ph.saturating_sub(1)) as f64;
        f.round() as isize
    };

    // Series lines: raw (gray-blue) and wpm (amber).
    for raw in [true, false] {
        if samples.len() == 1 {
            let s = &samples[0];
            let v = if raw { s.raw } else { s.wpm };
            plot.braille(map_x(s.t), map_y(v), raw);
        } else {
            for pair in samples.windows(2) {
                let (a, b) = (&pair[0], &pair[1]);
                let (va, vb) = if raw {
                    (a.raw, b.raw)
                } else {
                    (a.wpm, b.wpm)
                };
                draw_line(&mut plot, map_x(a.t), map_y(va), map_x(b.t), map_y(vb), raw);
            }
        }
    }

    // Error markers along the bottom row.
    for s in samples {
        if s.errors > 0 {
            let cx = map_x(s.t) / 2;
            plot.error(cx, (plot_h - 1) as isize);
        }
    }

    // Y ticks and grid rows (0%, 25%, 50%, 75%, 100%).
    let tick_count = 5usize;
    let mut grid_rows = vec![false; plot_h];
    let mut ticks: Vec<(usize, f64)> = Vec::new();
    for i in 0..tick_count {
        let frac = i as f64 / (tick_count - 1) as f64;
        let v = y_max * frac;
        let py = ((1.0 - frac) * (ph.saturating_sub(1)) as f64).round() as usize;
        let row = (py / 4).min(plot_h - 1);
        if !grid_rows[row] {
            grid_rows[row] = true;
            ticks.push((row, v));
        }
    }

    for ry in 0..plot_h {
        let sy = y + ry as isize;
        if let Some(&(_, v)) = ticks.iter().find(|&&(r, _)| r == ry) {
            let label = format!("{:.0}", v);
            let mut lx = axis_x - label.chars().count() as isize;
            buf.text(&mut lx, sy, &label, Ink::Dim);
        }
        buf.put(
            axis_x,
            sy,
            if grid_rows[ry] { '┤' } else { '│' },
            Ink::Grid,
            Bg::None,
        );
        for cx in 0..plot_w {
            let cell = plot.cells[ry * plot_w + cx];
            let sx = plot_x + cx as isize;
            if cell.error {
                buf.put(sx, sy, '×', Ink::Wrong, Bg::None);
            } else if cell.wpm != 0 {
                buf.put(sx, sy, braille_char(cell.wpm), Ink::Accent, Bg::None);
            } else if cell.raw != 0 {
                buf.put(sx, sy, braille_char(cell.raw), Ink::Untyped, Bg::None);
            } else if grid_rows[ry] {
                buf.put(sx, sy, '┈', Ink::Grid, Bg::None);
            }
        }
    }

    // X axis line.
    let axis_y = y + plot_h as isize;
    buf.put(axis_x, axis_y, '└', Ink::Grid, Bg::None);
    for cx in 0..plot_w {
        buf.put(plot_x + cx as isize, axis_y, '─', Ink::Grid, Bg::None);
    }

    // X tick labels.
    let mut step = 1.0;
    for cand in [1.0, 2.0, 5.0, 10.0, 15.0, 20.0, 30.0, 60.0, 120.0, 300.0] {
        step = cand;
        if t_max / cand <= (plot_w as f64 / 8.0).max(2.0) {
            break;
        }
    }
    let mut x_ticks = Vec::new();
    let mut t = 0.0;
    while t <= t_max + 1e-6 {
        x_ticks.push(t);
        t += step;
    }
    if let Some(&last) = x_ticks.last() {
        if t_max - last > step * 0.35 {
            x_ticks.push(t_max);
        }
    }
    for tv in x_ticks {
        let label = if t_max >= 5.0 {
            format!("{:.0}", tv)
        } else {
            format!("{:.1}", tv)
        };
        let px = map_x(tv) / 2;
        let mut lx = plot_x + px - (label.chars().count() as isize - 1) / 2;
        let min_x = plot_x - 1;
        let max_x = plot_x + plot_w as isize - label.chars().count() as isize;
        lx = lx.clamp(min_x, max_x.max(min_x));
        buf.text(&mut lx, axis_y + 1, &label, Ink::Dim);
    }

    // Legend centered under the chart.
    let legend_y = axis_y + 3;
    let segs: [(&str, Ink); 6] = [
        ("━━ ", Ink::Accent),
        ("wpm   ", Ink::Dim),
        ("╌╌ ", Ink::Untyped),
        ("raw   ", Ink::Dim),
        ("× ", Ink::Wrong),
        ("errors", Ink::Dim),
    ];
    let total: usize = segs.iter().map(|(s, _)| s.chars().count()).sum();
    let mut lx = x + ((w.saturating_sub(total)) / 2) as isize;
    for (s, ink) in segs {
        buf.text(&mut lx, legend_y, s, ink);
    }
}

// ---------------------------------------------------------------------------
// Big block digits
// ---------------------------------------------------------------------------

fn digit_pattern(d: char) -> [&'static str; 5] {
    match d {
        '0' => ["###", "#.#", "#.#", "#.#", "###"],
        '1' => [".#.", "##.", ".#.", ".#.", "###"],
        '2' => ["###", "..#", "###", "#..", "###"],
        '3' => ["###", "..#", "###", "..#", "###"],
        '4' => ["#.#", "#.#", "###", "..#", "..#"],
        '5' => ["###", "#..", "###", "..#", "###"],
        '6' => ["###", "#..", "###", "#.#", "###"],
        '7' => ["###", "..#", "..#", "..#", "..#"],
        '8' => ["###", "#.#", "###", "#.#", "###"],
        '9' => ["###", "#.#", "###", "..#", "###"],
        '%' => ["#.#", "..#", ".#.", "#..", "#.#"],
        _ => ["...", "...", "...", "...", "..."],
    }
}

/// Draws a big block-digit string with its top-left corner at `(x, y)`.
fn draw_big_number_at(buf: &mut Buffer, x: isize, y: isize, digits: &str, ink: Ink) {
    let mut cx = x;
    for d in digits.chars() {
        let pat = digit_pattern(d);
        for (row, line) in pat.iter().enumerate() {
            let mut px = cx;
            for ch in line.chars() {
                if ch == '#' {
                    buf.put(px, y + row as isize, '█', ink, Bg::None);
                }
                px += 1;
            }
        }
        cx += 4;
    }
}
