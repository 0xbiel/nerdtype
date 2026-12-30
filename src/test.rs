//! Core typing-test state machine.

use std::time::Instant;

use crate::words::WordGen;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Time(u64),
    Words(usize),
}

pub const TIME_PRESETS: [u64; 4] = [15, 30, 60, 120];
pub const WORD_PRESETS: [usize; 4] = [10, 25, 50, 100];
pub const TEXT_SIZES: [usize; 3] = [1, 2, 3];
pub const MAX_TEXT_SIZE: usize = 3;

/// Time presets, including the active value if it is a custom CLI value.
pub fn time_options(active: Mode) -> Vec<u64> {
    let mut v = TIME_PRESETS.to_vec();
    if let Mode::Time(t) = active {
        if !v.contains(&t) {
            v.push(t);
            v.sort_unstable();
        }
    }
    v
}

/// Word-count presets, including the active value if it is a custom CLI value.
pub fn word_options(active: Mode) -> Vec<usize> {
    let mut v = WORD_PRESETS.to_vec();
    if let Mode::Words(n) = active {
        if !v.contains(&n) {
            v.push(n);
            v.sort_unstable();
        }
    }
    v
}

/// Every selectable mode, time presets first then word presets, for cycling.
pub fn all_modes(active: Mode) -> Vec<Mode> {
    let mut out: Vec<Mode> = time_options(active).into_iter().map(Mode::Time).collect();
    out.extend(word_options(active).into_iter().map(Mode::Words));
    out
}

/// One chart point, recorded once per second and again at the end of the test.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sample {
    /// Seconds since the test started.
    pub t: f64,
    pub wpm: f64,
    pub raw: f64,
    /// Incorrect keystrokes made since the previous sample.
    pub errors: u32,
}

pub struct Test {
    pub mode: Mode,
    pub words: Vec<String>,
    /// What the user has typed for each word so far.
    pub inputs: Vec<String>,
    /// Index of the word currently being typed.
    pub word_idx: usize,
    /// Raw keypress counts (characters + spaces; backspaces excluded) for accuracy.
    pub raw_total: u32,
    pub raw_correct: u32,
    /// Net correct characters currently on screen (used for WPM).
    pub correct_chars: u32,
    pub start: Option<Instant>,
    pub elapsed: f64,
    pub finished: bool,
    /// WPM/raw/error samples for the results chart and consistency stat.
    pub samples: Vec<Sample>,
    last_sample_sec: u64,
    last_sample_wrong: u32,
    pub punctuation: bool,
    pub numbers: bool,
    wordgen: WordGen,
}

impl Test {
    pub fn new(mode: Mode, punctuation: bool, numbers: bool) -> Self {
        let initial = match mode {
            Mode::Time(_) => 120,
            Mode::Words(n) => n,
        };
        let total = match mode {
            Mode::Words(n) => Some(n),
            Mode::Time(_) => None,
        };
        let mut wordgen = WordGen::new(punctuation, numbers, total);
        let mut words = Vec::with_capacity(initial);
        for _ in 0..initial {
            words.push(wordgen.next_word());
        }
        let inputs = vec![String::new(); words.len()];
        Test {
            mode,
            words,
            inputs,
            word_idx: 0,
            raw_total: 0,
            raw_correct: 0,
            correct_chars: 0,
            start: None,
            elapsed: 0.0,
            finished: false,
            samples: Vec::new(),
            last_sample_sec: 0,
            last_sample_wrong: 0,
            punctuation,
            numbers,
            wordgen,
        }
    }

    /// Creates a test that reuses an existing word list (for "repeat test").
    pub fn from_words(mode: Mode, words: Vec<String>, punctuation: bool, numbers: bool) -> Self {
        let inputs = vec![String::new(); words.len()];
        let total = match mode {
            Mode::Words(n) => Some(n),
            Mode::Time(_) => None,
        };
        let prev = words.last().cloned();
        let wordgen = WordGen::with_state(punctuation, numbers, total, prev, words.len());
        Test {
            mode,
            words,
            inputs,
            word_idx: 0,
            raw_total: 0,
            raw_correct: 0,
            correct_chars: 0,
            start: None,
            elapsed: 0.0,
            finished: false,
            samples: Vec::new(),
            last_sample_sec: 0,
            last_sample_wrong: 0,
            punctuation,
            numbers,
            wordgen,
        }
    }

    /// In time mode, keep a healthy buffer of upcoming words.
    fn ensure_words(&mut self) {
        if !matches!(self.mode, Mode::Time(_)) {
            return;
        }
        let need = self.word_idx + 80;
        while self.words.len() < need {
            let word = self.wordgen.next_word();
            self.words.push(word);
            self.inputs.push(String::new());
        }
    }

    pub fn wpm_at(&self, elapsed: f64) -> f64 {
        if elapsed <= 0.0 {
            return 0.0;
        }
        (self.correct_chars as f64 / 5.0) / (elapsed / 60.0)
    }

    pub fn wpm(&self) -> f64 {
        self.wpm_at(self.elapsed)
    }

    pub fn raw_wpm_at(&self, elapsed: f64) -> f64 {
        if elapsed <= 0.0 {
            return 0.0;
        }
        (self.raw_total as f64 / 5.0) / (elapsed / 60.0)
    }

    pub fn raw_wpm(&self) -> f64 {
        self.raw_wpm_at(self.elapsed)
    }

    /// Consistency of WPM over the test, using monkeytype's kogasa mapping of
    /// the coefficient of variation to 0..100.
    pub fn consistency(&self) -> f64 {
        if self.samples.len() < 2 {
            return 0.0;
        }
        let n = self.samples.len() as f64;
        let mean = self.samples.iter().map(|s| s.wpm).sum::<f64>() / n;
        if mean <= 0.0 {
            return 0.0;
        }
        let var = self
            .samples
            .iter()
            .map(|s| (s.wpm - mean).powi(2))
            .sum::<f64>()
            / n;
        let cov = var.sqrt() / mean;
        let c = 100.0 * (1.0 - (cov + cov.powi(3) / 3.0 + cov.powi(5) / 5.0).tanh());
        c.clamp(0.0, 100.0)
    }

    /// Monkeytype-style character breakdown: [correct, incorrect, extra, missed].
    pub fn char_stats(&self) -> [u32; 4] {
        let mut correct = 0u32;
        let mut incorrect = 0u32;
        let mut extra = 0u32;
        let mut missed = 0u32;
        let timed = matches!(self.mode, Mode::Time(_));
        let last = self.word_idx.min(self.words.len().saturating_sub(1));

        for wi in 0..=last {
            let target = self.words[wi].as_bytes();
            let input = self.inputs[wi].as_bytes();
            if input.is_empty() && wi == self.word_idx {
                continue;
            }
            let word_correct = input == target;
            let prefix_ok = target.starts_with(input);
            let credit_partial = timed && wi == self.word_idx;
            for i in 0..target.len().max(input.len()) {
                match (input.get(i), target.get(i)) {
                    (Some(a), Some(b)) if a == b => {
                        if word_correct || (credit_partial && prefix_ok) {
                            correct += 1;
                        }
                    }
                    (Some(_), Some(_)) => incorrect += 1,
                    (Some(_), None) => extra += 1,
                    (None, Some(_)) => {
                        if !credit_partial {
                            missed += 1;
                        }
                    }
                    (None, None) => {}
                }
            }
            if wi < self.word_idx {
                // The space that advanced past this word.
                if word_correct {
                    correct += 1;
                } else {
                    incorrect += 1;
                }
            }
        }
        [correct, incorrect, extra, missed]
    }

    fn push_sample(&mut self, elapsed: f64) {
        let wrong = self.raw_total.saturating_sub(self.raw_correct);
        let errors = wrong.saturating_sub(self.last_sample_wrong);
        self.last_sample_wrong = wrong;
        self.samples.push(Sample {
            t: elapsed,
            wpm: self.wpm_at(elapsed),
            raw: self.raw_wpm_at(elapsed),
            errors,
        });
    }

    pub fn accuracy(&self) -> f64 {
        if self.raw_total == 0 {
            100.0
        } else {
            100.0 * self.raw_correct as f64 / self.raw_total as f64
        }
    }

    /// Advance timers and finish the test if a time limit elapsed.
    pub fn tick(&mut self, now: Instant) {
        if self.finished {
            return;
        }
        let Some(start) = self.start else { return };
        let elapsed = now.duration_since(start).as_secs_f64();
        self.elapsed = elapsed;

        if let Mode::Time(limit) = self.mode {
            if elapsed >= limit as f64 {
                self.finish_inner(limit as f64);
                return;
            }
        }

        let sec = elapsed.floor() as u64;
        if sec > self.last_sample_sec && elapsed >= 1.0 {
            self.last_sample_sec = sec;
            self.push_sample(elapsed);
        }
    }

    fn finish_inner(&mut self, elapsed: f64) {
        if self.finished {
            return;
        }
        self.finished = true;
        self.elapsed = elapsed.max(0.01);
        self.push_sample(self.elapsed);
    }

    pub fn finish(&mut self, now: Instant) {
        if self.finished {
            return;
        }
        let elapsed = self
            .start
            .map(|s| now.duration_since(s).as_secs_f64())
            .unwrap_or(0.0);
        self.finish_inner(elapsed);
    }

    pub fn type_char(&mut self, c: char, now: Instant) {
        if self.finished {
            return;
        }
        if self.start.is_none() {
            self.start = Some(now);
        }
        self.ensure_words();
        let wi = self.word_idx;
        let target_len = self.words[wi].len();

        // Cap overtyping to a few extra characters.
        if self.inputs[wi].len() >= target_len + 5 {
            return;
        }

        self.inputs[wi].push(c);
        let idx = self.inputs[wi].len() - 1;
        self.raw_total += 1;
        let expected = self.words[wi].as_bytes().get(idx).copied();
        if expected == Some(c as u8) {
            self.raw_correct += 1;
            self.correct_chars += 1;
        }

        if let Mode::Words(total) = self.mode {
            if wi + 1 == total
                && self.inputs[wi].len() == target_len
                && self.inputs[wi] == self.words[wi]
            {
                self.finish(now);
            }
        }
    }

    pub fn space(&mut self, now: Instant) {
        if self.finished {
            return;
        }
        if self.start.is_none() {
            return;
        }
        let wi = self.word_idx;
        if self.inputs[wi].is_empty() {
            return;
        }

        // The space keystroke itself always matches the expected separator.
        self.raw_total += 1;
        self.raw_correct += 1;
        self.correct_chars += 1;

        let is_last = match self.mode {
            Mode::Words(total) => wi + 1 >= total,
            Mode::Time(_) => false,
        };
        if is_last {
            self.finish(now);
            return;
        }

        self.word_idx += 1;
        self.ensure_words();
    }

    pub fn backspace(&mut self) {
        if self.finished || self.start.is_none() {
            return;
        }
        let wi = self.word_idx;
        if let Some(c) = self.inputs[wi].pop() {
            let idx = self.inputs[wi].len();
            if self.words[wi].as_bytes().get(idx) == Some(&(c as u8)) {
                self.correct_chars = self.correct_chars.saturating_sub(1);
            }
            return;
        }

        // At the start of a word: step back into the previous word.
        if wi == 0 {
            return;
        }
        self.word_idx -= 1;
        let pwi = self.word_idx;

        // Remove the space that was counted when we advanced.
        self.correct_chars = self.correct_chars.saturating_sub(1);

        if let Some(c) = self.inputs[pwi].pop() {
            let idx = self.inputs[pwi].len();
            if self.words[pwi].as_bytes().get(idx) == Some(&(c as u8)) {
                self.correct_chars = self.correct_chars.saturating_sub(1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn fresh(mode: Mode) -> Test {
        let mut t = Test::new(mode, false, false);
        t.words = vec!["the".into(), "quick".into(), "fox".into()];
        t.inputs = vec![String::new(); t.words.len()];
        t
    }

    fn type_str(t: &mut Test, s: &str, now: Instant) {
        for c in s.chars() {
            if c == ' ' {
                t.space(now);
            } else {
                t.type_char(c, now);
            }
        }
    }

    #[test]
    fn words_mode_finishes_on_last_correct_char() {
        let now = Instant::now();
        let mut t = fresh(Mode::Words(3));
        type_str(&mut t, "the quick fox", now);
        assert!(t.finished);
        assert_eq!(t.word_idx, 2);
        assert_eq!(t.raw_total, 13);
        assert_eq!(t.raw_correct, 13);
        assert_eq!(t.correct_chars, 13);
        assert!((t.accuracy() - 100.0).abs() < 1e-9);
    }

    #[test]
    fn wrong_char_and_backspace() {
        let start = Instant::now();
        let mut t = fresh(Mode::Words(3));
        type_str(&mut t, "thx", start);
        assert_eq!(t.raw_total, 3);
        assert_eq!(t.raw_correct, 2);
        assert_eq!(t.correct_chars, 2);
        assert!((t.accuracy() - 200.0 / 3.0).abs() < 1e-9);

        t.backspace();
        assert_eq!(t.correct_chars, 2);
        type_str(&mut t, "e", start);
        assert_eq!(t.raw_total, 4);
        assert_eq!(t.raw_correct, 3);
        assert_eq!(t.correct_chars, 3);

        // 3 correct chars = 0.6 words over one minute.
        let w = t.wpm_at(60.0);
        assert!((w - 0.6).abs() < 1e-9, "wpm {w}");
    }

    #[test]
    fn backspace_into_previous_word() {
        let now = Instant::now();
        let mut t = fresh(Mode::Words(3));
        type_str(&mut t, "the ", now);
        assert_eq!(t.word_idx, 1);
        assert_eq!(t.correct_chars, 4);

        t.backspace();
        assert_eq!(t.word_idx, 0);
        assert_eq!(t.inputs[0], "th");
        assert_eq!(t.correct_chars, 2);
    }

    #[test]
    fn leading_space_ignored_and_timer_not_started() {
        let mut t = fresh(Mode::Words(3));
        t.space(Instant::now());
        assert_eq!(t.word_idx, 0);
        assert!(t.start.is_none());
        assert_eq!(t.raw_total, 0);
    }

    #[test]
    fn skipped_word_still_counts_space() {
        let now = Instant::now();
        let mut t = fresh(Mode::Words(3));
        type_str(&mut t, "txx ", now);
        assert_eq!(t.word_idx, 1);
        assert_eq!(t.raw_total, 4);
        assert_eq!(t.raw_correct, 2);
        assert_eq!(t.correct_chars, 2);
    }

    #[test]
    fn space_finishes_last_word_even_if_wrong() {
        let now = Instant::now();
        let mut t = fresh(Mode::Words(3));
        type_str(&mut t, "the quick foxx ", now);
        assert!(t.finished);
        assert_eq!(t.word_idx, 2);
    }

    #[test]
    fn time_mode_finishes_at_limit() {
        let start = Instant::now();
        let mut t = fresh(Mode::Time(2));
        t.type_char('t', start);
        t.tick(start + Duration::from_millis(1500));
        assert!(!t.finished);
        assert_eq!(t.samples.len(), 1);

        t.tick(start + Duration::from_millis(2000));
        assert!(t.finished);
        assert!((t.elapsed - 2.0).abs() < 1e-9);
        assert_eq!(t.samples.len(), 2);
    }

    #[test]
    fn char_stats_match_monkeytype_breakdown() {
        let now = Instant::now();
        let mut t = fresh(Mode::Words(3));
        type_str(&mut t, "the quixx fox", now);
        assert!(t.finished);
        // "the " (4 correct), "quixx " (2 incorrect chars + wrong-word space),
        // "fox" (3 correct).
        assert_eq!(t.char_stats(), [7, 3, 0, 0]);
    }

    #[test]
    fn consistency_is_100_for_steady_wpm() {
        let mut t = fresh(Mode::Words(3));
        t.samples = vec![
            Sample {
                t: 1.0,
                wpm: 60.0,
                raw: 60.0,
                errors: 0,
            },
            Sample {
                t: 2.0,
                wpm: 60.0,
                raw: 60.0,
                errors: 0,
            },
            Sample {
                t: 3.0,
                wpm: 60.0,
                raw: 60.0,
                errors: 0,
            },
        ];
        assert!((t.consistency() - 100.0).abs() < 1e-9);
        t.samples.clear();
        assert_eq_f64(t.consistency(), 0.0);
    }

    fn assert_eq_f64(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} != {b}");
    }

    #[test]
    fn from_words_repeats_the_same_word_set() {
        let words = vec!["alpha".to_string(), "beta".to_string()];
        let mut t = Test::from_words(Mode::Words(2), words.clone(), false, false);
        assert_eq!(t.words, words);
        assert_eq!(t.word_idx, 0);
        assert!(t.inputs.iter().all(|s| s.is_empty()));
        t.type_char('a', Instant::now());
        assert_eq!(t.inputs[0], "a");
    }

    #[test]
    fn time_mode_grows_word_list() {
        let now = Instant::now();
        let mut t = Test::new(Mode::Time(30), false, false);
        let initial = t.words.len();
        for _ in 0..200 {
            t.type_char('a', now);
            t.space(now);
        }
        assert!(t.words.len() > initial);
        assert_eq!(t.words.len(), t.inputs.len());
        assert!(t.word_idx >= 200);
    }
}
