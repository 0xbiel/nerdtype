//! Themes: colors for the background, dither glow, text, caret, UI, etc.

use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    /// Parses `#rrggbb`, `rrggbb`, or `#rgb`.
    pub fn parse(s: &str) -> Option<Self> {
        let s = s.trim().trim_start_matches('#');
        if s.len() == 6 {
            let r = u8::from_str_radix(&s[0..2], 16).ok()?;
            let g = u8::from_str_radix(&s[2..4], 16).ok()?;
            let b = u8::from_str_radix(&s[4..6], 16).ok()?;
            Some(Rgb(r, g, b))
        } else if s.len() == 3 {
            let r = u8::from_str_radix(&s[0..1], 16).ok()? * 17;
            let g = u8::from_str_radix(&s[1..2], 16).ok()? * 17;
            let b = u8::from_str_radix(&s[2..3], 16).ok()? * 17;
            Some(Rgb(r, g, b))
        } else {
            None
        }
    }

    pub fn lerp(self, other: Rgb, t: f32) -> Rgb {
        let t = t.clamp(0.0, 1.0);
        let f = |a: u8, b: u8| -> u8 {
            (a as f32 + (b as f32 - a as f32) * t)
                .round()
                .clamp(0.0, 255.0) as u8
        };
        Rgb(f(self.0, other.0), f(self.1, other.1), f(self.2, other.2))
    }

    pub fn fg_esc(self) -> String {
        format!("\x1b[38;2;{};{};{}m", self.0, self.1, self.2)
    }

    pub fn bg_esc(self) -> String {
        format!("\x1b[48;2;{};{};{}m", self.0, self.1, self.2)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Theme {
    pub name: String,
    /// Solid background color.
    pub bg: Rgb,
    /// Brightest color of the dithered corner glow.
    pub glow: Rgb,
    /// Whether the animated dither background is enabled.
    pub dither: bool,
    /// Untyped words.
    pub text: Rgb,
    /// Correctly typed characters.
    pub correct: Rgb,
    /// Wrong characters.
    pub error: Rgb,
    /// Overtyped extra characters.
    pub extra: Rgb,
    /// Muted UI labels.
    pub dim: Rgb,
    /// Brighter UI labels.
    pub label: Rgb,
    /// Main accent: numbers, big stats, chart line, keys.
    pub main: Rgb,
    /// Caret highlight background.
    pub caret_bg: Rgb,
    /// Text drawn on top of the caret background.
    pub caret_fg: Rgb,
    /// Results button background.
    pub button_bg: Rgb,
    /// Background of active config items.
    pub active_bg: Rgb,
    /// Chart grid / axis color.
    pub grid: Rgb,
}

impl Default for Theme {
    fn default() -> Self {
        Self::cobalt()
    }
}

impl Theme {
    pub fn cobalt() -> Self {
        Theme {
            name: "cobalt".into(),
            bg: Rgb(10, 11, 14),
            glow: Rgb(48, 100, 232),
            dither: true,
            text: Rgb(158, 170, 198),
            correct: Rgb(238, 243, 252),
            error: Rgb(255, 92, 106),
            extra: Rgb(198, 66, 86),
            dim: Rgb(122, 136, 164),
            label: Rgb(206, 215, 232),
            main: Rgb(255, 204, 102),
            caret_bg: Rgb(255, 204, 102),
            caret_fg: Rgb(10, 14, 24),
            button_bg: Rgb(28, 32, 42),
            active_bg: Rgb(60, 48, 20),
            grid: Rgb(56, 64, 82),
        }
    }

    pub fn mono() -> Self {
        Theme {
            name: "mono".into(),
            bg: Rgb(11, 11, 13),
            glow: Rgb(74, 79, 90),
            dither: true,
            text: Rgb(168, 168, 176),
            correct: Rgb(242, 242, 244),
            error: Rgb(255, 92, 106),
            extra: Rgb(198, 66, 86),
            dim: Rgb(122, 124, 132),
            label: Rgb(208, 210, 216),
            main: Rgb(230, 230, 234),
            caret_bg: Rgb(230, 230, 234),
            caret_fg: Rgb(16, 16, 18),
            button_bg: Rgb(30, 31, 35),
            active_bg: Rgb(58, 60, 66),
            grid: Rgb(56, 58, 64),
        }
    }

    pub fn amber() -> Self {
        Theme {
            name: "amber".into(),
            bg: Rgb(13, 10, 6),
            glow: Rgb(255, 157, 46),
            dither: true,
            text: Rgb(217, 199, 168),
            correct: Rgb(255, 243, 220),
            error: Rgb(255, 92, 106),
            extra: Rgb(198, 66, 86),
            dim: Rgb(160, 140, 111),
            label: Rgb(240, 224, 196),
            main: Rgb(255, 184, 77),
            caret_bg: Rgb(255, 184, 77),
            caret_fg: Rgb(26, 18, 6),
            button_bg: Rgb(42, 33, 24),
            active_bg: Rgb(74, 53, 24),
            grid: Rgb(74, 61, 44),
        }
    }

    pub fn matrix() -> Self {
        Theme {
            name: "matrix".into(),
            bg: Rgb(5, 8, 7),
            glow: Rgb(24, 201, 100),
            dither: true,
            text: Rgb(127, 191, 149),
            correct: Rgb(216, 255, 232),
            error: Rgb(255, 92, 106),
            extra: Rgb(198, 66, 86),
            dim: Rgb(92, 138, 108),
            label: Rgb(184, 232, 200),
            main: Rgb(61, 255, 138),
            caret_bg: Rgb(61, 255, 138),
            caret_fg: Rgb(4, 20, 10),
            button_bg: Rgb(16, 36, 26),
            active_bg: Rgb(20, 58, 36),
            grid: Rgb(31, 58, 43),
        }
    }

    pub fn sakura() -> Self {
        Theme {
            name: "sakura".into(),
            bg: Rgb(12, 9, 16),
            glow: Rgb(214, 77, 255),
            dither: true,
            text: Rgb(201, 168, 201),
            correct: Rgb(255, 240, 251),
            error: Rgb(255, 92, 106),
            extra: Rgb(198, 66, 86),
            dim: Rgb(154, 122, 154),
            label: Rgb(236, 212, 236),
            main: Rgb(255, 122, 217),
            caret_bg: Rgb(255, 122, 217),
            caret_fg: Rgb(22, 10, 20),
            button_bg: Rgb(36, 26, 44),
            active_bg: Rgb(62, 34, 68),
            grid: Rgb(58, 44, 68),
        }
    }

    pub fn gruvbox() -> Self {
        Theme {
            name: "gruvbox".into(),
            bg: Rgb(29, 32, 33),
            glow: Rgb(69, 133, 136),
            dither: true,
            text: Rgb(168, 153, 132),
            correct: Rgb(235, 219, 178),
            error: Rgb(251, 73, 52),
            extra: Rgb(204, 36, 29),
            dim: Rgb(146, 131, 116),
            label: Rgb(213, 196, 161),
            main: Rgb(250, 189, 47),
            caret_bg: Rgb(250, 189, 47),
            caret_fg: Rgb(29, 32, 33),
            button_bg: Rgb(40, 40, 40),
            active_bg: Rgb(60, 56, 54),
            grid: Rgb(60, 56, 54),
        }
    }

    /// Parses a `key = value` theme file. Missing keys keep cobalt defaults.
    pub fn from_str(text: &str, default_name: &str) -> Result<Theme, String> {
        let mut theme = Theme {
            name: default_name.to_string(),
            ..Theme::cobalt()
        };
        let mut caret_set = false;
        for (idx, raw) in text.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
                continue;
            }
            let (key, value) = line
                .split_once('=')
                .ok_or_else(|| format!("line {}: expected key = value", idx + 1))?;
            let key = key.trim().to_ascii_lowercase();
            let value = value.trim().trim_matches('"').trim_matches('\'');
            let color = |v: &str| -> Result<Rgb, String> {
                Rgb::parse(v).ok_or_else(|| {
                    format!("line {}: invalid color '{v}' (expected #rrggbb)", idx + 1)
                })
            };
            match key.as_str() {
                "name" => theme.name = value.to_string(),
                "bg" | "background" => theme.bg = color(value)?,
                "glow" | "dither_color" => theme.glow = color(value)?,
                "dither" => {
                    theme.dither = match value.to_ascii_lowercase().as_str() {
                        "true" | "on" | "yes" | "1" => true,
                        "false" | "off" | "no" | "0" => false,
                        _ => {
                            return Err(format!(
                                "line {}: invalid boolean '{value}' (use true/false)",
                                idx + 1
                            ));
                        }
                    };
                }
                "text" | "untyped" => theme.text = color(value)?,
                "correct" | "typed" => theme.correct = color(value)?,
                "error" | "wrong" | "incorrect" => theme.error = color(value)?,
                "extra" => theme.extra = color(value)?,
                "dim" | "muted" => theme.dim = color(value)?,
                "label" => theme.label = color(value)?,
                "main" | "accent" => theme.main = color(value)?,
                "caret_bg" => {
                    theme.caret_bg = color(value)?;
                    caret_set = true;
                }
                "caret_fg" => theme.caret_fg = color(value)?,
                "button_bg" => theme.button_bg = color(value)?,
                "active_bg" => theme.active_bg = color(value)?,
                "grid" => theme.grid = color(value)?,
                _ => return Err(format!("line {}: unknown key '{key}'", idx + 1)),
            }
        }
        if !caret_set {
            theme.caret_bg = theme.main;
        }
        Ok(theme)
    }

    pub fn load(path: &Path) -> Result<Theme, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("cannot read theme '{}': {e}", path.display()))?;
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("custom");
        Self::from_str(&text, stem)
    }
}

pub fn presets() -> Vec<Theme> {
    vec![
        Theme::cobalt(),
        Theme::mono(),
        Theme::amber(),
        Theme::matrix(),
        Theme::sakura(),
        Theme::gruvbox(),
    ]
}

pub fn preset_names() -> Vec<String> {
    presets().into_iter().map(|t| t.name).collect()
}

pub fn preset_by_name(name: &str) -> Option<(usize, Theme)> {
    presets()
        .into_iter()
        .enumerate()
        .find(|(_, t)| t.name.eq_ignore_ascii_case(name))
}

/// Default theme file location: `$XDG_CONFIG_HOME/nerdtype/theme.conf` or
/// `~/.config/nerdtype/theme.conf`.
pub fn default_theme_path() -> Option<PathBuf> {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            return Some(PathBuf::from(xdg).join("nerdtype").join("theme.conf"));
        }
    }
    let home = std::env::var("HOME").ok()?;
    Some(
        PathBuf::from(home)
            .join(".config")
            .join("nerdtype")
            .join("theme.conf"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_colors() {
        assert_eq!(Rgb::parse("#ffcc66"), Some(Rgb(255, 204, 102)));
        assert_eq!(Rgb::parse("3064e8"), Some(Rgb(48, 100, 232)));
        assert_eq!(Rgb::parse("#abc"), Some(Rgb(170, 187, 204)));
        assert_eq!(Rgb::parse("#12345"), None);
        assert_eq!(Rgb::parse("nope"), None);
    }

    #[test]
    fn parses_theme_text() {
        let t = Theme::from_str(
            "# comment\nname = mine\nbg = #112233\nglow = #445566\ndither = false\nmain = #abcdef\nerror = #010203\n",
            "fallback",
        )
        .unwrap();
        assert_eq!(t.name, "mine");
        assert_eq!(t.bg, Rgb(0x11, 0x22, 0x33));
        assert_eq!(t.glow, Rgb(0x44, 0x55, 0x66));
        assert!(!t.dither);
        assert_eq!(t.main, Rgb(0xab, 0xcd, 0xef));
        assert_eq!(t.caret_bg, t.main, "caret_bg follows main if unspecified");
        assert_eq!(t.error, Rgb(1, 2, 3));
    }

    #[test]
    fn rejects_bad_theme_lines() {
        assert!(Theme::from_str("bg = nope", "x").is_err());
        assert!(Theme::from_str("dither = maybe", "x").is_err());
        assert!(Theme::from_str("bogus = #000000", "x").is_err());
        assert!(Theme::from_str("no equals", "x").is_err());
    }

    #[test]
    fn presets_are_distinct_and_named() {
        let names = preset_names();
        assert_eq!(names, vec!["cobalt", "mono", "amber", "matrix", "sakura", "gruvbox"]);
        assert!(preset_by_name("amber").is_some());
        assert!(preset_by_name("nope").is_none());
    }
}
