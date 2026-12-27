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
    /// Cues whose formatting or text could not be carried over exactly (unsupported tags such
    /// as `<font>`, positioning data, literal `\N`, dropped control characters).
    pub lossy_cues: usize,
}

impl ConversionReport {
    /// True when nothing was lost or guessed: the only state in which a source may be deleted.
    pub fn is_lossless(&self) -> bool {
        self.cue_count > 0
            && self.dropped_cues == 0
            && self.lossy_cues == 0
            && !self.encoding_guessed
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

/// Converts one line of SRT cue text to ASS cue text.
///
/// - `<i>`, `<b>`, `<u>` become ASS override tags, `<br>` becomes a line break and every
///   other HTML tag is dropped. A lone `<` (as in "3 < 5") is ordinary text.
/// - Valid ASS override blocks already in the text (`{\an8}`, `{\pos(10,20)}`) are kept so
///   positioning still works. Any other brace is escaped so it displays as written.
/// - HTML entities (`&amp;`, `&lt;`, `&nbsp;`, `&#233;`...) are decoded once.
/// - Zero-width and byte-order-mark characters and control characters are removed, and
///   tabs and Unicode line separators are turned into a space and a line break.
///
/// Bidirectional marks and the zero-width (non-)joiners are kept: right-to-left and Indic
/// scripts need them.
pub fn strip_srt_html(text: &str) -> String {
    strip_srt_html_checked(text).0
}

/// Like [`strip_srt_html`], and also reports whether anything was changed in a way the ASS output
/// cannot represent (the text is then not an exact copy of the source).
pub fn strip_srt_html_checked(text: &str) -> (String, bool) {
    let mut lossy = false;
    static RE_TOKEN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)</?(?:i|b|u)\s*>|<br\s*/?>|</?[a-z][^<>]*>|\{\\[^{}]*\}").unwrap()
    });
    static RE_ENTITY: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"&(#[xX][0-9a-fA-F]{1,6}|#[0-9]{1,7}|amp|lt|gt|quot|apos|nbsp);").unwrap()
    });

    fn is_dropped(c: char) -> bool {
        matches!(c, '\u{200B}' | '\u{2060}' | '\u{FEFF}')
            || (c.is_control() && !matches!(c, '\t' | '\u{2028}' | '\u{2029}'))
    }

    fn plain(piece: &str, lossy: &mut bool) -> String {
        // A literal backslash code in the source would become a real line break or space.
        if piece.contains("\\N") || piece.contains("\\n") || piece.contains("\\h") {
            *lossy = true;
        }
        let decoded = RE_ENTITY.replace_all(piece, |caps: &regex::Captures| {
            let name = &caps[1];
            match name {
                "amp" => "&".to_string(),
                "lt" => "<".to_string(),
                "gt" => ">".to_string(),
                "quot" => "\"".to_string(),
                "apos" => "'".to_string(),
                "nbsp" => "\u{a0}".to_string(),
                _ => {
                    let code = match name.strip_prefix(['#']) {
                        Some(n) if n.starts_with(['x', 'X']) => u32::from_str_radix(&n[1..], 16),
                        Some(n) => n.parse::<u32>(),
                        None => unreachable!(),
                    };
                    match code.ok().and_then(char::from_u32) {
                        Some(c) => c.to_string(),
                        None => String::new(),
                    }
                }
            }
        });
        let mut out = String::with_capacity(decoded.len());
        for c in decoded.chars() {
            match c {
                '{' => out.push_str("\\{"),
                '}' => out.push_str("\\}"),
                '\t' => out.push(' '),
                '\u{2028}' | '\u{2029}' => out.push_str("\\N"),
                '\u{a0}' => out.push_str("\\h"),
                c if is_dropped(c) => {
                    if c != '\u{FEFF}' {
                        *lossy = true;
                    }
                }
                c => out.push(c),
            }
        }
        out
    }

    let mut out = String::with_capacity(text.len() + 16);
    let mut last = 0;
    for m in RE_TOKEN.find_iter(text) {
        out.push_str(&plain(&text[last..m.start()], &mut lossy));
        let tok = m.as_str();
        let lower = tok.to_ascii_lowercase();
        let compact: String = lower.chars().filter(|c| !c.is_whitespace()).collect();
        out.push_str(match compact.as_str() {
            "<i>" => "{\\i1}",
            "</i>" => "{\\i0}",
            "<b>" => "{\\b1}",
            "</b>" => "{\\b0}",
            "<u>" => "{\\u1}",
            "</u>" => "{\\u0}",
            "<br>" | "<br/>" => "\\N",
            _ if tok.starts_with('{') => tok,
            _ => {
                lossy = true;
                ""
            }
        });
        last = m.end();
    }
    out.push_str(&plain(&text[last..], &mut lossy));
    (out, lossy)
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
            let mut end_parts = end_raw.split_whitespace();
            let end_raw = end_parts.next()?;
            let has_positioning = end_parts.next().is_some();
            let start = parse_timestamp(start_raw)?;
            let end = parse_timestamp(end_raw)?;
            let mut lossy = has_positioning;
            let lines: Vec<String> = block[idx + 1..]
                .iter()
                .map(|l| {
                    let (text, l_lossy) = strip_srt_html_checked(l.trim_end());
                    lossy |= l_lossy;
                    text
                })
                .filter(|l| !l.trim().is_empty())
                .collect();
            if lines.is_empty() {
                return None;
            }
            Some((
                format!(
                    "Dialogue: 0,{},{},Default,,0,0,0,,{}\n",
                    start,
                    end,
                    lines.join("\\N")
                ),
                lossy,
            ))
        });

        match converted {
            Some((line, lossy)) => {
                out.push_str(&line);
                report.cue_count += 1;
                if lossy {
                    report.lossy_cues += 1;
                }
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

    fn cue(text: &str) -> String {
        let (ass, report) =
            srt_text_to_ass(&format!("1\n00:00:01,000 --> 00:00:02,000\n{text}\n"), None).unwrap();
        assert_eq!(report.cue_count, 1, "{text:?}");
        let line = ass.lines().find(|l| l.starts_with("Dialogue:")).unwrap();
        line.splitn(10, ',').nth(9).unwrap().to_string()
    }

    #[test]
    fn keeps_valid_override_blocks_and_escapes_stray_braces() {
        assert_eq!(cue("{\\an8}Top"), "{\\an8}Top");
        assert_eq!(cue("{\\pos(10,20)}Hi"), "{\\pos(10,20)}Hi");
        assert_eq!(cue("{\\an8\\i1}x"), "{\\an8\\i1}x");
        assert_eq!(cue("<i>{x}</i> {\\an8}"), "{\\i1}\\{x\\}{\\i0} {\\an8}");
        assert_eq!(cue("a { b } c"), "a \\{ b \\} c");
        assert_eq!(cue("{unclosed \\an8"), "\\{unclosed \\an8");
        assert_eq!(cue("{{\\an8}}"), "\\{{\\an8}\\}");
    }

    #[test]
    fn decodes_html_entities_once() {
        assert_eq!(cue("Tom &amp; Jerry"), "Tom & Jerry");
        assert_eq!(cue("&lt;b&gt;not bold&lt;/b&gt;"), "<b>not bold</b>");
        assert_eq!(cue("&amp;lt;"), "&lt;");
        assert_eq!(
            cue("caf&#233; &#xE9; &quot;q&quot; it&apos;s"),
            "caf\u{e9} \u{e9} \"q\" it's"
        );
        assert_eq!(cue("a&nbsp;b"), "a\\hb");
        assert_eq!(cue("&#123;x&#125;"), "\\{x\\}");
        assert_eq!(cue("&#0; &#xD800; &#1114112; ok"), "   ok");
        assert_eq!(cue("fish & chips &unknown; &"), "fish & chips &unknown; &");
    }

    #[test]
    fn lone_angle_brackets_are_text_and_unknown_tags_are_dropped() {
        assert_eq!(cue("3 < 5 and 7 > 2"), "3 < 5 and 7 > 2");
        assert_eq!(cue("<3 you"), "<3 you");
        assert_eq!(
            cue("<font color=\"#f00\">red</font> <FONT size=2>x</FONT>"),
            "red x"
        );
        assert_eq!(
            cue("<I>a</I><B>b</B>< u >c</u >"),
            "{\\i1}a{\\i0}{\\b1}b{\\b0}< u >c{\\u0}"
        );
        assert_eq!(cue("a<br>b<BR/>c<br />d"), "a\\Nb\\Nc\\Nd");
    }

    #[test]
    fn commas_and_backslashes_pass_through() {
        assert_eq!(cue("Well, yes, sure, \"ok\""), "Well, yes, sure, \"ok\"");
        assert_eq!(cue("a\\Nb \\h c"), "a\\Nb \\h c");
        assert_eq!(cue("C:\\Users\\x"), "C:\\Users\\x");
    }

    #[test]
    fn invisible_and_control_characters_are_removed() {
        assert_eq!(cue("a\u{200B}b\u{2060}c\u{FEFF}d"), "abcd");
        assert_eq!(cue("a\u{1}\u{7}\u{1B}b\u{7F}\u{85}c"), "abc");
        assert_eq!(cue("a\tb"), "a b");
        assert_eq!(cue("a\u{2028}b\u{2029}c"), "a\\Nb\\Nc");
        assert_eq!(cue("a\u{a0}b"), "a\\hb");
    }

    #[test]
    fn bidi_marks_and_joiners_are_kept() {
        let rtl = "\u{202B}\u{5E9}\u{5DC}\u{5D5}\u{5DD}\u{202C}\u{200F} \u{200E}x\u{2067}y\u{2069}";
        assert_eq!(cue(rtl), rtl);
        let joined = "\u{6A9}\u{200C}\u{6A9}\u{200D}";
        assert_eq!(cue(joined), joined);
    }

    #[test]
    fn invisible_only_cue_is_dropped() {
        let (_, report) =
            srt_text_to_ass("1\n00:00:01,000 --> 00:00:02,000\n\u{200B}\u{FEFF}\n", None).unwrap();
        assert_eq!((report.cue_count, report.dropped_cues), (0, 1));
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
