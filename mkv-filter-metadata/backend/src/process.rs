use std::path::Path;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_shell::ShellExt;

use crate::error::AppError;
use crate::models::{AppState, ConversionMode, VideoCodec};

/// Emoji markers the UI draws as icons, with the plain-text label saved in log files.
/// Longer forms (with the variation selector) come before their bare symbol.
const LOG_MARKER_LABELS: [(&str, &str); 12] = [
    ("\u{26A0}\u{FE0F}", "[WARNING]"),
    ("\u{26A0}", "[WARNING]"),
    ("\u{2705}", "[SUCCESS]"),
    ("\u{274C}", "[ERROR]"),
    ("\u{23ED}\u{FE0F}", "[SKIPPED]"),
    ("\u{23ED}", "[SKIPPED]"),
    ("\u{2139}\u{FE0F}", "[INFO]"),
    ("\u{2139}", "[INFO]"),
    ("\u{1F6D1}", "[STOPPED]"),
    ("\u{1F4CA}", "[METRICS]"),
    ("\u{1F6E1}\u{FE0F}", "[GUARD]"),
    ("\u{1F6E1}", "[GUARD]"),
];

/// Replaces emoji markers with text labels so saved and copied logs stay plain text.
/// The on-screen log keeps the original message and draws icons instead.
pub fn plain_log_line(message: &str) -> String {
    let mut line = message.to_string();
    for (marker, label) in LOG_MARKER_LABELS {
        line = line.replace(marker, label);
    }
    line
}

/// Writes a log message to the cached writer and emits it to the frontend.
/// The writer must be initialized via `initialize_session_log` before disk writes take effect.
pub fn append_log<R: tauri::Runtime>(app: &AppHandle<R>, message: impl AsRef<str>) {
    let msg = message.as_ref();
    if msg.contains("[ERROR]")
        || msg.contains("[FATAL]")
        || msg.contains("❌")
        || msg.contains("Error:")
    {
        tracing::error!("{}", msg);
    } else if msg.starts_with("---")
        || msg.starts_with("[")
        || msg.contains("Pipeline")
        || msg.contains("Session")
        || msg.contains("Scanned file total:")
    {
        tracing::info!("{}", msg);
    } else {
        tracing::trace!("{}", msg);
    }
    let state = app.state::<AppState>();
    if let Ok(guard) = state.log_tx.lock()
        && let Some(tx) = guard.as_ref()
    {
        let _ = tx.send(msg.to_string());
    }
    // Saved and copied logs are plain text: emoji markers become text labels.
    let file_msg = plain_log_line(msg);
    let msg = file_msg.as_str();
    if let Ok(mut guard) = state.log_writer.lock() {
        let mut rotate = false;
        if let Some(log) = guard.as_mut() {
            use std::io::Write;
            let line_len = msg.len() + 1; // +1 for \n
            if log.bytes_written + line_len > 10 * 1024 * 1024 {
                let _ = log.writer.flush();
                rotate = true;
            } else {
                let _ = writeln!(log.writer, "{}", msg);
                log.bytes_written += line_len;
            }
        }

        if rotate {
            drop(guard.take()); // Close the file handle
            if let Ok(log_dir) = app.path().app_log_dir() {
                let log_file = log_dir.join("session.log");
                let rot1 = log_dir.join("session.1.log");
                let rot2 = log_dir.join("session.2.log");
                let _ = std::fs::remove_file(&rot2);
                let _ = std::fs::rename(&rot1, &rot2);
                let _ = std::fs::rename(&log_file, &rot1);

                if let Ok(file) = std::fs::OpenOptions::new()
                    .create(true)
                    .write(true)
                    .truncate(true)
                    .open(&log_file)
                {
                    use std::io::Write;
                    let mut new_log = crate::models::SessionLog {
                        writer: std::io::BufWriter::new(file),
                        bytes_written: 0,
                    };
                    let _ = writeln!(new_log.writer, "--- LOG ROTATED ---");
                    let _ = writeln!(new_log.writer, "{}", msg);
                    new_log.bytes_written += 20 + msg.len() + 1;
                    *guard = Some(new_log);
                }
            }
        }
    }
}

/// Flushes the cached log writer to ensure all buffered data is written to disk.
/// Must be called before reading the log file directly.
pub fn flush_log_writer<R: tauri::Runtime>(app: &AppHandle<R>) {
    let state = app.state::<AppState>();
    if let Ok(mut guard) = state.log_writer.lock()
        && let Some(log) = guard.as_mut()
    {
        use std::io::Write;
        let _ = log.writer.flush();
    };
}

impl VideoCodec {
    /// Executes the `is_software` operation.
    pub fn is_software(&self) -> bool {
        matches!(self, VideoCodec::Libx264 | VideoCodec::Libx265)
    }

    /// Returns the hardware decode API to request, or `None` for software encoders.
    ///
    /// Software encoders do not need hardware decode. Passing `-hwaccel auto` for them
    /// crashed the bundled ffmpeg on machines where the auto-selected driver fails.
    pub fn get_hwaccel_api(&self) -> Option<&'static str> {
        match self {
            VideoCodec::HevcNvenc | VideoCodec::H264Nvenc | VideoCodec::Av1Nvenc => Some("cuda"),
            VideoCodec::HevcAmf | VideoCodec::H264Amf | VideoCodec::Av1Amf => Some("d3d11va"),
            VideoCodec::HevcQsv | VideoCodec::H264Qsv | VideoCodec::Av1Qsv => Some("qsv"),
            VideoCodec::HevcVideotoolbox | VideoCodec::H264Videotoolbox => Some("videotoolbox"),
            VideoCodec::Libx264 | VideoCodec::Libx265 => None,
        }
    }

    /// Executes the `get_hardware_args` operation.
    pub fn get_hardware_args(&self, preset: &crate::models::Preset, crf: &str) -> Vec<String> {
        let mapped_preset = preset.to_string();
        let mut args = vec!["-c:v".to_string(), self.to_string()];

        match self {
            VideoCodec::HevcNvenc | VideoCodec::H264Nvenc | VideoCodec::Av1Nvenc => {
                args.extend([
                    "-preset".to_string(),
                    mapped_preset,
                    "-cq".to_string(),
                    crf.to_string(),
                    "-b:v".to_string(),
                    "0".to_string(),
                ]);
            }
            VideoCodec::HevcAmf | VideoCodec::H264Amf | VideoCodec::Av1Amf => {
                args.extend([
                    "-usage".to_string(),
                    "transcoding".to_string(),
                    "-quality".to_string(),
                    mapped_preset,
                    "-rc".to_string(),
                    "cqp".to_string(),
                    "-qp_i".to_string(),
                    crf.to_string(),
                    "-qp_p".to_string(),
                    crf.to_string(),
                ]);
            }
            VideoCodec::HevcQsv | VideoCodec::H264Qsv | VideoCodec::Av1Qsv => {
                args.extend([
                    "-preset".to_string(),
                    mapped_preset,
                    "-q".to_string(),
                    crf.to_string(),
                ]);
            }
            VideoCodec::HevcVideotoolbox | VideoCodec::H264Videotoolbox => {
                args.extend(["-q:v".to_string(), crf.to_string()]);
            }
            VideoCodec::Libx264 | VideoCodec::Libx265 => {
                args.extend([
                    "-preset".to_string(),
                    mapped_preset,
                    "-crf".to_string(),
                    crf.to_string(),
                ]);
            }
        }
        args
    }
}

/// Generic parser used to break comma-separated strings (like extensions or languages) into arrays
pub fn parse_comma_list(raw: &str) -> Vec<String> {
    raw.split(',')
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .collect()
}

/// Executes the `normalize_lang` operation.
pub fn normalize_lang(tag: &str) -> &str {
    if tag.len() == 2 && tag.is_ascii() {
        let b0 = tag.as_bytes()[0].to_ascii_lowercase();
        let b1 = tag.as_bytes()[1].to_ascii_lowercase();
        match &[b0, b1] {
            b"en" => "eng",
            b"ja" => "jpn",
            b"zh" => "zho",
            b"fr" => "fra",
            b"de" => "deu",
            b"es" => "spa",
            b"ru" => "rus",
            b"it" => "ita",
            b"pt" => "por",
            b"ko" => "kor",
            b"ar" => "ara",
            b"hi" => "hin",
            b"bn" => "ben",
            b"pa" => "pan",
            b"te" => "tel",
            b"sv" => "swe",
            b"nl" => "nld",
            b"pl" => "pol",
            b"tr" => "tur",
            b"vi" => "vie",
            b"th" => "tha",
            b"id" => "ind",
            b"ms" => "msa",
            b"el" => "ell",
            b"cs" => "ces",
            b"da" => "dan",
            b"fi" => "fin",
            b"hu" => "hun",
            b"no" => "nor",
            b"ro" => "ron",
            b"sk" => "slk",
            b"uk" => "ukr",
            b"he" => "heb",
            _ => tag,
        }
    } else {
        tag
    }
}

/// Inspects collected stderr lines from an FFmpeg run and determines whether the failure
/// was caused by a subtitle codec being incompatible with the target container.
pub fn stderr_indicates_subtitle_incompatibility(logs: &[String]) -> bool {
    logs.iter().any(|l| {
        let l = l.to_lowercase();
        (l.contains("subtitle codec") && l.contains("not supported"))
            || (l.contains("could not write header")
                && (l.contains("subtitle") || l.contains("codec") || l.contains("muxer")))
            || (l.contains("function not implemented") && !l.contains("vf#"))
    })
}

#[derive(Debug, PartialEq)]
pub enum SubtitleCodec {
    Copy,
    Ass,
}

#[derive(Debug)]
pub struct ReencodeConfig<'a> {
    pub video_codec: &'a VideoCodec,
    pub preset: &'a crate::models::Preset,
    pub crf: &'a str,
}

#[derive(Debug)]
pub struct FfmpegJobConfig<'a> {
    pub input: &'a Path,
    pub output: &'a Path,
    pub subtitle_maps: &'a [String],
    pub mode: ConversionMode,
    pub subtitle_codec: SubtitleCodec,
    pub reencode: Option<ReencodeConfig<'a>>,
}

/// Builds the base ffmpeg arg list (maps + codec flags) for either reencode or remux mode.
pub fn build_ffmpeg_args(config: &FfmpegJobConfig) -> Vec<String> {
    let mut args = vec![
        "-y".to_string(),
        "-nostats".to_string(),
        "-progress".to_string(),
        "-".to_string(),
    ];

    // Dynamically inject the exact hardware acceleration framework needed for decoding
    if let ConversionMode::Reencode = config.mode
        && let Some(reencode) = &config.reencode
        && let Some(hwaccel) = reencode.video_codec.get_hwaccel_api()
    {
        args.extend(["-hwaccel".to_string(), hwaccel.to_string()]);
    }

    // Prevent FFmpeg from buffering massive amounts of RAM on corrupted inputs (e.g. Invalid NAL unit size)
    args.extend([
        crate::constants::FFMPEG_ARG_ANALYZEDURATION.to_string(),
        crate::constants::FFMPEG_ARG_100M.to_string(),
        crate::constants::FFMPEG_ARG_PROBESIZE.to_string(),
        crate::constants::FFMPEG_ARG_100M.to_string(),
    ]);

    args.extend([
        "-i".to_string(),
        config.input.to_string_lossy().into_owned(),
        "-map".to_string(),
        "0:V?".to_string(), // map all video safely (Capital V ignores cover arts)
        "-map".to_string(),
        "0:a?".to_string(), // map all audio safely
        "-map".to_string(),
        "0:t?".to_string(), // Keep attachments (fonts)
    ]);

    // Explicitly map exactly the subtitle IDs discovered by ffprobe
    for map in config.subtitle_maps {
        args.push("-map".to_string());
        args.push(map.clone());
    }

    match config.mode {
        ConversionMode::Reencode => {
            if let Some(reencode) = &config.reencode {
                let mut reencode_args = reencode
                    .video_codec
                    .get_hardware_args(reencode.preset, reencode.crf);

                // CRITICAL SAFETY CLAMP: Software encoders (libx264/libx265) will spawn threads
                // equal to logical cores by default. On high-end CPUs (24+ cores), this leads
                // to thermal runaway (100C+ temps) and massive RAM allocation (60GB+).
                // We restrict it to 6 threads per instance to prevent hardware damage/OOM.
                if reencode.video_codec.is_software() {
                    reencode_args.extend(["-threads".to_string(), "6".to_string()]);
                }

                reencode_args.extend(["-c:a".to_string(), "copy".to_string()]);
                args.extend(reencode_args);
            }
        }
        ConversionMode::Remux => {
            // Remux: explicitly copy video and audio streams only.
            args.extend([
                "-c:v".to_string(),
                "copy".to_string(),
                "-c:a".to_string(),
                "copy".to_string(),
            ]);
        }
    }

    let sub_codec_str = match config.subtitle_codec {
        SubtitleCodec::Copy => "copy",
        SubtitleCodec::Ass => "ass",
    };
    args.extend(["-c:s".to_string(), sub_codec_str.to_string()]);

    // Clear the title metadata from the output file, matching the Python script's
    args.extend(["-metadata".to_string(), "title=".to_string()]);

    // Prevent FFmpeg from buffering infinitely (eating 64GB+ RAM) on interleaved files
    args.extend([
        crate::constants::FFMPEG_ARG_MAX_MUXING_QUEUE_SIZE.to_string(),
        crate::constants::FFMPEG_ARG_4096.to_string(),
    ]);

    args.push(config.output.to_string_lossy().into_owned());
    args
}

/// Mimics the Python script's `get_matching_subtitle_maps` to extract exact numeric stream IDs using ffprobe
pub async fn get_matching_subtitle_maps<R: tauri::Runtime>(
    app: &AppHandle<R>,
    file_path: &Path,
    allowed_langs: &[String],
) -> Result<Vec<String>, AppError> {
    let shell = app.shell();
    let cmd = shell
        .sidecar(crate::constants::BINARY_FFPROBE)
        .map_err(|e| {
            AppError::Sidecar(format!(
                "Failed to initialize ffprobe sidecar configuration: {}",
                e
            ))
        })?
        .args([
            "-v",
            "error",
            "-select_streams",
            "s",
            "-show_entries",
            "stream=index:stream_tags=language",
            "-of",
            "csv=p=0",
            &file_path.to_string_lossy(),
        ]);

    let output = cmd
        .output()
        .await
        .map_err(|e| AppError::Sidecar(format!("ffprobe execution error: {}", e)))?;

    if !output.status.success() {
        let stderr_str = String::from_utf8_lossy(&output.stderr);
        let stderr_sanitized = stderr_str
            .lines()
            .map(|l| l.trim())
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>()
            .join(" | ");
        return Err(AppError::FfprobeFailed(format!(
            "ffprobe diagnostic failure: {}",
            stderr_sanitized
        )));
    }

    let stdout_str = String::from_utf8_lossy(&output.stdout);
    let mut maps = Vec::new();

    for line in stdout_str.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }

        let parts: Vec<&str> = line.split(',').collect();
        if parts.is_empty() {
            continue;
        }

        let index = parts[0].trim();

        // Treat missing language tag as 'und' (undetermined) just like the Python script
        let lang = if parts.len() > 1 {
            normalize_lang(parts[1].trim()).to_lowercase()
        } else {
            "und".to_string()
        };

        if allowed_langs.iter().any(|l| l == &lang) {
            maps.push(format!("0:{}", index));
        }
    }

    Ok(maps)
}

/// Log prefix for lines that explain a sidecar failure.
const FAILURE_LOG_PREFIX: &str = "  | [ERROR]";

/// Number of trailing stderr lines shown when a sidecar fails.
const FAILURE_STDERR_TAIL_LINES: usize = 5;

/// Builds the log lines that explain why a sidecar process failed: how it ended and
/// the last lines it wrote to stderr.
pub fn describe_sidecar_failure(
    tool: &str,
    code: Option<i32>,
    signal: Option<i32>,
    stderr: &[String],
) -> Vec<String> {
    let ended = match (code, signal) {
        (Some(code), _) => format!("exit code {}", code),
        (None, Some(signal)) => format!("signal {}", signal),
        (None, None) => "an unknown status".to_string(),
    };
    let mut lines = vec![format!(
        "{} {} ended with {}",
        FAILURE_LOG_PREFIX, tool, ended
    )];
    let start = stderr.len().saturating_sub(FAILURE_STDERR_TAIL_LINES);
    lines.extend(
        stderr[start..]
            .iter()
            .map(|line| format!("{}   {}", FAILURE_LOG_PREFIX, line)),
    );
    lines
}

/// Determines whether a log line from FFmpeg or mkvmerge should be classified as [ERROR].
pub fn is_error_line(line: &str) -> bool {
    let message = if line.starts_with('[') {
        line.find(']')
            .map(|i| line[i + 1..].trim_start())
            .unwrap_or(line)
    } else {
        line
    };

    let ml = message.to_lowercase();
    ml.starts_with("error")
        || ml.starts_with("invalid")
        || ml.starts_with("failed")
        || ml.starts_with("conversion failed")
        || ml.starts_with("task finished with error")
        || ml.starts_with("error sending frames")
}

/// Helper function to parse FFmpeg time format (HH:MM:SS.xx) into seconds.
pub fn parse_ffmpeg_time(time_str: &str) -> Option<f64> {
    let parts: Vec<&str> = time_str.split(':').collect();
    if parts.len() == 3 {
        let h: f64 = parts[0].parse().unwrap_or(0.0);
        let m: f64 = parts[1].parse().unwrap_or(0.0);
        let s: f64 = parts[2].parse().unwrap_or(0.0);
        Some(h * 3600.0 + m * 60.0 + s)
    } else {
        None
    }
}

// Lowers OS scheduling priority for a freshly spawned sidecar so it yields
// to foreground work instead of starving the whole machine. Best-effort -
// failures here are silently ignored, never block processing.
fn lower_process_priority(pid: u32) {
    // --- Windows -------------------------------------------------------------
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Threading::{
            BELOW_NORMAL_PRIORITY_CLASS, OpenProcess, PROCESS_SET_INFORMATION, SetPriorityClass,
        };
        unsafe {
            if let Ok(handle) = OpenProcess(PROCESS_SET_INFORMATION, false, pid) {
                // NOT PROCESS_MODE_BACKGROUND_BEGIN - that flag only works on
                // the calling process itself, not on a spawned child.
                let _ = SetPriorityClass(handle, BELOW_NORMAL_PRIORITY_CLASS);
                let _ = CloseHandle(handle);
            }
        }
    }

    // --- Unix (Linux + macOS): guaranteed POSIX baseline -------------------
    #[cfg(unix)]
    unsafe {
        // Nice value 10: below default (0), well below foreground apps.
        // setpriority() is standard POSIX, present in libc on every Unix
        // target - no syscall-table uncertainty. This alone measurably
        // reduces how aggressively ffmpeg competes for CPU, which indirectly
        // throttles how fast it can issue I/O too.
        libc::setpriority(libc::PRIO_PROCESS, pid as libc::id_t, 10);
    }

    // --- Linux: optional I/O-scheduler enhancement -----------------------
    // glibc ships no wrapper for ioprio_set - it must go through the raw
    // syscall. If `libc::SYS_ioprio_set` doesn't resolve on your toolchain,
    // delete this block; setpriority() above still does real work on its own.
    #[cfg(target_os = "linux")]
    unsafe {
        const IOPRIO_CLASS_BE: i64 = 2; // best-effort scheduling class
        const IOPRIO_LEVEL_LOWEST: i64 = 7; // 0 = highest, 7 = lowest
        const IOPRIO_WHO_PROCESS: i64 = 1;
        let ioprio = (IOPRIO_CLASS_BE << 13) | IOPRIO_LEVEL_LOWEST;
        libc::syscall(libc::SYS_ioprio_set, IOPRIO_WHO_PROCESS, pid as i64, ioprio);
    }
}

struct ChildGuard(Option<tauri_plugin_shell::process::CommandChild>);
impl Drop for ChildGuard {
    fn drop(&mut self) {
        if let Some(child) = self.0.take() {
            let _ = child.kill();
        }
    }
}

/// Directory name, inside the app's resource directory, that holds mkvmerge's shared libraries.
pub const MKVMERGE_LIBS_DIR: &str = "mkvmerge-libs";

/// Builds the `LD_LIBRARY_PATH` value that puts `libs_dir` ahead of any existing entries.
pub fn library_path_value(libs_dir: &Path, existing: Option<&str>) -> String {
    match existing.filter(|value| !value.is_empty()) {
        Some(value) => format!("{}:{}", libs_dir.display(), value),
        None => libs_dir.display().to_string(),
    }
}

/// Creates a sidecar command. On Linux, mkvmerge's bundled shared libraries are put on the
/// library search path, because the upstream binary's built-in RPATH points at a build machine.
/// (On macOS the libraries sit in `Contents/MacOS/libs`, which the binary already searches.)
pub fn sidecar_command<R: tauri::Runtime>(
    app: &AppHandle<R>,
    binary_name: &str,
) -> Result<tauri_plugin_shell::process::Command, tauri_plugin_shell::Error> {
    let cmd = app.shell().sidecar(binary_name)?;
    if cfg!(target_os = "linux") && binary_name == crate::constants::BINARY_MKVMERGE {
        let libs_dir = app
            .path()
            .resource_dir()
            .map(|dir| dir.join(MKVMERGE_LIBS_DIR));
        if let Ok(libs_dir) = libs_dir
            && libs_dir.is_dir()
        {
            let existing = std::env::var("LD_LIBRARY_PATH").ok();
            return Ok(cmd.env(
                "LD_LIBRARY_PATH",
                library_path_value(&libs_dir, existing.as_deref()),
            ));
        }
    }
    Ok(cmd)
}

/// Helper function to execute a sidecar command and handle its events.
pub async fn run_sidecar_command<R: tauri::Runtime>(
    app: &AppHandle<R>,
    state: &tauri::State<'_, AppState>,
    binary_name: &str,
    args: Vec<String>,
    _task_id: std::sync::Arc<std::path::PathBuf>,
    file_name: &str,
) -> Result<(bool, Vec<String>), AppError> {
    let is_mkvmerge = binary_name == crate::constants::BINARY_MKVMERGE;
    static FPS_REGEX: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let fps_regex = FPS_REGEX.get_or_init(|| regex::Regex::new(r"(\d+(?:\.\d+)?)\s+fps").unwrap());

    let cmd = sidecar_command(app, binary_name)
        .map_err(|e| AppError::Sidecar(format!("Failed generating sidecar configurations: {e}")))?
        .args(args);

    let (mut rx, child) = cmd.spawn().map_err(|e| {
        AppError::Sidecar(format!(
            "Failed allocating processing thread instance context: {e}"
        ))
    })?;

    let mut child_guard = ChildGuard(Some(child));
    lower_process_priority(child_guard.0.as_ref().unwrap().pid());

    let cancel_token = {
        let session = state.process.lock().await;
        session.cancel.clone()
    };

    let mut aborted_mid_stream = false;
    let mut file_success = false;
    let mut collected_stderr: Vec<String> = Vec::new();
    let mut total_duration_secs: Option<f64> = None;
    let mut video_fps: Option<f64> = None;
    let mut last_progress_emit = std::time::Instant::now();
    let mut last_error_log_emit = std::time::Instant::now();
    let app_handle_cloned = app.clone();
    let file_name_str = file_name.to_string();

    macro_rules! emit_progress_throttled {
        ($percent:expr) => {
            if last_progress_emit.elapsed().as_millis() >= 200 || $percent >= 100.0 {
                if let Err(e) = app_handle_cloned.emit(
                    crate::constants::EVENT_PROCESS_PROGRESS,
                    serde_json::json!({
                        "intra_progress": $percent,
                        "current_filename": &file_name_str
                    }),
                ) {
                    tracing::warn!("Failed to emit EVENT_PROCESS_PROGRESS: {}", e);
                }
                last_progress_emit = std::time::Instant::now();
            }
        };
    }

    loop {
        tokio::select! {
            _ = cancel_token.cancelled() => {
                aborted_mid_stream = true;
                break;
            }
            event_opt = rx.recv() => {
                let event = match event_opt {
                    Some(e) => e,
                    None => break,
                };

                match event {
            tauri_plugin_shell::process::CommandEvent::Stdout(line_bytes) => {
                let text = String::from_utf8_lossy(&line_bytes).into_owned();
                let mut sanitized = text.replace('\r', "\n");
                if is_mkvmerge {
                    sanitized = sanitized.replace("100%The cue", "100%\nThe cue");
                }

                for line in sanitized.lines() {
                    let t = line.trim();
                    if !t.is_empty() {
                        if !is_mkvmerge {
                            if let Some(time_str) = t.strip_prefix("out_time=") {
                                if time_str != "N/A"
                                    && let Some(secs) = parse_ffmpeg_time(time_str)
                                        && let Some(total_secs) = total_duration_secs {
                                            let mut percent = (secs / total_secs) * 100.0;
                                            if percent > 100.0 {
                                                percent = 100.0;
                                            }
                                            emit_progress_throttled!(percent);
                                        }
                                continue;
                            } else if t.contains('=') && !t.contains(' ') {
                                // Filter out other ffmpeg -progress stdout variables
                                continue;
                            }
                        } else {
                            if t.starts_with("#GUI#progress ") {
                                if let Some(percent_str) = t.strip_prefix("#GUI#progress ").and_then(|s| s.strip_suffix('%'))
                                    && let Ok(percent) = percent_str.parse::<f64>() {
                                        emit_progress_throttled!(percent);
                                    }
                                continue;
                            } else if t.starts_with("#GUI#") {
                                // Filter out other gui-mode tags
                                continue;
                            }
                        }

                        if is_error_line(t) && last_error_log_emit.elapsed().as_millis() >= 250 {
                            append_log(app, format!("  | [ERROR] {}", t));
                            last_error_log_emit = std::time::Instant::now();
                        }
                    }
                }
            }
            tauri_plugin_shell::process::CommandEvent::Stderr(line_bytes) => {
                let text = String::from_utf8_lossy(&line_bytes).into_owned();
                let sanitized = text.replace('\r', "\n");

                for line in sanitized.lines() {
                    let t = line.trim();
                    if !t.is_empty() {
                        if collected_stderr.len() < 2000 {
                            collected_stderr.push(t.to_string());
                        }

                        if total_duration_secs.is_none()
                            && t.starts_with("Duration:")
                            && let Some(dur_str) = t
                                .strip_prefix("Duration:")
                                .map(|s| s.trim())
                                .and_then(|s| s.split(',').next())
                        {
                            total_duration_secs = parse_ffmpeg_time(dur_str);
                        }

                        if video_fps.is_none()
                            && t.starts_with("Stream #")
                            && t.contains("Video:")
                            && let Some(caps) = fps_regex.captures(t)
                            && let Ok(fps) = caps[1].parse::<f64>()
                        {
                            // Handle 0 fps gracefully (disable intra-file progress instead of division by 0)
                            video_fps = Some(if fps > 0.0 { fps } else { -1.0 });
                        }

                        if let Some(total_secs) = total_duration_secs {
                            let mut current_secs: Option<f64> = None;

                            if let Some(time_idx) = t.find("time=") {
                                let time_sub = &t[time_idx + 5..];
                                if let Some(time_str) = time_sub.split_whitespace().next()
                                    && time_str != "N/A"
                                {
                                    current_secs = parse_ffmpeg_time(time_str);
                                }
                            }

                            // Fallback to frame= if time=N/A
                            if current_secs.is_none()
                                && let (Some(frame_idx), Some(fps)) = (t.find("frame="), video_fps)
                            {
                                let frame_sub = &t[frame_idx + 6..];
                                if let Some(frame_str) = frame_sub.split_whitespace().next()
                                    && let Ok(frames) = frame_str.parse::<f64>()
                                    && fps > 0.0
                                {
                                    current_secs = Some(frames / fps);
                                }
                            }

                            if let Some(secs) = current_secs {
                                let mut percent = (secs / total_secs) * 100.0;
                                if percent > 100.0 {
                                    percent = 100.0;
                                }
                                emit_progress_throttled!(percent);
                            }
                        }

                        if is_error_line(t) && last_error_log_emit.elapsed().as_millis() >= 250 {
                            append_log(app, format!("  | [ERROR] {}", t));
                            last_error_log_emit = std::time::Instant::now();
                        }
                    }
                }
            }
            tauri_plugin_shell::process::CommandEvent::Terminated(payload) => {
                let code = payload.code.unwrap_or(1);
                if code == 0 || (is_mkvmerge && code == 1) {
                    file_success = true;
                } else {
                    let tool_label = if is_mkvmerge { "mkvmerge" } else { "ffmpeg" };
                    for line in describe_sidecar_failure(
                        tool_label,
                        payload.code,
                        payload.signal,
                        &collected_stderr,
                    ) {
                        append_log(app, line);
                    }
                }
            }
            tauri_plugin_shell::process::CommandEvent::Error(err) => {
                append_log(app, format!("  | [FATAL] {}", err));
            }
            _ => {}
                }
            }
        }
    }

    if aborted_mid_stream || cancel_token.is_cancelled() {
        if let Some(child) = child_guard.0.take() {
            let _ = child.kill();
        }
        return Err(AppError::Aborted);
    }

    Ok((file_success, collected_stderr))
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_plain_log_line_replaces_markers_with_labels() {
        assert_eq!(
            super::plain_log_line("\u{2705} Success!"),
            "[SUCCESS] Success!"
        );
        assert_eq!(
            super::plain_log_line("  | [ERROR] \u{26A0}\u{FE0F} Stream copy failed"),
            "  | [ERROR] [WARNING] Stream copy failed"
        );
        assert_eq!(
            super::plain_log_line("\u{23ED}\u{FE0F} Skipping file"),
            "[SKIPPED] Skipping file"
        );
        assert_eq!(
            super::plain_log_line("\u{1F4CA} Session Metrics"),
            "[METRICS] Session Metrics"
        );
        assert_eq!(
            super::plain_log_line("\u{1F6D1} Stopped"),
            "[STOPPED] Stopped"
        );
        assert_eq!(super::plain_log_line("\u{274C} Failed"), "[ERROR] Failed");
        assert_eq!(super::plain_log_line("plain line"), "plain line");
    }

    #[test]
    fn test_library_path_value() {
        let dir = std::path::Path::new("/opt/app/mkvmerge-libs");
        assert_eq!(
            super::library_path_value(dir, None),
            "/opt/app/mkvmerge-libs"
        );
        assert_eq!(
            super::library_path_value(dir, Some("")),
            "/opt/app/mkvmerge-libs"
        );
        assert_eq!(
            super::library_path_value(dir, Some("/usr/local/lib")),
            "/opt/app/mkvmerge-libs:/usr/local/lib"
        );
    }

    use super::*;

    #[test]
    fn test_parse_comma_list() {
        assert_eq!(parse_comma_list("mkv, mp4, avi"), vec!["mkv", "mp4", "avi"]);
        assert_eq!(parse_comma_list(""), Vec::<String>::new());
        assert_eq!(parse_comma_list("MKV,,mp4"), vec!["mkv", "mp4"]);
    }

    #[test]
    fn test_parse_ffmpeg_time() {
        assert_eq!(parse_ffmpeg_time("00:00:00.00"), Some(0.0));
        assert_eq!(parse_ffmpeg_time("01:00:00.00"), Some(3600.0));
        assert_eq!(parse_ffmpeg_time("00:01:30.50"), Some(90.5));
        assert_eq!(parse_ffmpeg_time("invalid"), None);
    }

    #[test]
    fn test_stderr_indicates_subtitle_incompatibility() {
        let logs_ok = vec!["frame=123 fps=30".to_string()];
        assert!(!stderr_indicates_subtitle_incompatibility(&logs_ok));

        let logs_err = vec!["Subtitle codec not supported".to_string()];
        assert!(stderr_indicates_subtitle_incompatibility(&logs_err));

        let logs_err2 = vec![
            "could not write header for output file #0 (incorrect codec parameters ?)".to_string(),
        ];
        assert!(stderr_indicates_subtitle_incompatibility(&logs_err2));
    }

    #[test]
    fn test_normalize_lang() {
        assert_eq!(normalize_lang("en"), "eng");
        assert_eq!(normalize_lang("EN"), "eng");
        assert_eq!(normalize_lang("ja"), "jpn");
        assert_eq!(normalize_lang("eng"), "eng");
        assert_eq!(normalize_lang("unknown"), "unknown");
    }

    #[test]
    fn test_error_line_detection() {
        assert!(is_error_line("Error opening file"));

        let lines = describe_sidecar_failure(
            "ffmpeg",
            None,
            Some(11),
            &(1..=8).map(|n| format!("line {}", n)).collect::<Vec<_>>(),
        );
        assert_eq!(lines[0], "  | [ERROR] ffmpeg ended with signal 11");
        assert_eq!(lines.len(), 1 + FAILURE_STDERR_TAIL_LINES);
        assert_eq!(lines.last().unwrap(), "  | [ERROR]   line 8");
        let coded = describe_sidecar_failure("mkvmerge", Some(2), None, &[]);
        assert_eq!(coded, vec!["  | [ERROR] mkvmerge ended with exit code 2"]);
        assert!(!is_error_line("frame= 123 fps=30"));
    }

    #[test]
    fn test_build_ffmpeg_args() {
        let config = FfmpegJobConfig {
            input: Path::new("in.mkv"),
            output: Path::new("out.mkv"),
            subtitle_maps: &["0:2".to_string()],
            mode: ConversionMode::Remux,
            subtitle_codec: SubtitleCodec::Copy,
            reencode: None,
        };
        let args = build_ffmpeg_args(&config);
        assert!(args.contains(&"-c:v".to_string()));
        assert!(args.contains(&"copy".to_string()));

        let reencode_config = FfmpegJobConfig {
            input: Path::new("in.mkv"),
            output: Path::new("out.mkv"),
            subtitle_maps: &[],
            mode: ConversionMode::Reencode,
            subtitle_codec: SubtitleCodec::Ass,
            reencode: Some(ReencodeConfig {
                video_codec: &crate::models::VideoCodec::Libx265,
                preset: &crate::models::Preset::Fast,
                crf: "20",
            }),
        };
        let args2 = build_ffmpeg_args(&reencode_config);
        assert!(args2.contains(&"-c:v".to_string()));
        assert!(args2.contains(&"libx265".to_string()));
        assert!(
            !args2.contains(&"-hwaccel".to_string()),
            "software encoders must not request hardware decode"
        );

        let nvenc_config = FfmpegJobConfig {
            input: Path::new("in.mkv"),
            output: Path::new("out.mkv"),
            subtitle_maps: &[],
            mode: ConversionMode::Reencode,
            subtitle_codec: SubtitleCodec::Ass,
            reencode: Some(ReencodeConfig {
                video_codec: &crate::models::VideoCodec::HevcNvenc,
                preset: &crate::models::Preset::P4,
                crf: "23",
            }),
        };
        let nvenc_args = build_ffmpeg_args(&nvenc_config);
        let hw_index = nvenc_args.iter().position(|a| a == "-hwaccel").unwrap();
        assert_eq!(nvenc_args[hw_index + 1], "cuda");
        assert!(args2.contains(&"-preset".to_string()));
        assert!(args2.contains(&"fast".to_string()));
        assert!(args2.contains(&"-crf".to_string()));
        assert!(args2.contains(&"20".to_string()));
    }

    #[test]
    fn test_video_codec_methods() {
        use crate::models::{Preset, VideoCodec};

        // is_software
        assert!(VideoCodec::Libx264.is_software());
        assert!(!VideoCodec::HevcNvenc.is_software());

        // get_hwaccel_api
        assert_eq!(VideoCodec::HevcNvenc.get_hwaccel_api(), Some("cuda"));
        assert_eq!(VideoCodec::H264Amf.get_hwaccel_api(), Some("d3d11va"));
        assert_eq!(VideoCodec::Av1Qsv.get_hwaccel_api(), Some("qsv"));
        assert_eq!(
            VideoCodec::HevcVideotoolbox.get_hwaccel_api(),
            Some("videotoolbox")
        );
        assert_eq!(VideoCodec::Libx265.get_hwaccel_api(), None);
        assert_eq!(VideoCodec::Libx264.get_hwaccel_api(), None);

        // get_hardware_args
        let nvenc_args = VideoCodec::HevcNvenc.get_hardware_args(&Preset::P4, "23");
        assert!(nvenc_args.contains(&"-cq".to_string()));
        assert!(nvenc_args.contains(&"23".to_string()));

        let amf_args = VideoCodec::H264Amf.get_hardware_args(&Preset::Quality, "22");
        assert!(amf_args.contains(&"-rc".to_string()));
        assert!(amf_args.contains(&"cqp".to_string()));

        let qsv_args = VideoCodec::Av1Qsv.get_hardware_args(&Preset::Default, "24");
        assert!(qsv_args.contains(&"-q".to_string()));
        assert!(qsv_args.contains(&"24".to_string()));

        let vt_args = VideoCodec::HevcVideotoolbox.get_hardware_args(&Preset::Default, "25");
        assert!(vt_args.contains(&"-q:v".to_string()));
        assert!(vt_args.contains(&"25".to_string()));
    }
}
