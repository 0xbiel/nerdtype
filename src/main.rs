mod font;
mod render;
mod term;
mod test;
mod theme;
mod words;

use std::io::{self, Write};
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use test::{Mode, Test};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    None,
    Quit,
    Restart,
    Repeat,
    /// Cycle through mode presets: -1 = previous, +1 = next.
    Step(i32),
    /// Switch mode category: true = time, false = words.
    Category(bool),
    /// Change the typing text size: +1 bigger, -1 smaller.
    TextSize(i32),
    TogglePunctuation,
    ToggleNumbers,
    ToggleDither,
    CycleTheme,
}

/// Remembers the active mode, the last value used in each category, the
/// typing text size, the punctuation/numbers toggles, and the active theme.
struct AppConfig {
    mode: Mode,
    last_time: u64,
    last_words: usize,
    text_size: usize,
    punctuation: bool,
    numbers: bool,
    theme: theme::Theme,
    preset_idx: Option<usize>,
}

impl AppConfig {
    fn new(
        mode: Mode,
        text_size: usize,
        punctuation: bool,
        numbers: bool,
        theme: theme::Theme,
        preset_idx: Option<usize>,
    ) -> Self {
        let (last_time, last_words) = match mode {
            Mode::Time(t) => (t, 25),
            Mode::Words(w) => (30, w),
        };
        AppConfig {
            mode,
            last_time,
            last_words,
            text_size: text_size.clamp(1, test::MAX_TEXT_SIZE),
            punctuation,
            numbers,
            theme,
            preset_idx,
        }
    }

    fn toggle_dither(&mut self) {
        self.theme.dither = !self.theme.dither;
    }

    fn cycle_theme(&mut self) {
        let list = theme::presets();
        if list.is_empty() {
            return;
        }
        let next = match self.preset_idx {
            Some(i) => (i + 1) % list.len(),
            None => 0,
        };
        let keep_dither = self.theme.dither;
        let mut t = list[next].clone();
        t.dither = keep_dither;
        self.theme = t;
        self.preset_idx = Some(next);
    }

    fn fresh_test(&self) -> Test {
        Test::new(self.mode, self.punctuation, self.numbers)
    }

    fn set(&mut self, mode: Mode) {
        self.mode = mode;
        match mode {
            Mode::Time(t) => self.last_time = t,
            Mode::Words(w) => self.last_words = w,
        }
    }

    fn step(&mut self, dir: i32) {
        let modes = test::all_modes(self.mode);
        if modes.is_empty() {
            return;
        }
        let idx = modes.iter().position(|&m| m == self.mode).unwrap_or(0) as i32;
        let n = modes.len() as i32;
        let next = modes[((idx + dir).rem_euclid(n)) as usize];
        self.set(next);
    }

    fn switch_category(&mut self, to_time: bool) {
        let next = if to_time {
            Mode::Time(self.last_time)
        } else {
            Mode::Words(self.last_words)
        };
        self.set(next);
    }
}

struct Init {
    mode: Mode,
    text_size: usize,
    punctuation: bool,
    numbers: bool,
    theme: theme::Theme,
    preset_idx: Option<usize>,
}

fn main() {
    let init = match parse_args() {
        Ok(m) => m,
        Err(msg) => {
            eprintln!("nerdtype: {msg}");
            eprintln!("Try 'nerdtype --help'.");
            std::process::exit(2);
        }
    };

    if let Err(e) = run(init) {
        eprintln!("nerdtype: {e}");
        std::process::exit(1);
    }
}

fn parse_args() -> Result<Init, String> {
    let mut args = std::env::args().skip(1);
    let mut mode = Mode::Time(30);
    let mut text_size = 1usize;
    let mut punctuation = false;
    let mut numbers = false;
    let mut no_dither = false;
    let mut theme_path: Option<String> = None;
    let mut preset_name: Option<String> = None;

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                print_help();
                std::process::exit(0);
            }
            "-V" | "--version" => {
                println!("nerdtype {}", env!("CARGO_PKG_VERSION"));
                std::process::exit(0);
            }
            "--list-themes" => {
                println!("{}", theme::preset_names().join("\n"));
                std::process::exit(0);
            }
            "-t" | "--time" => {
                let v = args.next().ok_or("--time needs a value")?;
                let secs: u64 = v
                    .parse()
                    .map_err(|_| format!("invalid --time value: {v}"))?;
                if secs == 0 || secs > 3600 {
                    return Err("--time must be between 1 and 3600 seconds".into());
                }
                mode = Mode::Time(secs);
            }
            "-w" | "--words" => {
                let v = args.next().ok_or("--words needs a value")?;
                let count: usize = v
                    .parse()
                    .map_err(|_| format!("invalid --words value: {v}"))?;
                if count == 0 || count > 1000 {
                    return Err("--words must be between 1 and 1000".into());
                }
                mode = Mode::Words(count);
            }
            "-s" | "--size" | "--text-size" => {
                let v = args.next().ok_or("--text-size needs a value")?;
                let size: usize = v
                    .parse()
                    .map_err(|_| format!("invalid --text-size value: {v}"))?;
                if !test::TEXT_SIZES.contains(&size) {
                    return Err(format!(
                        "--text-size must be between 1 and {}",
                        test::MAX_TEXT_SIZE
                    ));
                }
                text_size = size;
            }
            "-p" | "--punctuation" => punctuation = true,
            "-n" | "--numbers" => numbers = true,
            "--no-dither" => no_dither = true,
            "--theme" => {
                theme_path = Some(args.next().ok_or("--theme needs a path")?);
            }
            "--preset" => {
                preset_name = Some(args.next().ok_or("--preset needs a name")?);
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }

    let (mut theme, preset_idx) = if let Some(path) = theme_path {
        (theme::Theme::load(std::path::Path::new(&path))?, None)
    } else if let Some(name) = preset_name {
        let (idx, t) = theme::preset_by_name(&name).ok_or_else(|| {
            format!(
                "unknown theme preset '{name}' (available: {})",
                theme::preset_names().join(", ")
            )
        })?;
        (t, Some(idx))
    } else if let Some(path) = theme::default_theme_path() {
        if path.exists() {
            (theme::Theme::load(&path)?, None)
        } else {
            (theme::Theme::cobalt(), Some(0))
        }
    } else {
        (theme::Theme::cobalt(), Some(0))
    };
    if no_dither {
        theme.dither = false;
    }

    Ok(Init {
        mode,
        text_size,
        punctuation,
        numbers,
        theme,
        preset_idx,
    })
}

fn print_help() {
    println!(
        "\
nerdtype — a monkeytype-style typing test in your terminal,
with an animated ordered-dither background.

USAGE:
    nerdtype [OPTIONS]

OPTIONS:
    -t, --time <SECONDS>    timed test (default: 30, max 3600)
    -w, --words <COUNT>     fixed word-count test (max 1000)
    -s, --text-size <1-3>   typing text size (default: 1; sizes 2-3 use the
                            built-in pixel font, works in any terminal)
    -p, --punctuation       start with punctuation enabled
    -n, --numbers           start with numbers enabled
    --theme <PATH>          load a custom theme file (key = #rrggbb)
    --preset <NAME>         start with a built-in theme:
                            cobalt, mono, amber, matrix, sakura, gruvbox
    --list-themes           list built-in theme presets
    --no-dither             start with the animated dither background off
    -h, --help              print this help
    -V, --version           print version

KEYS:
    type                    start typing — the timer starts on the first key
    backspace               delete a character (at word start: previous word)
    space                   move to the next word
    tab                     restart with fresh words (next test)
    r                       repeat the same word set (on the results screen)
    ← / →                   previous / next mode preset
                            (time 15/30/60/120s, words 10/25/50/100)
    ↑ / ↓                   switch between time and words mode
    ⌥↑ / ⌥↓ (or PgUp/PgDn)  make the typing text bigger / smaller (1-3)
    ctrl+p                  toggle punctuation
    ctrl+n                  toggle numbers
    ctrl+d                  toggle the dither background
    ctrl+t                  cycle built-in themes
    esc / ctrl+c            quit

EXAMPLES:
    nerdtype                 30 second timed test
    nerdtype --time 60       60 second timed test
    nerdtype --words 25      25 word test"
    );
}

fn handle_key(key: KeyEvent, test: &mut Test, now: Instant) -> Action {
    if key.kind == KeyEventKind::Release {
        return Action::None;
    }
    match (key.code, key.modifiers) {
        (KeyCode::Char('c'), m) if m.contains(KeyModifiers::CONTROL) => Action::Quit,
        (KeyCode::Char('p'), m) if m.contains(KeyModifiers::CONTROL) => Action::TogglePunctuation,
        (KeyCode::Char('n'), m) if m.contains(KeyModifiers::CONTROL) => Action::ToggleNumbers,
        (KeyCode::Char('d'), m) if m.contains(KeyModifiers::CONTROL) => Action::ToggleDither,
        (KeyCode::Char('t'), m) if m.contains(KeyModifiers::CONTROL) => Action::CycleTheme,
        (KeyCode::Esc, _) => Action::Quit,
        (KeyCode::Tab, _) => Action::Restart,
        (KeyCode::Left, _) => Action::Step(-1),
        (KeyCode::Right, _) => Action::Step(1),
        (KeyCode::Up, m) if m.contains(KeyModifiers::ALT) => Action::TextSize(1),
        (KeyCode::Down, m) if m.contains(KeyModifiers::ALT) => Action::TextSize(-1),
        (KeyCode::Up, _) => Action::Category(true),
        (KeyCode::Down, _) => Action::Category(false),
        (KeyCode::PageUp, _) => Action::TextSize(1),
        (KeyCode::PageDown, _) => Action::TextSize(-1),
        (KeyCode::Char('r'), m)
            if test.finished
                && !m.contains(KeyModifiers::CONTROL)
                && !m.contains(KeyModifiers::ALT) =>
        {
            Action::Repeat
        }
        (KeyCode::Backspace, _) => {
            test.backspace();
            Action::None
        }
        (KeyCode::Char(' '), _) => {
            test.space(now);
            Action::None
        }
        (KeyCode::Char(c), m)
            if !m.contains(KeyModifiers::CONTROL) && !m.contains(KeyModifiers::ALT) =>
        {
            if c.is_ascii_graphic() {
                test.type_char(c, now);
            }
            Action::None
        }
        _ => Action::None,
    }
}

fn run(init: Init) -> io::Result<()> {
    let mut term = term::RawTerm::enter()?;

    let (cols0, rows0) = term::size();
    let mut buf = render::Buffer::new(cols0, rows0);
    let mut out = String::with_capacity(cols0 * rows0 * 28 + 4096);
    let mut cfg = AppConfig::new(
        init.mode,
        init.text_size,
        init.punctuation,
        init.numbers,
        init.theme,
        init.preset_idx,
    );
    let mut test = cfg.fresh_test();
    let app_start = Instant::now();
    let frame_dur = Duration::from_millis(50);
    let mut last_frame = Instant::now() - frame_dur;
    let mut stdout = io::stdout();

    loop {
        let deadline = last_frame + frame_dur;
        let timeout = deadline.saturating_duration_since(Instant::now());
        let mut action = Action::None;

        if event::poll(timeout)? {
            loop {
                match event::read()? {
                    Event::Key(k) => {
                        let a = handle_key(k, &mut test, Instant::now());
                        if a != Action::None {
                            action = a;
                        }
                    }
                    Event::Resize(_, _) => {}
                    _ => {}
                }
                if action != Action::None {
                    break;
                }
                if !event::poll(Duration::ZERO)? {
                    break;
                }
            }
        }

        match action {
            Action::Quit => break,
            Action::Restart => test = cfg.fresh_test(),
            Action::Repeat => {
                let words = test.words.clone();
                test = Test::from_words(cfg.mode, words, cfg.punctuation, cfg.numbers);
            }
            Action::Step(dir) => {
                cfg.step(dir);
                test = cfg.fresh_test();
            }
            Action::Category(to_time) => {
                let before = cfg.mode;
                cfg.switch_category(to_time);
                if cfg.mode != before {
                    test = cfg.fresh_test();
                }
            }
            Action::TextSize(delta) => {
                let next = (cfg.text_size as i32 + delta)
                    .clamp(1, test::MAX_TEXT_SIZE as i32)
                    as usize;
                cfg.text_size = next;
            }
            Action::TogglePunctuation => {
                cfg.punctuation = !cfg.punctuation;
                test = cfg.fresh_test();
            }
            Action::ToggleNumbers => {
                cfg.numbers = !cfg.numbers;
                test = cfg.fresh_test();
            }
            Action::ToggleDither => cfg.toggle_dither(),
            Action::CycleTheme => cfg.cycle_theme(),
            Action::None => {}
        }

        test.tick(Instant::now());

        let (cols, rows) = term::size();
        if cols != buf.cols || rows != buf.rows {
            buf = render::Buffer::new(cols, rows);
            out = String::with_capacity(cols * rows * 28 + 4096);
        }
        render::compose(&mut buf, &test, cfg.text_size, &cfg.theme, cols, rows);
        render::render_frame(&buf, app_start.elapsed().as_secs_f32(), &cfg.theme, &mut out);
        stdout.write_all(out.as_bytes())?;
        stdout.flush()?;
        last_frame = Instant::now();
    }

    term.restore();
    Ok(())
}
