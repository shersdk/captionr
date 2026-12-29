//! Caption words, live text composition, cue building, and export writers.

use std::ops::Range;

use serde::{Deserialize, Serialize};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

/// A recognized word with timestamps relative to the start of its session.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CaptionWord {
    pub text: String,
    pub start: f32,
    pub end: f32,
    /// True when this word follows the previous one without a space.
    pub join: bool,
}

impl From<tinyasr::Word> for CaptionWord {
    fn from(word: tinyasr::Word) -> Self {
        Self {
            text: word.text,
            start: word.start,
            end: word.end,
            join: word.join,
        }
    }
}

impl From<&tinyasr::Word> for CaptionWord {
    fn from(word: &tinyasr::Word) -> Self {
        Self {
            text: word.text.clone(),
            start: word.start,
            end: word.end,
            join: word.join,
        }
    }
}

/// Compose words into text, respecting TinyASR's `join` spacing semantics.
pub fn assemble(words: &[CaptionWord]) -> String {
    let mut text = String::new();
    for (index, word) in words.iter().enumerate() {
        if index > 0 && !word.join {
            text.push(' ');
        }
        text.push_str(&word.text);
    }
    text
}

/// Compose the finalized text plus the current open/tail partial words.
pub fn assemble_live(final_words: &[CaptionWord], partial: &[CaptionWord]) -> String {
    let mut words = Vec::with_capacity(final_words.len() + partial.len());
    words.extend_from_slice(final_words);
    words.extend_from_slice(partial);
    assemble(&words)
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct CaptionCue {
    pub start_ms: i64,
    pub end_ms: i64,
    /// Display lines (normally one or two).
    pub lines: Vec<String>,
}

impl CaptionCue {
    pub fn text(&self) -> String {
        self.lines.join("\n")
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CueOptions {
    pub max_columns: usize,
    pub max_lines: usize,
    pub max_duration_ms: i64,
    pub min_duration_ms: i64,
    pub sentence_pause_ms: i64,
    pub clause_pause_ms: i64,
}

impl Default for CueOptions {
    fn default() -> Self {
        Self {
            max_columns: 42,
            max_lines: 2,
            max_duration_ms: 7_000,
            min_duration_ms: 600,
            sentence_pause_ms: 900,
            clause_pause_ms: 300,
        }
    }
}

impl CueOptions {
    /// Fit live caption blocks to the rendered overlay window.
    ///
    /// The webview wraps text in pixels, while cue segmentation counts display
    /// columns. Estimate the line capacity from the overlay width and font size
    /// so a completed block fits its configured line count without relying on
    /// the export defaults.
    pub fn for_live(max_width: u32, font_size: u32, lines: u32) -> Self {
        let inner_width = max_width.saturating_sub(44).max(200) as f32;
        let column_width = font_size.clamp(12, 96) as f32 * 0.52;
        let max_columns = (inner_width / column_width).floor() as usize;

        Self {
            max_columns: max_columns.clamp(18, 120),
            max_lines: lines.clamp(1, 3) as usize,
            ..Self::default()
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CaptionFormat {
    Srt,
    Vtt,
    Txt,
}

/// Convert timestamp seconds into non-negative milliseconds.
fn ms(seconds: f32) -> i64 {
    if !seconds.is_finite() {
        return 0;
    }
    (seconds as f64 * 1000.0).round().max(0.0) as i64
}

fn ends_sentence(text: &str) -> bool {
    let trimmed = text
        .trim_end()
        .trim_end_matches(|c: char| {
            matches!(
                c,
                '"' | '\'' | '”' | '’' | '»' | '›' | ')' | ']' | '}' | '」' | '』' | '）'
            )
        })
        .trim_end();
    if trimmed.ends_with("...") || trimmed.ends_with('…') {
        return true;
    }
    matches!(
        trimmed.chars().last(),
        Some('.' | '!' | '?' | '。' | '？' | '！' | '｡' | '؟' | '۔' | '।' | '‽')
    )
}

fn is_clause_boundary(text: &str) -> bool {
    let trimmed = text
        .trim_end()
        .trim_end_matches(['"', '\'', '”', '’', '»', ')', ']']);
    matches!(
        trimmed.chars().last(),
        Some(',' | ';' | ':' | '，' | '；' | '：' | '،' | '؛' | '—' | '–' | '-' | '、')
    )
}

fn split_text_to_width(text: &str, max_columns: usize) -> Vec<String> {
    if max_columns == 0 || text.width() <= max_columns {
        return vec![text.to_string()];
    }
    let mut pieces = Vec::new();
    let mut current = String::new();
    let mut width = 0;
    for grapheme in text.graphemes(true) {
        let grapheme_width = grapheme.width();
        if width > 0 && width + grapheme_width > max_columns {
            pieces.push(std::mem::take(&mut current));
            width = 0;
        }
        current.push_str(grapheme);
        width += grapheme_width;
    }
    if !current.is_empty() {
        pieces.push(current);
    }
    if pieces.is_empty() {
        pieces.push(String::new());
    }
    pieces
}

/// Wrap words into display lines. `join` only suppresses spaces, never line breaks.
fn wrap_words(words: &[CaptionWord], max_columns: usize) -> Vec<String> {
    let max_columns = max_columns.max(1);
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut current_width = 0usize;

    for word in words {
        if word.text.is_empty() {
            continue;
        }
        let separator = if current.is_empty() || word.join {
            ""
        } else {
            " "
        };
        let separator_width = separator.width();
        let word_width = word.text.width();

        if !current.is_empty() && current_width + separator_width + word_width > max_columns {
            lines.push(std::mem::take(&mut current));
            current_width = 0;
        }

        if current.is_empty() {
            // A long word may produce multiple lines; the final piece stays current.
            let pieces = split_text_to_width(&word.text, max_columns);
            let piece_count = pieces.len();
            for (index, piece) in pieces.into_iter().enumerate() {
                if index + 1 == piece_count {
                    current_width = piece.width();
                    current = piece;
                } else {
                    lines.push(piece);
                }
            }
        } else {
            current.push_str(separator);
            current.push_str(&word.text);
            current_width += separator_width + word_width;
        }
    }

    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

fn group_bounds(words: &[CaptionWord], options: &CueOptions) -> Vec<Range<usize>> {
    let mut groups = Vec::new();
    let mut start = 0usize;
    for index in 0..words.len() {
        let gap_after = words
            .get(index + 1)
            .map(|next| (ms(next.start) - ms(words[index].end)).max(0))
            .unwrap_or(0);
        let break_after =
            ends_sentence(&words[index].text) || gap_after >= options.sentence_pause_ms;
        if break_after {
            if index + 1 > start {
                groups.push(start..index + 1);
            }
            start = index + 1;
        }
    }
    if start < words.len() {
        groups.push(start..words.len());
    }
    groups
}

fn cue_fits(words: &[CaptionWord], options: &CueOptions) -> bool {
    let Some(first) = words.first() else {
        return false;
    };
    let Some(last) = words.last() else {
        return false;
    };
    let duration = (ms(last.end) - ms(first.start)).max(0);
    if duration > options.max_duration_ms {
        return false;
    }
    wrap_words(words, options.max_columns).len() <= options.max_lines.max(1)
}

fn make_cue(words: &[CaptionWord], options: &CueOptions) -> CaptionCue {
    let start_ms = words.first().map(|word| ms(word.start)).unwrap_or(0);
    let end_ms = words
        .last()
        .map(|word| ms(word.end))
        .unwrap_or(start_ms)
        .max(start_ms);
    CaptionCue {
        start_ms,
        end_ms,
        lines: wrap_words(words, options.max_columns),
    }
}

fn is_clause_split(words: &[CaptionWord], index: usize, options: &CueOptions) -> bool {
    if is_clause_boundary(&words[index].text) {
        return true;
    }
    words
        .get(index + 1)
        .map(|next| (ms(next.start) - ms(words[index].end)).max(0) >= options.clause_pause_ms)
        .unwrap_or(false)
}

fn push_group(
    words: &[CaptionWord],
    group: Range<usize>,
    options: &CueOptions,
    cues: &mut Vec<(Range<usize>, CaptionCue)>,
) {
    let mut start = group.start;
    while start < group.end {
        let mut last_fit = start;
        for end in start..group.end {
            if cue_fits(&words[start..=end], options) {
                last_fit = end;
            } else {
                break;
            }
        }

        let mut split = last_fit;
        if last_fit + 1 < group.end {
            // Prefer a clause boundary in the second half of the maximal fit so
            // captions do not break a phrase when a comma or pause is available.
            if let Some(boundary) = ((start + 1)..=last_fit)
                .rev()
                .find(|&index| is_clause_split(words, index, options))
                .filter(|&index| index + 1 > start + 1)
            {
                split = boundary;
            }
        }

        cues.push((start..split + 1, make_cue(&words[start..=split], options)));
        start = split + 1;
    }
}

fn build_cue_ranges_clean(
    words: &[CaptionWord],
    options: &CueOptions,
) -> Vec<(Range<usize>, CaptionCue)> {
    let mut cues = Vec::new();
    for group in group_bounds(words, options) {
        push_group(words, group, options, &mut cues);
    }
    cues
}

fn finalize_cue_times(cues: &mut [CaptionCue], options: &CueOptions) {
    // Cues must be ordered and must not overlap. Word timings normally already
    // satisfy this; the pass makes hand-edited or imperfect timings safe.
    let mut previous_end = 0i64;
    for cue in cues.iter_mut() {
        cue.start_ms = cue.start_ms.max(previous_end);
        if cue.end_ms <= cue.start_ms {
            cue.end_ms = cue.start_ms + 1;
        }
        previous_end = cue.end_ms;
    }

    for index in 0..cues.len() {
        let start = cues[index].start_ms;
        let next_start = cues
            .get(index + 1)
            .map(|cue| cue.start_ms)
            .unwrap_or(i64::MAX);
        let desired_end = cues[index]
            .end_ms
            .max(start.saturating_add(options.min_duration_ms));
        if next_start > start {
            cues[index].end_ms = desired_end.min(next_start);
        } else {
            cues[index].end_ms = desired_end.min(start + 1);
        }
        cues[index].end_ms = cues[index].end_ms.max(start + 1);
    }
}

/// Build subtitle cues from finalized words.
pub fn build_cues(words: &[CaptionWord], options: &CueOptions) -> Vec<CaptionCue> {
    let cleaned: Vec<CaptionWord> = words
        .iter()
        .filter(|word| !word.text.trim().is_empty())
        .cloned()
        .collect();
    if cleaned.is_empty() {
        return Vec::new();
    }

    let mut cues: Vec<CaptionCue> = build_cue_ranges_clean(&cleaned, options)
        .into_iter()
        .map(|(_, cue)| cue)
        .collect();
    finalize_cue_times(&mut cues, options);
    cues
}

/// Buffers finalized words and releases caption blocks for a live overlay.
///
/// The buffer never reads partial ASR hypotheses. A block is released when
/// finalized punctuation ends the sentence. Long speech is split into complete
/// cues by the cue builder, and the trailing cue stays buffered until the next
/// commit or a flush at the end of a session.
#[derive(Clone, Debug, Default)]
pub struct LiveCaptionBuffer {
    pending: Vec<CaptionWord>,
}

impl LiveCaptionBuffer {
    pub fn clear(&mut self) {
        self.pending.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }

    pub fn push_final(&mut self, words: &[CaptionWord], options: &CueOptions) -> Vec<CaptionCue> {
        self.pending.extend(
            words
                .iter()
                .filter(|word| !word.text.trim().is_empty())
                .cloned(),
        );
        if self.pending.is_empty() {
            return Vec::new();
        }

        let mut ready = build_cue_ranges_clean(&self.pending, options);
        if ready.is_empty() {
            return Vec::new();
        }

        let sentence_done = self
            .pending
            .last()
            .is_some_and(|word| ends_sentence(&word.text));
        let ready_count = if sentence_done {
            ready.len()
        } else {
            ready.len().saturating_sub(1)
        };
        if ready_count == 0 {
            return Vec::new();
        }

        let consumed = ready[ready_count - 1].0.end;
        let cues = ready.drain(..ready_count).map(|(_, cue)| cue).collect();
        self.pending.drain(..consumed);
        cues
    }

    pub fn flush(&mut self, options: &CueOptions) -> Vec<CaptionCue> {
        if self.pending.is_empty() {
            return Vec::new();
        }

        let mut cues: Vec<CaptionCue> = build_cue_ranges_clean(&self.pending, options)
            .into_iter()
            .map(|(_, cue)| cue)
            .collect();
        finalize_cue_times(&mut cues, options);
        self.pending.clear();
        cues
    }
}

fn format_time(ms: i64, separator: char) -> String {
    let ms = ms.max(0);
    let hours = ms / 3_600_000;
    let minutes = (ms / 60_000) % 60;
    let seconds = (ms / 1_000) % 60;
    let millis = ms % 1_000;
    format!("{hours:02}:{minutes:02}:{seconds:02}{separator}{millis:03}")
}

fn shifted_range(cue: &CaptionCue, offset_ms: i64) -> Option<(i64, i64)> {
    let end = cue.end_ms.saturating_add(offset_ms);
    if end <= 0 {
        return None;
    }
    let start = cue.start_ms.saturating_add(offset_ms).max(0);
    Some((start, end.max(start + 1)))
}

pub fn to_srt(cues: &[CaptionCue], offset_ms: i64) -> String {
    let mut output = String::new();
    let mut number = 1usize;
    for cue in cues {
        if cue.lines.is_empty() {
            continue;
        }
        let Some((start, end)) = shifted_range(cue, offset_ms) else {
            continue;
        };
        output.push_str(&number.to_string());
        output.push('\n');
        output.push_str(&format!(
            "{} --> {}\n",
            format_time(start, ','),
            format_time(end, ',')
        ));
        output.push_str(&cue.lines.join("\n"));
        output.push_str("\n\n");
        number += 1;
    }
    output
}

pub fn to_vtt(cues: &[CaptionCue], offset_ms: i64) -> String {
    let mut output = String::from("WEBVTT\n\n");
    for cue in cues {
        if cue.lines.is_empty() {
            continue;
        }
        let Some((start, end)) = shifted_range(cue, offset_ms) else {
            continue;
        };
        output.push_str(&format!(
            "{} --> {}\n",
            format_time(start, '.'),
            format_time(end, '.')
        ));
        output.push_str(&cue.lines.join("\n"));
        output.push_str("\n\n");
    }
    output
}

pub fn to_txt(cues: &[CaptionCue], _offset_ms: i64) -> String {
    let mut output = String::new();
    for cue in cues {
        if cue.lines.is_empty() {
            continue;
        }
        output.push_str(&cue.lines.join("\n"));
        output.push_str("\n\n");
    }
    output
}

pub fn export_cues(cues: &[CaptionCue], format: CaptionFormat, offset_ms: i64) -> String {
    match format {
        CaptionFormat::Srt => to_srt(cues, offset_ms),
        CaptionFormat::Vtt => to_vtt(cues, offset_ms),
        CaptionFormat::Txt => to_txt(cues, offset_ms),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(text: &str, start: f32, end: f32, join: bool) -> CaptionWord {
        CaptionWord {
            text: text.into(),
            start,
            end,
            join,
        }
    }

    #[test]
    fn joins_words_without_spaces_when_joined() {
        let words = vec![word("你好", 0.0, 0.4, false), word("世界", 0.4, 0.8, true)];
        assert_eq!(assemble(&words), "你好世界");
        let words = vec![
            word("Hello", 0.0, 0.4, false),
            word("world", 0.4, 0.8, false),
        ];
        assert_eq!(assemble(&words), "Hello world");
    }

    #[test]
    fn wraps_long_text_to_two_lines() {
        let words = vec![
            word("The", 0.0, 0.3, false),
            word("quick", 0.3, 0.6, false),
            word("brown", 0.6, 0.9, false),
            word("fox", 0.9, 1.2, false),
            word("jumps", 1.2, 1.5, false),
            word("over", 1.5, 1.8, false),
            word("the", 1.8, 2.1, false),
            word("lazy", 2.1, 2.4, false),
            word("dog", 2.4, 2.7, false),
        ];
        let options = CueOptions::default();
        let cues = build_cues(&words, &options);
        assert!(!cues.is_empty());
        assert!(cues.iter().all(|cue| cue.lines.len() <= options.max_lines));
        for cue in cues {
            assert!(
                cue.lines
                    .iter()
                    .all(|line| line.width() <= options.max_columns)
            );
            assert!(cue.end_ms > cue.start_ms);
        }
    }

    #[test]
    fn punctuation_and_pause_boundaries_create_cues() {
        let words = vec![
            word("Hello,", 0.0, 0.25, false),
            word("world.", 0.25, 0.55, false),
            word("How", 1.7, 2.0, false),
            word("are", 2.0, 2.2, false),
            word("you?", 2.2, 2.5, false),
        ];
        let cues = build_cues(&words, &CueOptions::default());
        assert_eq!(cues.len(), 2);
        assert_eq!(cues[0].lines, vec!["Hello, world."]);
        assert_eq!(cues[1].lines, vec!["How are you?"]);
        assert_eq!(cues[0].start_ms, 0);
        assert_eq!(cues[0].end_ms, 600);
    }

    #[test]
    fn formats_srt_and_vtt() {
        let cues = vec![CaptionCue {
            start_ms: 1_500,
            end_ms: 2_750,
            lines: vec!["Hello world".into()],
        }];
        assert_eq!(
            to_srt(&cues, 0),
            "1\n00:00:01,500 --> 00:00:02,750\nHello world\n\n"
        );
        assert_eq!(
            to_vtt(&cues, 0),
            "WEBVTT\n\n00:00:01.500 --> 00:00:02.750\nHello world\n\n"
        );
    }

    #[test]
    fn shifts_times() {
        let cues = vec![CaptionCue {
            start_ms: 1_000,
            end_ms: 2_000,
            lines: vec!["Test".into()],
        }];
        assert!(to_srt(&cues, -500).contains("00:00:00,500 --> 00:00:01,500"));
        assert_eq!(to_srt(&cues, -4_000), "");
    }

    #[test]
    fn cjk_wraps_by_width_without_spaces() {
        let words: Vec<_> = "这是一个非常长的中文句子用来测试字幕换行功能是否正确的"
            .chars()
            .enumerate()
            .map(|(index, character)| {
                word(
                    &character.to_string(),
                    index as f32 * 0.2,
                    (index + 1) as f32 * 0.2,
                    index > 0,
                )
            })
            .collect();
        let cues = build_cues(&words, &CueOptions::default());
        assert!(!cues.is_empty());
        assert!(cues.iter().all(|cue| cue.lines.len() <= 2));
        for cue in cues {
            assert!(cue.lines.iter().all(|line| line.width() <= 42));
        }
    }

    #[test]
    fn empty_word_list_returns_no_cues() {
        assert!(build_cues(&[], &CueOptions::default()).is_empty());
        assert_eq!(to_srt(&[], 0), "");
        assert_eq!(to_vtt(&[], 0), "WEBVTT\n\n");
    }

    #[test]
    fn live_buffer_releases_complete_sentences() {
        let mut buffer = LiveCaptionBuffer::default();
        let options = CueOptions::for_live(1040, 24, 2);

        assert!(
            buffer
                .push_final(&[word("Hello", 0.0, 0.4, false)], &options)
                .is_empty()
        );

        let cues = buffer.push_final(&[word("world.", 0.4, 0.8, false)], &options);
        assert_eq!(cues.len(), 1);
        assert_eq!(cues[0].lines, vec!["Hello world."]);
        assert!(buffer.is_empty());
    }

    #[test]
    fn live_buffer_splits_long_speech_into_flushable_blocks() {
        let mut buffer = LiveCaptionBuffer::default();
        let options = CueOptions {
            max_columns: 12,
            max_lines: 1,
            ..CueOptions::default()
        };
        let words = [
            "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
        ]
        .iter()
        .enumerate()
        .map(|(index, text)| word(text, index as f32 * 0.4, (index + 1) as f32 * 0.4, false))
        .collect::<Vec<_>>();

        let ready = buffer.push_final(&words, &options);
        assert!(!ready.is_empty());
        assert!(!buffer.is_empty());

        let mut cues = ready;
        cues.extend(buffer.flush(&options));
        let lines = cues
            .into_iter()
            .flat_map(|cue| cue.lines)
            .collect::<Vec<_>>();
        assert_eq!(
            lines.join(" "),
            "one two three four five six seven eight nine ten"
        );
        assert!(buffer.is_empty());
    }

    #[test]
    fn live_buffer_flushes_pending_text_at_session_end() {
        let mut buffer = LiveCaptionBuffer::default();
        let options = CueOptions::for_live(1040, 24, 2);

        assert!(
            buffer
                .push_final(&[word("Unfinished", 0.0, 0.5, false)], &options)
                .is_empty()
        );

        let cues = buffer.flush(&options);
        assert_eq!(cues.len(), 1);
        assert_eq!(cues[0].lines, vec!["Unfinished"]);
        assert!(buffer.is_empty());
    }
}
