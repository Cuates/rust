//! SRT → ASS conversion engine shared by the embedded and loose pipelines.
//!
//! Everything here is pure (no Tauri types), so it is unit-testable on every platform.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::sync::atomic::{AtomicU64, Ordering};

use regex::Regex;
use tokio_util::sync::CancellationToken;

/// How many cues are converted between two cancellation checks.
const CANCEL_CHECK_INTERVAL: usize = 64;

/// Name of the hidden per-folder directory used for intermediate output.
pub const TMP_DIR_NAME: &str = ".processing_tmp";

/// What happened while converting one SRT file.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ConversionReport {
    /// Cues written to the ASS output.
    pub cue_count: usize,
    /// Blocks that looked like content but could not be converted (bad timestamps, no text, no timing line).
    pub dropped_cues: usize,
    /// The input was not valid UTF-8 or UTF-16, so Windows-1252 was assumed.
    pub encoding_guessed: bool,
}

impl ConversionReport {
    /// True when nothing was lost or guessed: the only state in which a source may be deleted.
    pub fn is_lossless(&self) -> bool {
        self.cue_count > 0 && self.dropped_cues == 0 && !self.encoding_guessed
    }
}

fn interrupted() -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::Interrupted, "conversion cancelled")
}

fn check_cancel(cancel: Option<&CancellationToken>) -> std::io::Result<()> {
    if cancel.is_some_and(CancellationToken::is_cancelled) {
        Err(interrupted())
    } else {
        Ok(())
    }
}

// -----------------------------------------------------------------------------
// Decoding
// -----------------------------------------------------------------------------

/// Decodes raw SRT bytes to text.
///
/// Order: UTF-8 BOM, UTF-16 BOMs, plain UTF-8, then Windows-1252 as a last resort.
/// The returned flag is true only when the encoding was a guess (the last resort,
/// or a UTF-16 file with invalid sequences).
pub fn decode_srt_bytes(bytes: &[u8]) -> (String, bool) {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return match std::str::from_utf8(rest) {
            Ok(s) => (s.to_string(), false),
            Err(_) => (encoding_rs::WINDOWS_1252.decode(rest).0.into_owned(), true),
        };
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        let (text, had_errors) = encoding_rs::UTF_16LE.decode_without_bom_handling(rest);
        return (text.into_owned(), had_errors);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        let (text, had_errors) = encoding_rs::UTF_16BE.decode_without_bom_handling(rest);
        return (text.into_owned(), had_errors);
    }
    match std::str::from_utf8(bytes) {
        Ok(s) => (s.to_string(), false),
        Err(_) => (encoding_rs::WINDOWS_1252.decode(bytes).0.into_owned(), true),
    }
}

// -----------------------------------------------------------------------------
// Text and timestamp helpers
// -----------------------------------------------------------------------------

/// Converts SRT inline markup to ASS override tags and drops any other tag.
pub fn strip_srt_html(text: &str) -> String {
    static RE_ITALIC_OPEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)<i>").unwrap());
    static RE_ITALIC_CLOSE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)</i>").unwrap());
    static RE_BOLD_OPEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)<b>").unwrap());
    static RE_BOLD_CLOSE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)</b>").unwrap());
    static RE_UNDERLINE_OPEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)<u>").unwrap());
    static RE_UNDERLINE_CLOSE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)</u>").unwrap());
    static RE_REMAINING_TAGS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]+>").unwrap());

    let s = RE_ITALIC_OPEN.replace_all(text, "{\\i1}");
    let s = RE_ITALIC_CLOSE.replace_all(&s, "{\\i0}");
    let s = RE_BOLD_OPEN.replace_all(&s, "{\\b1}");
    let s = RE_BOLD_CLOSE.replace_all(&s, "{\\b0}");
    let s = RE_UNDERLINE_OPEN.replace_all(&s, "{\\u1}");
    let s = RE_UNDERLINE_CLOSE.replace_all(&s, "{\\u0}");
    RE_REMAINING_TAGS.replace_all(&s, "").to_string()
}

/// Escapes literal braces so they are not read as ASS override blocks.
pub fn escape_ass_braces(text: &str) -> String {
    text.replace('{', "\\{").replace('}', "\\}")
}

/// Loose timestamp formatter kept for compatibility: `01:23:45,678` becomes `1:23:45.67`.
/// Anything it cannot read is returned unchanged.
pub fn format_srt_time_to_ass(srt_time: &str) -> String {
    let srt_time = srt_time.trim();

    if let Some((time_part, ms_str)) = srt_time.split_once(',') {
        let parts: Vec<&str> = time_part.split(':').collect();
        if parts.len() == 3 {
            let hours = parts[0].parse::<u32>().unwrap_or(0);
            let minutes = parts[1];
            let seconds = parts[2];
            let centiseconds = ms_str.get(..2).unwrap_or("00");
            return format!("{}:{}:{}.{}", hours, minutes, seconds, centiseconds);
        }
    }

    srt_time.to_string()
}

/// Strictly parses an SRT timestamp (`HH:MM:SS,mmm`, `.` also accepted) into ASS form (`H:MM:SS.cc`).
fn parse_timestamp(raw: &str) -> Option<String> {
    static RE_TIME: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^(\d{1,3}):(\d{1,2}):(\d{1,2})(?:[,.](\d{1,3}))?$").unwrap());
    let caps = RE_TIME.captures(raw.trim())?;
    let hours: u32 = caps[1].parse().ok()?;
    let minutes: u32 = caps[2].parse().ok()?;
    let seconds: u32 = caps[3].parse().ok()?;
    if minutes > 59 || seconds > 59 {
        return None;
    }
    let millis: u32 = match caps.get(4) {
        Some(m) => {
            let s = m.as_str();
            // "5" means 500 ms, "05" means 50 ms.
            format!("{s:0<3}").parse().ok()?
        }
        None => 0,
    };
    Some(format!(
        "{}:{:02}:{:02}.{:02}",
        hours,
        minutes,
        seconds,
        millis / 10
    ))
}

// -----------------------------------------------------------------------------
// ASS generation
// -----------------------------------------------------------------------------

const ASS_HEADER: &str = "[Script Info]\n\
ScriptType: v4.00+\n\
WrapStyle: 0\n\
ScaledBorderAndShadow: yes\n\
\n\
[V4+ Styles]\n\
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, \
Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, \
Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\n\
Style: Default,Trebuchet MS,20,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,\
0,0,0,0,100,100,0,0,1,1.0,1.0,2,10,10,10,1\n\
\n\
[Events]\n\
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n";

/// Converts decoded SRT text to a complete ASS document.
///
/// The text is split into blank-line separated blocks. A block is a cue when it has a
/// `-->` line (in its first two lines) with two valid timestamps and at least one text line.
/// Any other non-blank block counts as a dropped cue.
pub fn srt_text_to_ass(
    text: &str,
    cancel: Option<&CancellationToken>,
) -> std::io::Result<(String, ConversionReport)> {
    let normalized = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let normalized = normalized.replace('\r', "\n");

    let mut out = String::with_capacity(ASS_HEADER.len() + normalized.len() * 2);
    out.push_str(ASS_HEADER);

    let mut report = ConversionReport::default();
    let mut block: Vec<&str> = Vec::new();
    let mut blocks_seen = 0usize;

    let flush = |block: &mut Vec<&str>,
                 out: &mut String,
                 report: &mut ConversionReport,
                 blocks_seen: &mut usize|
     -> std::io::Result<()> {
        if block.is_empty() {
            return Ok(());
        }
        if blocks_seen.is_multiple_of(CANCEL_CHECK_INTERVAL) {
            check_cancel(cancel)?;
        }
        *blocks_seen += 1;

        let time_idx = block.iter().take(2).position(|l| l.contains("-->"));
        let converted = time_idx.and_then(|idx| {
            let (start_raw, end_raw) = block[idx].split_once("-->")?;
            // Positioning data may follow the end time ("00:00:02,000 X1:0 X2:9").
            let end_raw = end_raw.split_whitespace().next()?;
            let start = parse_timestamp(start_raw)?;
            let end = parse_timestamp(end_raw)?;
            let lines: Vec<String> = block[idx + 1..]
                .iter()
                .map(|l| strip_srt_html(&escape_ass_braces(l.trim_end())))
                .filter(|l| !l.trim().is_empty())
                .collect();
            if lines.is_empty() {
                return None;
            }
            Some(format!(
                "Dialogue: 0,{},{},Default,,0,0,0,,{}\n",
                start,
                end,
                lines.join("\\N")
            ))
        });

        match converted {
            Some(line) => {
                out.push_str(&line);
                report.cue_count += 1;
            }
            None => report.dropped_cues += 1,
        }
        block.clear();
        Ok(())
    };

    for line in normalized.lines() {
        if line.trim().is_empty() {
            flush(&mut block, &mut out, &mut report, &mut blocks_seen)?;
        } else {
            block.push(line);
        }
    }
    flush(&mut block, &mut out, &mut report, &mut blocks_seen)?;

    Ok((out, report))
}

/// Reads an SRT file, decodes it and converts it. Returns the ASS text and the report.
pub fn convert_srt_file_to_string(
    input_path: &Path,
    cancel: Option<&CancellationToken>,
) -> std::io::Result<(String, ConversionReport)> {
    check_cancel(cancel)?;
    let bytes = std::fs::read(input_path)?;
    let (text, guessed) = decode_srt_bytes(&bytes);
    let (ass, mut report) = srt_text_to_ass(&text, cancel)?;
    report.encoding_guessed = guessed;
    Ok((ass, report))
}

/// Non-atomic conversion used by the embedded pipeline until it moves to `write_ass_atomic`.
/// Returns whether at least one cue was written.
pub fn convert_srt_to_ass(input_path: &Path, output_path: &Path) -> std::io::Result<bool> {
    let (ass, report) = convert_srt_file_to_string(input_path, None)?;
    std::fs::write(output_path, ass)?;
    Ok(report.cue_count > 0)
}

// -----------------------------------------------------------------------------
// Atomic writing
// -----------------------------------------------------------------------------

static PART_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Builds a unique temporary path `<tmp_dir>/<stem>.<id>.part` for a final output path.
pub fn new_part_path(tmp_dir: &Path, final_path: &Path) -> PathBuf {
    let stem = final_path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "output".to_string());
    let id = PART_COUNTER.fetch_add(1, Ordering::Relaxed);
    tmp_dir.join(format!("{}.{}-{}.part", stem, std::process::id(), id))
}

/// Converts `input` and publishes the result at `final_path` using a temporary file and a rename.
///
/// A final file is only ever created from a complete, flushed write containing at least one cue.
/// With zero cues, or on any error or cancellation, no final file is touched and the
/// temporary file is removed.
pub fn write_ass_atomic(
    input: &Path,
    final_path: &Path,
    tmp_dir: &Path,
    cancel: Option<&CancellationToken>,
) -> std::io::Result<ConversionReport> {
    let part = new_part_path(tmp_dir, final_path);
    write_ass_atomic_with_part(input, final_path, &part, cancel)
}

/// Like `write_ass_atomic`, with a caller-chosen temporary path (so it can be tracked for cleanup).
pub fn write_ass_atomic_with_part(
    input: &Path,
    final_path: &Path,
    part_path: &Path,
    cancel: Option<&CancellationToken>,
) -> std::io::Result<ConversionReport> {
    let (ass, report) = convert_srt_file_to_string(input, cancel)?;
    if report.cue_count == 0 {
        return Ok(report);
    }

    let result = (|| -> std::io::Result<()> {
        if let Some(parent) = part_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut file = std::fs::File::create(part_path)?;
        file.write_all(ass.as_bytes())?;
        file.flush()?;
        file.sync_all()?;
        drop(file);
        check_cancel(cancel)?;
        std::fs::rename(part_path, final_path)
    })();

    match result {
        Ok(()) => Ok(report),
        Err(e) => {
            let _ = std::fs::remove_file(part_path);
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIMPLE: &str =
        "1\n00:00:01,000 --> 00:00:02,500\nHello\n\n2\n00:00:03,000 --> 00:00:04,000\nWorld\n";

    fn write(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
        let p = dir.join(name);
        std::fs::write(&p, bytes).unwrap();
        p
    }

    #[test]
    fn decodes_plain_utf8() {
        let (t, guessed) = decode_srt_bytes("héllo".as_bytes());
        assert_eq!(t, "héllo");
        assert!(!guessed);
    }

    #[test]
    fn strips_utf8_bom() {
        let mut b = vec![0xEF, 0xBB, 0xBF];
        b.extend_from_slice(b"abc");
        let (t, guessed) = decode_srt_bytes(&b);
        assert_eq!(t, "abc");
        assert!(!guessed);
    }

    #[test]
    fn decodes_utf16_le_and_be_by_bom() {
        let mut le = vec![0xFF, 0xFE];
        let mut be = vec![0xFE, 0xFF];
        for u in "añb".encode_utf16() {
            le.extend_from_slice(&u.to_le_bytes());
            be.extend_from_slice(&u.to_be_bytes());
        }
        assert_eq!(decode_srt_bytes(&le), ("añb".to_string(), false));
        assert_eq!(decode_srt_bytes(&be), ("añb".to_string(), false));
    }

    #[test]
    fn falls_back_to_windows_1252_and_flags_it() {
        // "café" in Windows-1252: 0xE9 is invalid UTF-8 here.
        let (t, guessed) = decode_srt_bytes(&[b'c', b'a', b'f', 0xE9]);
        assert_eq!(t, "café");
        assert!(guessed);
    }

    #[test]
    fn converts_simple_srt() {
        let (ass, report) = srt_text_to_ass(SIMPLE, None).unwrap();
        assert!(ass.contains("Dialogue: 0,0:00:01.00,0:00:02.50,Default,,0,0,0,,Hello\n"));
        assert!(ass.contains("Dialogue: 0,0:00:03.00,0:00:04.00,Default,,0,0,0,,World\n"));
        assert_eq!(report.cue_count, 2);
        assert_eq!(report.dropped_cues, 0);
        assert!(report.is_lossless());
    }

    #[test]
    fn handles_crlf_cr_and_bom_char() {
        let crlf = SIMPLE.replace('\n', "\r\n");
        assert_eq!(srt_text_to_ass(&crlf, None).unwrap().1.cue_count, 2);
        let cr = SIMPLE.replace('\n', "\r");
        assert_eq!(srt_text_to_ass(&cr, None).unwrap().1.cue_count, 2);
        let bom = format!("\u{feff}{SIMPLE}");
        assert_eq!(srt_text_to_ass(&bom, None).unwrap().1.cue_count, 2);
    }

    #[test]
    fn multiline_cue_joins_with_ass_newline() {
        let (ass, _) = srt_text_to_ass("1\n00:00:01,000 --> 00:00:02,000\nA\nB\n", None).unwrap();
        assert!(ass.contains(",,A\\NB\n"));
    }

    #[test]
    fn escapes_literal_braces_but_keeps_converted_tags() {
        let (ass, _) = srt_text_to_ass(
            "1\n00:00:01,000 --> 00:00:02,000\n<i>{x}</i> {\\an8}\n",
            None,
        )
        .unwrap();
        assert!(ass.contains(",,{\\i1}\\{x\\}{\\i0} \\{\\an8\\}\n"), "{ass}");
    }

    #[test]
    fn accepts_dot_separator_short_millis_and_position_suffix() {
        let (ass, report) =
            srt_text_to_ass("1\n00:00:01.5 --> 00:00:02,05 X1:0 X2:9\nHi\n", None).unwrap();
        assert!(ass.contains("Dialogue: 0,0:00:01.50,0:00:02.05,"));
        assert_eq!(report.cue_count, 1);
    }

    #[test]
    fn cue_without_index_line_is_accepted() {
        let (_, report) = srt_text_to_ass("00:00:01,000 --> 00:00:02,000\nHi\n", None).unwrap();
        assert_eq!(report.cue_count, 1);
        assert_eq!(report.dropped_cues, 0);
    }

    #[test]
    fn malformed_blocks_are_counted_as_dropped() {
        let srt = "1\n00:00:01,000 --> 00:00:02,000\nOk\n\n2\n99:99:99,000 --> 00:00:04,000\nBad time\n\n3\n00:00:05,000 --> 00:00:06,000\n\n\nstray text\n";
        let (_, report) = srt_text_to_ass(srt, None).unwrap();
        assert_eq!(report.cue_count, 1);
        assert_eq!(report.dropped_cues, 3);
        assert!(!report.is_lossless());
    }

    #[test]
    fn empty_input_has_no_cues() {
        let (ass, report) = srt_text_to_ass("", None).unwrap();
        assert_eq!(report.cue_count, 0);
        assert_eq!(report.dropped_cues, 0);
        assert!(!report.is_lossless());
        assert!(ass.starts_with("[Script Info]"));
    }

    #[test]
    fn cancellation_interrupts_conversion() {
        let token = CancellationToken::new();
        token.cancel();
        let err = srt_text_to_ass(SIMPLE, Some(&token)).unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::Interrupted);
    }

    #[test]
    fn cancellation_mid_conversion_is_noticed() {
        // More cues than the check interval, with the token cancelled before the call.
        let mut srt = String::new();
        for i in 0..(CANCEL_CHECK_INTERVAL * 3) {
            srt.push_str(&format!(
                "{}\n00:00:01,000 --> 00:00:02,000\nline {}\n\n",
                i + 1,
                i
            ));
        }
        let token = CancellationToken::new();
        assert!(srt_text_to_ass(&srt, Some(&token)).is_ok());
        token.cancel();
        assert!(srt_text_to_ass(&srt, Some(&token)).is_err());
    }

    #[test]
    fn atomic_write_publishes_file_and_leaves_no_part() {
        let dir = tempfile::tempdir().unwrap();
        let input = write(dir.path(), "a.srt", SIMPLE.as_bytes());
        let final_path = dir.path().join("a.ass");
        let tmp = dir.path().join(TMP_DIR_NAME);

        let report = write_ass_atomic(&input, &final_path, &tmp, None).unwrap();
        assert_eq!(report.cue_count, 2);
        assert!(final_path.exists());
        assert_eq!(std::fs::read_dir(&tmp).unwrap().count(), 0);
        assert!(
            std::fs::read_to_string(&final_path)
                .unwrap()
                .contains("Hello")
        );
    }

    #[test]
    fn atomic_write_replaces_existing_file() {
        let dir = tempfile::tempdir().unwrap();
        let input = write(dir.path(), "a.srt", SIMPLE.as_bytes());
        let final_path = write(dir.path(), "a.ass", b"old");
        write_ass_atomic(&input, &final_path, &dir.path().join(TMP_DIR_NAME), None).unwrap();
        assert!(
            std::fs::read_to_string(&final_path)
                .unwrap()
                .contains("Hello")
        );
    }

    #[test]
    fn zero_cues_creates_no_final_file() {
        let dir = tempfile::tempdir().unwrap();
        let input = write(dir.path(), "a.srt", b"not a subtitle file");
        let final_path = dir.path().join("a.ass");
        let tmp = dir.path().join(TMP_DIR_NAME);

        let report = write_ass_atomic(&input, &final_path, &tmp, None).unwrap();
        assert_eq!(report.cue_count, 0);
        assert!(!final_path.exists());
        assert!(!tmp.exists() || std::fs::read_dir(&tmp).unwrap().count() == 0);
    }

    #[test]
    fn cancelled_write_leaves_existing_output_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let input = write(dir.path(), "a.srt", SIMPLE.as_bytes());
        let final_path = write(dir.path(), "a.ass", b"keep me");
        let tmp = dir.path().join(TMP_DIR_NAME);
        let token = CancellationToken::new();
        token.cancel();

        let err = write_ass_atomic(&input, &final_path, &tmp, Some(&token)).unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::Interrupted);
        assert_eq!(std::fs::read(&final_path).unwrap(), b"keep me");
        assert!(!tmp.exists() || std::fs::read_dir(&tmp).unwrap().count() == 0);
    }

    #[test]
    fn failed_publish_removes_part_file() {
        let dir = tempfile::tempdir().unwrap();
        let input = write(dir.path(), "a.srt", SIMPLE.as_bytes());
        // The final path is an existing directory, so the rename must fail.
        let final_path = dir.path().join("a.ass");
        std::fs::create_dir(&final_path).unwrap();
        let tmp = dir.path().join(TMP_DIR_NAME);

        assert!(write_ass_atomic(&input, &final_path, &tmp, None).is_err());
        assert_eq!(std::fs::read_dir(&tmp).unwrap().count(), 0);
    }

    #[test]
    fn part_paths_are_unique() {
        let tmp = Path::new("t");
        let f = Path::new("x/a.ass");
        assert_ne!(new_part_path(tmp, f), new_part_path(tmp, f));
    }

    #[test]
    fn utf16_file_is_converted_to_utf8_output() {
        let dir = tempfile::tempdir().unwrap();
        let mut bytes = vec![0xFF, 0xFE];
        for u in SIMPLE.encode_utf16() {
            bytes.extend_from_slice(&u.to_le_bytes());
        }
        let input = write(dir.path(), "a.srt", &bytes);
        let (ass, report) = convert_srt_file_to_string(&input, None).unwrap();
        assert!(ass.contains("Hello"));
        assert!(report.is_lossless());
    }

    #[test]
    fn guessed_encoding_is_reported_and_not_lossless() {
        let dir = tempfile::tempdir().unwrap();
        let mut bytes = b"1\n00:00:01,000 --> 00:00:02,000\ncaf".to_vec();
        bytes.push(0xE9);
        bytes.extend_from_slice(b"\n");
        let input = write(dir.path(), "a.srt", &bytes);
        let (ass, report) = convert_srt_file_to_string(&input, None).unwrap();
        assert!(ass.contains("café"));
        assert!(report.encoding_guessed);
        assert!(!report.is_lossless());
    }
}
