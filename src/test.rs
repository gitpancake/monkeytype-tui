use std::time::Instant;

const MIN_SCORED_SECONDS: f64 = 1.0;

#[derive(Clone, Copy, Debug)]
pub enum Mode {
    Time(u32),
    Words(u32),
}

#[derive(Debug, Clone)]
pub struct TestResult {
    pub wpm: f64,
    pub raw_wpm: f64,
    pub accuracy: f64,
    pub consistency: f64,
    pub test_duration: f64,
    pub correct_chars: usize,
    pub incorrect_chars: usize,
    pub extra_chars: usize,
    pub missed_chars: usize,
    pub mode: Mode,
    /// Per-second WPM samples for chart data + consistency.
    pub wpm_samples: Vec<f64>,
    pub raw_samples: Vec<f64>,
    pub err_samples: Vec<u32>,
    pub language: String,
}

pub struct Test {
    pub words: Vec<String>,
    /// One Vec<Option<char>> per word — typed chars (None = pending).
    pub typed: Vec<Vec<Option<char>>>,
    pub current_word: usize,
    pub current_char: usize,
    pub started: Option<Instant>,
    pub mode: Mode,
    /// Per-second snapshots: (correct_chars_so_far, total_chars_so_far, errors_so_far).
    pub samples: Vec<(usize, usize, u32)>,
    pub last_sample_sec: u32,
    pub errors_total: u32,
}

impl Test {
    pub fn new(mode: Mode, words: Vec<String>) -> Self {
        let typed = words.iter().map(|_| Vec::new()).collect();
        Self {
            words,
            typed,
            current_word: 0,
            current_char: 0,
            started: None,
            mode,
            samples: Vec::new(),
            last_sample_sec: 0,
            errors_total: 0,
        }
    }

    pub fn elapsed(&self) -> f64 {
        self.started
            .map(|t| t.elapsed().as_secs_f64())
            .unwrap_or(0.0)
    }

    pub fn time_left(&self) -> Option<f64> {
        match self.mode {
            Mode::Time(t) => Some((t as f64 - self.elapsed()).max(0.0)),
            Mode::Words(_) => None,
        }
    }

    pub fn finished(&self) -> bool {
        match self.mode {
            Mode::Time(t) => self.elapsed() >= t as f64,
            Mode::Words(n) => self.current_word >= n as usize,
        }
    }

    pub fn type_char(&mut self, c: char) {
        if self.is_past_last_word() {
            return;
        }
        if self.started.is_none() {
            self.started = Some(Instant::now());
        }
        match c {
            ' ' => self.submit_word(),
            '\u{8}' => self.erase_char(),
            _ => self.push_char(c),
        }
        self.maybe_sample();
    }

    fn is_past_last_word(&self) -> bool {
        self.current_word >= self.words.len()
    }

    fn is_on_last_word(&self) -> bool {
        self.current_word + 1 == self.words.len()
    }

    fn ends_after_last_word(&self) -> bool {
        matches!(self.mode, Mode::Words(_))
    }

    fn submit_word(&mut self) {
        let is_last_word_untouched = self.typed[self.current_word].is_empty();
        let can_leave_last_word = self.ends_after_last_word() && !is_last_word_untouched;
        if self.is_on_last_word() && !can_leave_last_word {
            return;
        }
        let target_len = self.words[self.current_word].chars().count();
        let typed_len = self.typed[self.current_word].len();
        if typed_len < target_len {
            self.errors_total += (target_len - typed_len) as u32;
        }
        self.advance_word();
    }

    fn advance_word(&mut self) {
        self.current_word += 1;
        self.current_char = 0;
    }

    fn erase_char(&mut self) {
        if self.current_char == 0 {
            return;
        }
        self.current_char -= 1;
        self.typed[self.current_word].pop();
    }

    fn push_char(&mut self, c: char) {
        let target = self.words[self.current_word].chars().nth(self.current_char);
        if target != Some(c) {
            self.errors_total += 1;
        }
        self.typed[self.current_word].push(Some(c));
        self.current_char += 1;
        if self.is_last_word_typed_correctly() && self.ends_after_last_word() {
            self.advance_word();
        }
    }

    fn is_last_word_typed_correctly(&self) -> bool {
        self.is_on_last_word() && self.is_word_typed_correctly(self.current_word)
    }

    fn is_word_typed_correctly(&self, word: usize) -> bool {
        self.typed[word]
            .iter()
            .copied()
            .eq(self.words[word].chars().map(Some))
    }

    fn maybe_sample(&mut self) {
        let sec = self.elapsed() as u32;
        if sec > self.last_sample_sec {
            let (correct, total) = self.char_counts();
            self.samples.push((correct, total, self.errors_total));
            self.last_sample_sec = sec;
        }
    }

    /// (correct, total_typed)
    pub fn char_counts(&self) -> (usize, usize) {
        let mut correct = 0;
        let mut total = 0;
        for (i, typed) in self.typed.iter().enumerate() {
            let target: Vec<char> = self.words[i].chars().collect();
            for (j, t) in typed.iter().enumerate() {
                total += 1;
                if let Some(tc) = t {
                    if target.get(j).copied() == Some(*tc) {
                        correct += 1;
                    }
                }
            }
        }
        (correct, total)
    }

    pub fn finalize(self) -> TestResult {
        let duration = self.elapsed().max(MIN_SCORED_SECONDS);
        let (correct, total) = self.char_counts();
        let incorrect = total - correct;
        // missed/extra: simple approximation
        let mut missed = 0;
        let mut extra = 0;
        for (i, typed) in self.typed.iter().enumerate() {
            let target_len = self.words[i].chars().count();
            if i < self.current_word {
                if typed.len() < target_len {
                    missed += target_len - typed.len();
                } else if typed.len() > target_len {
                    extra += typed.len() - target_len;
                }
            }
        }

        let space_chars = self.current_word.min(self.words.len().saturating_sub(1));
        let correct_space_chars = (0..space_chars)
            .filter(|&word| self.is_word_typed_correctly(word))
            .count();
        let correct_with_space = correct + correct_space_chars;
        let total_with_space = total + space_chars;

        let minutes = duration / 60.0;
        let wpm = (correct_with_space as f64 / 5.0) / minutes;
        let raw_wpm = (total_with_space as f64 / 5.0) / minutes;
        let accuracy = if total_with_space == 0 {
            0.0
        } else {
            (correct_with_space as f64 / total_with_space as f64) * 100.0
        };

        // per-second WPM samples for chartData
        let mut wpm_samples = Vec::with_capacity(self.samples.len());
        let mut raw_samples = Vec::with_capacity(self.samples.len());
        let mut err_samples = Vec::with_capacity(self.samples.len());
        let mut prev_correct = 0usize;
        let mut prev_total = 0usize;
        let mut prev_err = 0u32;
        for (i, (c, t, e)) in self.samples.iter().enumerate() {
            let _sec = (i + 1) as f64;
            let dc = c.saturating_sub(prev_correct) as f64;
            let dt = t.saturating_sub(prev_total) as f64;
            let de = e.saturating_sub(prev_err);
            // instantaneous WPM for the 1s window: chars/5 * 60
            wpm_samples.push((dc / 5.0) * 60.0);
            raw_samples.push((dt / 5.0) * 60.0);
            err_samples.push(de);
            prev_correct = *c;
            prev_total = *t;
            prev_err = *e;
        }
        let consistency = consistency_pct(&wpm_samples);

        TestResult {
            wpm,
            raw_wpm,
            accuracy,
            consistency,
            test_duration: duration,
            correct_chars: correct,
            incorrect_chars: incorrect,
            extra_chars: extra,
            missed_chars: missed,
            mode: self.mode,
            wpm_samples,
            raw_samples,
            err_samples,
            language: "english".into(),
        }
    }
}

/// Monkeytype consistency: 100 * (1 - stddev/mean) approximation via coefficient of variation,
/// mapped through Kovalchik scaling. Simplified: cv → (1 - cv) * 100, floored at 0.
fn consistency_pct(samples: &[f64]) -> f64 {
    if samples.len() < 2 {
        return 0.0;
    }
    let mean = samples.iter().sum::<f64>() / samples.len() as f64;
    if mean == 0.0 {
        return 0.0;
    }
    let var = samples.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / samples.len() as f64;
    let sd = var.sqrt();
    let cv = sd / mean;
    ((1.0 - cv).max(0.0) * 100.0).min(100.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words_test(words: &[&str]) -> Test {
        let owned: Vec<String> = words.iter().map(|w| w.to_string()).collect();
        Test::new(Mode::Words(owned.len() as u32), owned)
    }

    fn type_text(test: &mut Test, text: &str) {
        text.chars().for_each(|c| test.type_char(c));
    }

    #[test]
    fn words_mode_finishes_when_the_last_word_is_typed_correctly() {
        let mut test = words_test(&["the", "cat"]);
        type_text(&mut test, "the cat");
        assert!(test.finished());
    }

    #[test]
    fn words_mode_finishes_on_space_after_a_mistyped_last_word() {
        let mut test = words_test(&["the", "cat"]);
        type_text(&mut test, "the cax");
        assert!(!test.finished());
        type_text(&mut test, " ");
        assert!(test.finished());
    }

    #[test]
    fn space_on_an_untouched_last_word_does_not_finish_words_mode() {
        let mut test = words_test(&["the", "cat"]);
        type_text(&mut test, "the  ");
        assert!(!test.finished());
        assert_eq!(test.current_word, 1);
    }

    #[test]
    fn words_mode_is_not_finished_before_the_last_word() {
        let mut test = words_test(&["the", "cat"]);
        type_text(&mut test, "the ca");
        assert!(!test.finished());
    }

    #[test]
    fn keys_after_the_last_word_are_ignored() {
        let mut test = words_test(&["the", "cat"]);
        type_text(&mut test, "the cat x");
        assert!(test.finished());
        assert_eq!(test.char_counts(), (6, 6));
    }

    #[test]
    fn a_finished_words_test_counts_one_space_between_two_words() {
        let mut test = words_test(&["the", "cat"]);
        type_text(&mut test, "the cat");
        let result = test.finalize();
        assert_eq!(result.correct_chars, 6);
        assert_eq!(result.missed_chars, 0);
        assert!((result.accuracy - 100.0).abs() < f64::EPSILON);
    }

    #[test]
    fn the_space_after_a_mistyped_word_is_not_a_correct_char() {
        let mut test = words_test(&["the", "cat"]);
        type_text(&mut test, "thx cat");
        let result = test.finalize();
        assert!((result.accuracy - 5.0 / 7.0 * 100.0).abs() < 1e-9);
    }

    #[test]
    fn the_space_after_a_skipped_word_is_not_a_correct_char() {
        let mut test = words_test(&["the", "cat"]);
        type_text(&mut test, "t cat");
        let result = test.finalize();
        assert!((result.accuracy - 4.0 / 5.0 * 100.0).abs() < 1e-9);
    }

    #[test]
    fn skipping_every_word_scores_no_speed_and_no_accuracy() {
        let mut test = Test::new(
            Mode::Time(30),
            vec!["the".to_string(), "cat".to_string(), "sat".to_string()],
        );
        type_text(&mut test, "  ");
        let result = test.finalize();
        assert_eq!(result.wpm, 0.0);
        assert_eq!(result.accuracy, 0.0);
        assert!(result.raw_wpm > 0.0);
    }

    #[test]
    fn a_test_shorter_than_a_second_is_scored_over_one_second() {
        let mut test = words_test(&["a"]);
        type_text(&mut test, "a");
        assert!(test.finished());
        let result = test.finalize();
        assert_eq!(result.test_duration, 1.0);
        assert!((result.wpm - 12.0).abs() < 1e-9);
    }

    #[test]
    fn time_mode_stays_on_the_last_word_when_words_run_out() {
        let owned = vec!["the".to_string(), "cat".to_string()];
        let mut test = Test::new(Mode::Time(30), owned);
        type_text(&mut test, "the cat ");
        assert_eq!(test.current_word, 1);
        assert!(!test.finished());
    }
}
