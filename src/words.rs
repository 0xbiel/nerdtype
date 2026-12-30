//! Word list and a tiny xorshift RNG so the crate stays dependency-free.

pub struct Rng(u64);

impl Rng {
    pub fn new() -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9e37_79b9_7f4a_7c15);
        let pid = std::process::id() as u64;
        let mut s = nanos ^ pid.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x2545_f491_4f6c_dd1d;
        if s == 0 {
            s = 1;
        }
        Rng(s)
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    pub fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n.max(1) as u64) as usize
    }

    pub fn word(&mut self) -> &'static str {
        WORDS[self.below(WORDS.len())]
    }
}

pub const WORDS: &[&str] = &[
    "the", "be", "of", "and", "a", "to", "in", "he", "have", "it", "that", "for", "they", "with",
    "as", "not", "on", "she", "at", "by", "this", "we", "you", "do", "but", "from", "or", "which",
    "one", "would", "all", "will", "there", "say", "who", "make", "when", "can", "more", "if", "no",
    "man", "out", "other", "so", "what", "time", "up", "go", "about", "than", "into", "could",
    "state", "only", "new", "year", "some", "take", "come", "these", "know", "see", "use", "get",
    "like", "then", "first", "any", "work", "now", "may", "such", "give", "over", "think", "most",
    "even", "find", "day", "also", "after", "way", "many", "must", "look", "before", "great",
    "back", "through", "long", "where", "much", "should", "well", "people", "down", "own", "just",
    "because", "good", "each", "those", "feel", "seem", "how", "high", "too", "place", "little",
    "world", "very", "still", "nation", "hand", "old", "life", "tell", "write", "become", "here",
    "show", "house", "both", "between", "need", "mean", "call", "develop", "under", "last", "right",
    "move", "thing", "general", "school", "never", "same", "another", "begin", "while", "number",
    "part", "turn", "real", "leave", "might", "want", "point", "form", "off", "child", "few",
    "small", "since", "against", "ask", "late", "home", "interest", "large", "person", "end",
    "open", "public", "follow", "during", "present", "without", "again", "hold", "govern", "around",
    "possible", "head", "consider", "word", "program", "problem", "however", "lead", "system",
    "set", "order", "eye", "plan", "run", "keep", "face", "fact", "group", "play", "stand",
    "increase", "early", "course", "change", "help", "line", "city", "put", "close", "case",
    "force", "meet", "once", "water", "upon", "war", "build", "hear", "light", "unite", "live",
    "every", "country", "bring", "center", "let", "side", "try", "provide", "continue", "name",
    "certain", "power", "pay", "result", "question", "study", "woman", "member", "until", "far",
    "night", "always", "service", "away", "report", "something", "company", "week", "church",
    "toward", "start", "social", "room", "figure", "nature", "though", "young", "less", "enough",
    "almost", "read", "include", "president", "nothing", "yet", "better", "big", "boy", "cost",
    "business", "value", "second", "why", "clear", "expect", "family", "complete", "act", "sense",
    "mind", "experience", "art", "next", "near", "direct", "car", "law", "industry", "important",
    "girl", "god", "several", "matter", "usual", "rather", "per", "often", "kind", "among", "white",
    "reason", "action", "return", "foot", "care", "simple", "within", "love", "human", "along",
    "appear", "doctor", "believe", "speak", "active", "student", "month", "drive", "concern",
    "best", "door", "hope", "example", "inform", "body", "ever", "least", "probable", "understand",
    "reach", "effect", "different", "idea", "whole", "control", "condition", "field", "pass",
    "fall", "note", "special", "talk", "particular", "today", "measure", "walk", "teach", "low",
    "hour", "type", "carry", "rate", "remain", "full", "street", "easy", "although", "record",
    "sit", "determine", "level", "local", "sure", "receive", "thus", "moment", "spirit", "train",
    "college", "religion", "perhaps", "music", "grow", "free", "cause", "serve", "age", "book",
    "board", "recent", "sound", "office", "cut", "step", "class", "true", "history", "position",
    "above", "strong", "friend", "necessary", "add", "court", "deal", "tax", "support", "party",
    "whether", "either", "land", "material", "happen", "education", "death", "agree", "arm",
    "mother", "across", "quite", "anything", "town", "past", "view", "society", "manage", "answer",
    "break", "organize", "half", "fire", "lose", "money", "stop", "actual", "already", "effort",
    "wait", "department", "able", "political", "learn", "voice", "air", "together", "shall",
    "cover", "common", "subject", "draw", "short", "wife", "treat", "limit", "road", "letter",
    "color", "behind", "produce", "send", "term", "total", "university", "rise", "century",
    "success", "minute", "remember", "purpose", "test", "fight", "watch", "situation", "south",
    "ago", "difference", "stage", "father", "table", "rest", "bear", "entire", "market", "prepare",
    "explain", "offer", "plant", "charge", "ground", "west", "picture", "hard", "front", "lie",
    "modern", "dark", "surface", "rule", "regard", "dance", "peace", "observe", "future", "wall",
    "farm", "claim", "firm", "operation", "further", "pressure", "property", "morning", "amount",
    "top", "outside", "piece", "sometimes", "beauty", "trade", "fear", "demand", "wonder", "list",
    "accept", "judge", "paint", "mile", "soon", "responsible", "allow", "secretary", "heart",
    "union", "slow", "island", "enter", "drink", "suddenly", "smile", "brother", "except",
];

impl Rng {
    /// Returns true with probability `p` (0.0 ..= 1.0).
    pub fn chance(&mut self, p: f64) -> bool {
        let u = (self.next_u64() >> 11) as f64 / ((1u64 << 53) as f64);
        u < p
    }

    /// A random number string of 1..=max_len digits (no leading zero).
    pub fn number(&mut self, max_len: usize) -> String {
        let len = 1 + self.below(max_len.max(1));
        let mut s = String::with_capacity(len);
        for i in 0..len {
            let d = if i == 0 {
                1 + self.below(9)
            } else {
                self.below(10)
            };
            s.push((b'0' + d as u8) as char);
        }
        s
    }
}

/// Monkeytype's English contraction pairs used by the punctuation mode.
const CONTRACTIONS: &[(&str, &[&str])] = &[
    ("are", &["aren't"]),
    ("can", &["can't"]),
    ("could", &["couldn't"]),
    ("did", &["didn't"]),
    ("does", &["doesn't"]),
    ("do", &["don't"]),
    ("had", &["hadn't"]),
    ("has", &["hasn't"]),
    ("have", &["haven't"]),
    ("is", &["isn't"]),
    ("it", &["it's", "it'll"]),
    ("i", &["i'm", "i'll", "i've", "i'd"]),
    ("you", &["you'll", "you're", "you've", "you'd"]),
    ("that", &["that's", "that'll", "that'd"]),
    ("must", &["mustn't", "must've"]),
    ("there", &["there's", "there'll", "there'd"]),
    ("he", &["he's", "he'll", "he'd"]),
    ("she", &["she's", "she'll", "she'd"]),
    ("we", &["we're", "we'll", "we'd"]),
    ("they", &["they're", "they'll", "they'd"]),
    ("should", &["shouldn't", "should've"]),
    ("was", &["wasn't"]),
    ("were", &["weren't"]),
    ("will", &["won't"]),
    ("would", &["wouldn't", "would've"]),
    ("going", &["goin'"]),
];

fn capitalize_first(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) => c.to_ascii_uppercase().to_string() + chars.as_str(),
        None => String::new(),
    }
}

/// Generates test words, optionally applying monkeytype-style punctuation and
/// random numbers.
pub struct WordGen {
    rng: Rng,
    punctuation: bool,
    numbers: bool,
    prev: Option<String>,
    index: usize,
    total: Option<usize>,
}

impl WordGen {
    pub fn new(punctuation: bool, numbers: bool, total: Option<usize>) -> Self {
        WordGen {
            rng: Rng::new(),
            punctuation,
            numbers,
            prev: None,
            index: 0,
            total,
        }
    }

    /// Continues generation after an existing word list (used by "repeat test").
    pub fn with_state(
        punctuation: bool,
        numbers: bool,
        total: Option<usize>,
        prev: Option<String>,
        index: usize,
    ) -> Self {
        WordGen {
            rng: Rng::new(),
            punctuation,
            numbers,
            prev,
            index,
            total,
        }
    }

    pub fn next_word(&mut self) -> String {
        let mut word = self.rng.word().to_string();
        if self.punctuation {
            word = self.punctuate(word);
        }
        if self.numbers && self.rng.chance(0.1) {
            word = self.rng.number(4);
        }
        self.prev = Some(word.clone());
        self.index += 1;
        word
    }

    fn punctuate(&mut self, mut word: String) -> String {
        let last_char = self.prev.as_deref().and_then(|w| w.chars().last());
        let last_is_end = matches!(last_char, Some('.') | Some('?') | Some('!'));
        let last_is_comma_or_dot = matches!(last_char, Some(',') | Some('.'));
        let last_is_stop = matches!(last_char, Some(',') | Some('.') | Some(';') | Some(':'));

        // Always capitalise the first word and the word after . ? !
        if self.index == 0 || last_is_end {
            return capitalize_first(&word);
        }

        let is_last = self.total.map(|n| self.index + 1 == n).unwrap_or(false);
        let near_last = self.total.map(|n| self.index + 2 == n).unwrap_or(false);

        // Sentence-ending punctuation (~10%, or forced on the final word).
        if (self.rng.chance(0.1) && !last_is_comma_or_dot && !near_last) || is_last {
            if self.rng.chance(0.8) {
                word.push('.');
            } else if self.rng.chance(0.5) {
                word.push('?');
            } else {
                word.push('!');
            }
            return word;
        }
        if self.rng.chance(0.01) && !last_is_comma_or_dot {
            return format!("\"{}\"", word);
        }
        if self.rng.chance(0.011) && !last_is_comma_or_dot {
            return format!("'{}'", word);
        }
        if self.rng.chance(0.012) && !last_is_comma_or_dot {
            return format!("({})", word);
        }
        if self.rng.chance(0.013) && !last_is_stop {
            word.push(':');
            return word;
        }
        if self.rng.chance(0.014)
            && !last_is_comma_or_dot
            && self.prev.as_deref() != Some("-")
        {
            return "-".to_string();
        }
        if self.rng.chance(0.015) && !last_is_stop {
            word.push(';');
            return word;
        }
        if self.rng.chance(0.2) && last_char != Some(',') {
            word.push(',');
            return word;
        }
        if self.rng.chance(0.5) {
            if let Some(replaced) = self.contract(&word) {
                return replaced;
            }
        }
        word
    }

    fn contract(&mut self, word: &str) -> Option<String> {
        let bytes = word.as_bytes();
        let start = bytes.iter().position(|b| b.is_ascii_alphabetic())?;
        let end = bytes.iter().rposition(|b| b.is_ascii_alphabetic())? + 1;
        let core = &word[start..end];
        if !core.bytes().all(|b| b.is_ascii_alphabetic()) {
            return None;
        }
        let lower = core.to_ascii_lowercase();
        let (_, reps) = CONTRACTIONS.iter().find(|(k, _)| *k == lower)?;
        let rep = reps[self.rng.below(reps.len())];
        let first_upper = core.as_bytes()[0].is_ascii_uppercase();
        let all_upper = core.bytes().all(|b| !b.is_ascii_lowercase());
        let replaced = if all_upper && core != "I" {
            rep.to_ascii_uppercase()
        } else if first_upper || core == "I" {
            capitalize_first(rep)
        } else {
            rep.to_string()
        };
        Some(format!("{}{}{}", &word[..start], replaced, &word[end..]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn punctuation_generation() {
        let mut g = WordGen::new(true, false, Some(200));
        let words: Vec<String> = (0..200).map(|_| g.next_word()).collect();
        assert!(
            words[0].chars().next().unwrap().is_ascii_uppercase(),
            "first word should be capitalised: {}",
            words[0]
        );
        let last = words.last().unwrap();
        assert!(
            last.ends_with('.') || last.ends_with('?') || last.ends_with('!'),
            "last word should end a sentence: {last}"
        );
        assert!(
            words.iter().any(|w| w.contains(',')),
            "expected at least one comma"
        );
        assert!(words
            .iter()
            .all(|w| !w.is_empty() && w.chars().all(|c| c.is_ascii_graphic())));
    }

    #[test]
    fn numbers_generation() {
        let mut g = WordGen::new(false, true, None);
        let words: Vec<String> = (0..400).map(|_| g.next_word()).collect();
        let nums: Vec<&String> = words
            .iter()
            .filter(|w| w.chars().all(|c| c.is_ascii_digit()))
            .collect();
        assert!(!nums.is_empty(), "expected some numeric words");
        for n in nums {
            assert!((1..=4).contains(&n.len()), "bad number length: {n}");
            assert!(!n.starts_with('0'), "leading zero: {n}");
        }
    }

    #[test]
    fn plain_generation_has_no_punctuation_or_digits() {
        let mut g = WordGen::new(false, false, None);
        for _ in 0..200 {
            let w = g.next_word();
            assert!(
                w.chars().all(|c| c.is_ascii_lowercase()),
                "unexpected word: {w}"
            );
        }
    }
}
