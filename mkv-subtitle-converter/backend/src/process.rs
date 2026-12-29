use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_shell::ShellExt;
use tauri_plugin_shell::process::CommandEvent;

/// Tauri event emitted for each log line sent to the frontend terminal.
pub const EVENT_PROCESS_LOG: &str = "process-log";

use crate::error::AppError;
use crate::models::{AppState, IpcPayloadData, SourceKind, SubtitleMetadata};
use crate::subtitle::{new_part_path, write_ass_atomic_with_part};
use crate::work::Resolution;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileOutcome {
    HistorySkipped,
    /// Every output already existed and the Skip policy left it alone.
    ExistingSkipped,
    NoTracks,
    Processed,
}

// -----------------------------------------------------------------------------
// Logging Infrastructure
// -----------------------------------------------------------------------------

pub fn append_log<R: tauri::Runtime>(app: &AppHandle<R>, message: impl AsRef<str>) {
    let msg = message.as_ref();

    if msg.contains("[ERROR]") || msg.contains("[FATAL]") || msg.contains('❌') {
        tracing::error!("{}", msg);
    } else if msg.starts_with("---")
        || msg.starts_with('[')
        || msg.contains("Pipeline")
        || msg.contains("Analysis complete")
        || msg.contains("Initializing")
    {
        tracing::info!("{}", msg);
    } else {
        tracing::trace!("{}", msg);
    }

    let _ = app.emit(EVENT_PROCESS_LOG, msg);

    let state = app.state::<AppState>();
    if let Ok(mut guard) = state.log_writer.lock() {
        let mut rotate = false;
        if let Some(log) = guard.as_mut() {
            let line_len = msg.len() + 1;
            if log.bytes_written + line_len > 10 * 1024 * 1024 {
                let _ = log.writer.flush();
                rotate = true;
            } else {
                let _ = writeln!(log.writer, "{}", msg);
                log.bytes_written += line_len;
            }
        }

        if rotate {
            drop(guard.take());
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
                    let mut new_log = crate::models::SessionLog {
                        writer: std::io::BufWriter::new(file),
                        bytes_written: 0,
                    };
                    let rotation_msg = "--- LOG ROTATED ---";
                    let _ = writeln!(new_log.writer, "{}", rotation_msg);
                    let _ = writeln!(new_log.writer, "{}", msg);
                    new_log.bytes_written += rotation_msg.len() + 1 + msg.len() + 1;
                    *guard = Some(new_log);
                }
            }
        }
    }
}

pub fn flush_log_writer<R: tauri::Runtime>(app: &AppHandle<R>) {
    let state = app.state::<AppState>();
    if let Ok(mut guard) = state.log_writer.lock()
        && let Some(log) = guard.as_mut()
    {
        let _ = log.writer.flush();
    }
}

// -----------------------------------------------------------------------------
// File Discovery
// -----------------------------------------------------------------------------

pub fn discover_mkv_files(paths: &[String], recursive: bool) -> Vec<(PathBuf, String)> {
    let mut results = Vec::new();
    for root in paths {
        for p in crate::work::walk_by_extension(root, recursive, "mkv") {
            results.push((p, root.clone()));
        }
    }
    results
}

// -----------------------------------------------------------------------------
// FFprobe — Subtitle Stream Discovery
// -----------------------------------------------------------------------------

#[derive(Clone)]
pub struct SubtitleStream {
    pub index: u32,
    pub codec: String,
    pub language: String,
    pub title: String,
    pub default_flag: i64,
    pub forced_flag: i64,
}

pub fn parse_ffprobe_output(stdout: &[u8]) -> Result<Vec<SubtitleStream>, AppError> {
    let parsed: serde_json::Value =
        serde_json::from_slice(stdout).map_err(|e| AppError::FfprobeFailed {
            file: "unknown".into(),
            message: e.to_string(),
        })?;

    let mut streams = Vec::new();
    if let Some(arr) = parsed["streams"].as_array() {
        for stream in arr {
            if let Some(idx) = stream["index"].as_u64() {
                let codec = stream["codec_name"]
                    .as_str()
                    .unwrap_or("subrip")
                    .to_string();

                // Use a default language if tags or language is missing
                let mut lang = "und".to_string();
                if let Some(l) = stream
                    .get("tags")
                    .and_then(|t| t.get("language"))
                    .and_then(|l| l.as_str())
                {
                    lang = l.to_string();
                }
                if lang.trim().is_empty() {
                    lang = "und".to_string();
                }

                let title = stream
                    .get("tags")
                    .and_then(|t| t.get("title"))
                    .and_then(|t| t.as_str())
                    .unwrap_or("")
                    .to_string();

                let default_flag = stream
                    .get("disposition")
                    .and_then(|d| d.get("default"))
                    .and_then(|d| d.as_i64())
                    .unwrap_or(0);

                let forced_flag = stream
                    .get("disposition")
                    .and_then(|d| d.get("forced"))
                    .and_then(|d| d.as_i64())
                    .unwrap_or(0);

                streams.push(SubtitleStream {
                    index: idx as u32,
                    codec,
                    language: lang,
                    title,
                    default_flag,
                    forced_flag,
                });
            }
        }
    }

    Ok(streams)
}

/// ffprobe only reads headers, so a minute means the file or disk is stuck.
const FFPROBE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(60);
/// Longest time one subtitle track extraction may take before it is stopped.
const FFMPEG_EXTRACT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30 * 60);

pub async fn run_ffprobe_subtitle_streams<R: tauri::Runtime>(
    app: &AppHandle<R>,
    file_path: &Path,
    cancel_token: &tokio_util::sync::CancellationToken,
) -> Result<Vec<SubtitleStream>, AppError> {
    let file_display = file_path.to_string_lossy().into_owned();
    let sidecar = app
        .shell()
        .sidecar("ffprobe")
        .map_err(|e| AppError::Sidecar {
            binary: "ffprobe".into(),
            message: e.to_string(),
        })?;

    let (mut rx, child) = sidecar
        .args([
            "-v",
            "error",
            "-select_streams",
            "s",
            "-show_entries",
            "stream=index,codec_name:stream_tags=language,title:disposition=default,forced",
            "-of",
            "json",
            &file_display,
        ])
        .spawn()
        .map_err(|e| AppError::FfprobeFailed {
            file: file_display.clone(),
            message: e.to_string(),
        })?;

    // The child is tracked so that Stop can end it, like an ffmpeg extraction.
    let tracking_path = file_path.to_path_buf();
    {
        let state = app.state::<AppState>();
        let mut session = state.process.lock().await;
        session.children.insert(tracking_path.clone(), child);
    }

    let mut stdout: Vec<u8> = Vec::new();
    let mut stderr: Vec<u8> = Vec::new();
    let mut exit_code: Option<i32> = None;
    let mut stopped: Option<AppError> = None;
    let deadline = tokio::time::Instant::now() + FFPROBE_TIMEOUT;

    loop {
        // Biased: Stop cancels the token and then kills the child, so the cancel branch and the
        // child's exit event can both be ready. The cancel branch must win, or the killed child
        // would be reported as a failed file.
        tokio::select! {
            biased;
            _ = cancel_token.cancelled() => {
                stopped = Some(AppError::Aborted);
                break;
            }
            _ = tokio::time::sleep_until(deadline) => {
                stopped = Some(AppError::FfprobeFailed {
                    file: file_display.clone(),
                    message: format!("timed out after {} seconds", FFPROBE_TIMEOUT.as_secs()),
                });
                break;
            }
            event = rx.recv() => match event {
                Some(CommandEvent::Stdout(line)) => {
                    stdout.extend_from_slice(&line);
                    stdout.push(b'\n');
                }
                Some(CommandEvent::Stderr(line)) => {
                    stderr.extend_from_slice(&line);
                    stderr.push(b'\n');
                }
                Some(CommandEvent::Terminated(payload)) => {
                    exit_code = payload.code;
                    break;
                }
                Some(_) => {}
                None => break,
            },
        }
    }

    {
        let state = app.state::<AppState>();
        let mut session = state.process.lock().await;
        if let Some(child) = session.children.remove(&tracking_path)
            && stopped.is_some()
        {
            let _ = child.kill();
        }
    }
    if let Some(err) = stopped {
        return Err(err);
    }

    // ffprobe prints `{}` and exits non-zero for a corrupt, empty or non-MKV file. Treating that
    // as "no subtitle tracks" would hide a broken file from the failure report.
    if exit_code != Some(0) {
        let stderr = String::from_utf8_lossy(&stderr);
        let detail = stderr.lines().next().unwrap_or("").trim();
        return Err(AppError::FfprobeFailed {
            file: file_display,
            message: if detail.is_empty() {
                format!("ffprobe exited with {:?}", exit_code)
            } else {
                detail.to_string()
            },
        });
    }

    parse_ffprobe_output(&stdout)
}

// -----------------------------------------------------------------------------
// FFmpeg — Subtitle Track Extraction
// -----------------------------------------------------------------------------

pub async fn run_ffmpeg_extract_subtitle<R: tauri::Runtime>(
    app: &AppHandle<R>,
    input_mkv: &Path,
    stream_index: u32,
    output_srt: &Path,
    cancel_token: &tokio_util::sync::CancellationToken,
) -> Result<bool, AppError> {
    let sidecar = app
        .shell()
        .sidecar("ffmpeg")
        .map_err(|e| AppError::Sidecar {
            binary: "ffmpeg".into(),
            message: e.to_string(),
        })?;

    let map_arg = format!("0:{}", stream_index);
    let mut args = vec![
        "-y".to_string(),
        "-i".to_string(),
        input_mkv.to_string_lossy().into_owned(),
        "-map".to_string(),
        map_arg,
    ];

    args.push(output_srt.to_string_lossy().into_owned());
    let tracking_path = output_srt.to_path_buf();

    let (mut rx, child) = sidecar.args(args).spawn().map_err(|e| AppError::Sidecar {
        binary: "ffmpeg".into(),
        message: e.to_string(),
    })?;

    {
        let state = app.state::<AppState>();
        let mut session = state.process.lock().await;
        session.children.insert(tracking_path.clone(), child);
        session.session_output_files.push(output_srt.to_path_buf());
    }

    let mut success = false;
    let deadline = tokio::time::Instant::now() + FFMPEG_EXTRACT_TIMEOUT;
    // Why the wait ended early, if it did: the child is stopped below before returning.
    let mut stopped: Option<AppError> = None;

    loop {
        // Biased: Stop cancels the token and then kills the child, so the cancel branch and the
        // child's exit event can both be ready. The cancel branch must win, or the killed child
        // would be reported as a failed file.
        tokio::select! {
            biased;
            _ = cancel_token.cancelled() => {
                stopped = Some(AppError::Aborted);
                break;
            }
            _ = tokio::time::sleep_until(deadline) => {
                stopped = Some(AppError::Process {
                    message: format!(
                        "ffmpeg timed out after {} minutes on {}",
                        FFMPEG_EXTRACT_TIMEOUT.as_secs() / 60,
                        input_mkv.display()
                    ),
                });
                break;
            }
            event = rx.recv() => match event {
                Some(CommandEvent::Terminated(payload)) => {
                    success = payload.code == Some(0);
                    break;
                }
                Some(_) => {}
                None => break,
            },
        }
    }

    {
        let state = app.state::<AppState>();
        let mut session = state.process.lock().await;
        if let Some(child) = session.children.remove(&tracking_path)
            && stopped.is_some()
        {
            let _ = child.kill();
        }
    }

    if let Some(err) = stopped {
        // The child was killed, so its partial output is of no use. A file that is still locked
        // is removed by the sweep at the start of the next run.
        let _ = tokio::fs::remove_file(output_srt).await;
        return Err(err);
    }

    Ok(success)
}

// -----------------------------------------------------------------------------
// Single-File Processing
// -----------------------------------------------------------------------------

/// Longest language tag kept in an output file name.
const MAX_LANGUAGE_TAG_LEN: usize = 12;
/// Language tag used when the stream's own tag is empty or unsafe.
const UNDETERMINED_LANGUAGE: &str = "und";

/// Reduces a language tag read from a file to a safe file-name component.
/// The tag is untrusted: it may contain path separators or `..`.
fn sanitize_language_tag(language: &str) -> String {
    let tag = language.trim();
    let is_safe = !tag.is_empty()
        && tag.len() <= MAX_LANGUAGE_TAG_LEN
        && tag.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    if is_safe {
        tag.to_string()
    } else {
        UNDETERMINED_LANGUAGE.to_string()
    }
}

/// File names for one embedded track: the intermediate SRT and the final ASS.
/// These names are part of the app's output and must not change between releases.
pub fn embedded_track_filenames(file_stem: &str, stream: &SubtitleStream) -> (String, String) {
    let sanitized_title = if stream.title.trim().is_empty() {
        "unnamed".to_string()
    } else {
        stream
            .title
            .replace(|c: char| !c.is_alphanumeric() && c != '_', "_")
    };
    let base_name = format!(
        "{}_track{}_{}_default{}_forced{}",
        file_stem, stream.index, sanitized_title, stream.default_flag, stream.forced_flag
    );
    (
        format!("{}_extracted.srt", base_name),
        format!(
            "{}.{}.ass",
            base_name,
            sanitize_language_tag(&stream.language)
        ),
    )
}

/// A file goes into the history (and is skipped next time) only when something was converted and
/// nothing failed, so a file with a failed track is tried again on the next run.
fn should_record_history(converted_tracks: usize, failed_tracks: usize) -> bool {
    converted_tracks > 0 && failed_tracks == 0
}

/// Result of converting one embedded subtitle track.
enum TrackResult {
    Converted(SubtitleStream, String),
    ExistingSkipped(SubtitleStream, String),
    Empty(SubtitleStream),
    Failed(String),
}

type HistorySet = std::collections::HashSet<(String, u64, u64)>;

pub struct ProcessContext<'a, R: tauri::Runtime> {
    pub app: &'a AppHandle<R>,
    pub file_path: &'a Path,
    pub root_dir: &'a str,
    pub cancel_token: &'a tokio_util::sync::CancellationToken,
    pub on_progress: &'a tauri::ipc::Channel<IpcPayloadData>,
    pub files_processed: &'a Arc<AtomicUsize>,
    pub tracks_converted: &'a Arc<AtomicUsize>,
    /// Loose `.srt` sources permanently deleted after a verified conversion.
    pub sources_deleted: &'a Arc<AtomicUsize>,
    pub history_cache: &'a Arc<HistorySet>,
    pub resolver: &'a Arc<crate::work::CollisionResolver>,
    pub new_history_records: &'a Arc<tokio::sync::Mutex<HistorySet>>,
}

/// Converts one loose `.srt` file next to its video.
///
/// Returns the same shape as `process_one_mkv_file` so the command can treat both alike.
/// The source is deleted only under the conditions documented on `convert_loose_srt`.
pub async fn process_one_loose_srt<R: tauri::Runtime>(
    ctx: ProcessContext<'_, R>,
    delete_source: bool,
) -> Result<
    (
        Vec<SubtitleMetadata>,
        Vec<crate::models::FailedFile>,
        FileOutcome,
    ),
    AppError,
> {
    use crate::loose::{LooseOutcome, SourceFate, convert_loose_srt};

    let ProcessContext {
        app,
        file_path,
        root_dir,
        cancel_token,
        on_progress,
        files_processed,
        tracks_converted,
        sources_deleted,
        resolver,
        ..
    } = ctx;

    if cancel_token.is_cancelled() {
        return Err(AppError::Aborted);
    }

    let file_name = file_path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    append_log(app, format!("📄 Loose SRT: {}", file_name));

    {
        let state = app.state::<AppState>();
        state.process.lock().await.tmp_dirs.insert(
            file_path
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .join(crate::subtitle::TMP_DIR_NAME),
        );
    }

    let part_slot: Arc<std::sync::Mutex<Option<PathBuf>>> = Arc::new(std::sync::Mutex::new(None));
    let result = {
        let app = app.clone();
        let src = file_path.to_path_buf();
        let resolver = resolver.clone();
        let cancel = cancel_token.clone();
        let part_slot = part_slot.clone();
        tokio::task::spawn_blocking(move || {
            let on_part = |part: &Path| {
                *part_slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(part.to_path_buf());
                let state = app.state::<AppState>();
                state
                    .process
                    .blocking_lock()
                    .session_output_files
                    .push(part.to_path_buf());
            };
            convert_loose_srt(&src, &resolver, delete_source, &cancel, &on_part)
        })
        .await
    };

    // The temporary file is gone after every outcome, so stop tracking it.
    let part = part_slot.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some(part) = part {
        let state = app.state::<AppState>();
        state
            .process
            .lock()
            .await
            .session_output_files
            .retain(|p| p != &part);
    }

    let finish = |file_completed: Option<String>| {
        let processed = files_processed.fetch_add(1, Ordering::Relaxed) + 1;
        let converted = tracks_converted.load(Ordering::Relaxed);
        let _ = on_progress.send(IpcPayloadData::FileProcessed {
            processed,
            converted,
            file_completed,
            root_directory: Some(root_dir.to_string()),
        });
    };
    let failure = |reason: String| {
        vec![crate::models::FailedFile {
            path: file_path.to_string_lossy().into_owned(),
            reason,
        }]
    };

    let outcome = match result {
        Ok(Ok(o)) => o,
        Ok(Err(e)) if e.kind() == std::io::ErrorKind::Interrupted => {
            return Err(AppError::Aborted);
        }
        Ok(Err(e)) => {
            append_log(
                app,
                format!("  | [ERROR] Could not convert {}: {}", file_name, e),
            );
            finish(None);
            return Ok((
                Vec::new(),
                failure(format!("SRT conversion failed: {e}")),
                FileOutcome::Processed,
            ));
        }
        Err(e) => {
            append_log(
                app,
                format!("  | [ERROR] Task failed for {}: {}", file_name, e),
            );
            finish(None);
            return Ok((
                Vec::new(),
                failure(format!("SRT conversion task failed: {e}")),
                FileOutcome::Processed,
            ));
        }
    };

    match outcome {
        LooseOutcome::ExistingSkipped => {
            append_log(
                app,
                format!("  | ⏭️  Output already exists, skipped: {}", file_name),
            );
            finish(None);
            Ok((Vec::new(), Vec::new(), FileOutcome::ExistingSkipped))
        }
        LooseOutcome::NoCues { report } => {
            append_log(
                app,
                format!(
                    "  | ⚠️  No usable subtitle cues in {} ({} unreadable block(s)); source kept",
                    file_name, report.dropped_cues
                ),
            );
            finish(None);
            Ok((Vec::new(), Vec::new(), FileOutcome::NoTracks))
        }
        LooseOutcome::Converted {
            output,
            language,
            report,
            source,
            replaced_existing,
        } => {
            let ass_name = output
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            tracks_converted.fetch_add(1, Ordering::Relaxed);

            if report.encoding_guessed {
                append_log(
                    app,
                    format!(
                        "  | ⚠️  Encoding of {} was not valid UTF-8; read as Windows-1252",
                        file_name
                    ),
                );
            }
            if report.dropped_cues > 0 {
                append_log(
                    app,
                    format!(
                        "  | ⚠️  {} block(s) in {} could not be converted",
                        report.dropped_cues, file_name
                    ),
                );
            }

            // A cancelled run removes the outputs it created, but never one whose source is already
            // gone and never one that replaced a file the user already had.
            if source != SourceFate::Deleted && !replaced_existing {
                let state = app.state::<AppState>();
                state
                    .process
                    .lock()
                    .await
                    .session_output_files
                    .push(output.clone());
            }

            match &source {
                SourceFate::Kept => {}
                SourceFate::KeptUnsafe(reason) => append_log(
                    app,
                    format!("  | ⚠️  Source kept ({}): {}", reason, file_name),
                ),
                SourceFate::Deleted => {
                    sources_deleted.fetch_add(1, Ordering::Relaxed);
                    append_log(app, format!("  | 🗑️  Source deleted: {}", file_name));
                }
                SourceFate::DeleteFailed(e) => append_log(
                    app,
                    format!(
                        "  | ⚠️  Converted, but could not delete source {}: {}",
                        file_name, e
                    ),
                ),
            }
            append_log(app, format!("  | ✅ Converted: {}", ass_name));
            finish(Some(file_name.clone()));

            Ok((
                vec![SubtitleMetadata {
                    file: ass_name,
                    language,
                    track_name: "Loose SRT".to_string(),
                    codec: "subrip".to_string(),
                    source_file: file_name,
                    source: SourceKind::Loose,
                }],
                Vec::new(),
                FileOutcome::Processed,
            ))
        }
    }
}

/// Overwrite means "convert again", so the history of earlier runs must not skip a file.
/// Skip and KeepBoth keep using the history.
pub fn should_skip_for_history(policy: crate::models::CollisionPolicy, in_history: bool) -> bool {
    in_history && policy != crate::models::CollisionPolicy::Overwrite
}

/// True when `dir` holds at least one `.ass` file written for the MKV with this file stem
/// (`<stem>_track...ass`, including numbered names). A history record whose outputs are gone no
/// longer counts as "already converted".
pub fn has_embedded_outputs(dir: &Path, file_stem: &str) -> bool {
    let prefix = format!("{file_stem}_track");
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .any(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.starts_with(&prefix) && name.to_ascii_lowercase().ends_with(".ass")
        })
}

pub async fn process_one_mkv_file<R: tauri::Runtime>(
    ctx: ProcessContext<'_, R>,
) -> Result<
    (
        Vec<SubtitleMetadata>,
        Vec<crate::models::FailedFile>,
        FileOutcome,
    ),
    AppError,
> {
    let ProcessContext {
        app,
        file_path,
        root_dir,
        cancel_token,
        on_progress,
        files_processed,
        tracks_converted,
        history_cache,
        resolver,
        new_history_records,
        ..
    } = ctx;

    if cancel_token.is_cancelled() {
        return Err(AppError::Aborted);
    }

    let file_name = file_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("unknown.mkv")
        .to_string();
    let file_stem = file_path
        .file_stem()
        .and_then(|n| n.to_str())
        .unwrap_or("video")
        .to_string();
    let output_dir = file_path.parent().unwrap_or_else(|| Path::new("."));

    let path_str = file_path.to_string_lossy().to_string();
    let (original_size, modified_ts) = match tokio::fs::metadata(file_path).await {
        Ok(m) => {
            let size = m.len();
            let ts = m
                .modified()
                .unwrap_or(std::time::SystemTime::UNIX_EPOCH)
                .duration_since(std::time::SystemTime::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            (size, ts)
        }
        Err(_) => (0, 0),
    };

    let mut in_history = history_cache.contains(&(path_str.clone(), original_size, modified_ts));
    if in_history {
        let (dir, stem) = (output_dir.to_path_buf(), file_stem.clone());
        in_history = tokio::task::spawn_blocking(move || has_embedded_outputs(&dir, &stem))
            .await
            .unwrap_or(true);
    }
    if should_skip_for_history(resolver.policy(), in_history) {
        append_log(
            app,
            format!("⏭️  Skipping previously converted file: {}", file_name),
        );
        let processed = files_processed.fetch_add(1, Ordering::Relaxed) + 1;
        let converted = tracks_converted.load(Ordering::Relaxed);
        let _ = on_progress.send(IpcPayloadData::FileProcessed {
            processed,
            converted,
            file_completed: None,
            root_directory: Some(root_dir.to_string()),
        });
        return Ok((Vec::new(), Vec::new(), FileOutcome::HistorySkipped));
    }

    append_log(app, format!("🔍 Probing: {}", file_name));

    let streams = match run_ffprobe_subtitle_streams(app, file_path, cancel_token).await {
        Ok(s) => s,
        Err(AppError::Aborted) => return Err(AppError::Aborted),
        Err(e) => {
            append_log(
                app,
                format!("  | [ERROR] FFprobe failed for {}: {}", file_name, e),
            );
            let processed = files_processed.fetch_add(1, Ordering::Relaxed) + 1;
            let converted = tracks_converted.load(Ordering::Relaxed);
            let _ = on_progress.send(IpcPayloadData::FileProcessed {
                processed,
                converted,
                file_completed: None,
                root_directory: Some(root_dir.to_string()),
            });
            return Ok((
                Vec::new(),
                vec![crate::models::FailedFile {
                    path: path_str.clone(),
                    reason: format!("FFprobe failed for {}: {}", file_name, e),
                }],
                FileOutcome::Processed,
            ));
        }
    };

    let supported_codecs = ["subrip"];
    for stream in &streams {
        if !supported_codecs.contains(&stream.codec.as_str()) {
            append_log(
                app,
                format!(
                    "  ℹ Skipping unsupported codec '{}' on stream {} in {}",
                    stream.codec, stream.index, file_name
                ),
            );
        }
    }

    let valid_tracks: Vec<_> = streams
        .into_iter()
        .filter(|s| supported_codecs.contains(&s.codec.as_str()))
        .collect();

    if valid_tracks.is_empty() {
        append_log(
            app,
            format!("  ℹ No convertible subtitle tracks in {}", file_name),
        );
        let processed = files_processed.fetch_add(1, Ordering::Relaxed) + 1;
        let converted = tracks_converted.load(Ordering::Relaxed);
        let _ = on_progress.send(IpcPayloadData::FileProcessed {
            processed,
            converted,
            file_completed: None,
            root_directory: Some(root_dir.to_string()),
        });
        return Ok((Vec::new(), Vec::new(), FileOutcome::NoTracks));
    }

    let tmp_dir = output_dir.join(crate::subtitle::TMP_DIR_NAME);
    {
        let state = app.state::<AppState>();
        state.process.lock().await.tmp_dirs.insert(tmp_dir.clone());
    }

    let mut join_set = tokio::task::JoinSet::new();

    for stream in valid_tracks {
        let app_clone = app.clone();
        let file_path_clone = file_path.to_path_buf();
        let file_stem_clone = file_stem.clone();
        let file_name_clone = file_name.clone();
        let output_dir_clone = output_dir.to_path_buf();
        let tmp_dir_clone = tmp_dir.clone();
        let cancel_token_clone = cancel_token.clone();
        let resolver_clone = resolver.clone();

        join_set.spawn(async move {
            if cancel_token_clone.is_cancelled() {
                return Err(AppError::Aborted);
            }

            let (srt_filename, ass_filename) = embedded_track_filenames(&file_stem_clone, &stream);

            // Decide the output name first, so a skipped track is never extracted.
            let final_ass_path = match resolver_clone.resolve(&output_dir_clone.join(&ass_filename))
            {
                Resolution::Skip => return Ok(TrackResult::ExistingSkipped(stream, ass_filename)),
                Resolution::Write(p) => p,
            };
            let ass_filename = final_ass_path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or(ass_filename);

            if let Err(e) = tokio::fs::create_dir_all(&tmp_dir_clone).await {
                let err_msg = format!(
                    "Could not create temporary folder for stream {}: {}",
                    stream.index, e
                );
                return Ok(TrackResult::Failed(err_msg));
            }
            let tmp_srt_path = tmp_dir_clone.join(&srt_filename);

            let extraction_ok = run_ffmpeg_extract_subtitle(
                &app_clone,
                &file_path_clone,
                stream.index,
                &tmp_srt_path,
                &cancel_token_clone,
            )
            .await?;

            if !extraction_ok {
                tokio::fs::remove_file(&tmp_srt_path).await.ok();
                let err_msg = format!(
                    "Extraction failed on stream {}: {}",
                    stream.index, file_name_clone
                );
                return Ok(TrackResult::Failed(err_msg));
            }

            let part_path = new_part_path(&tmp_dir_clone, &final_ass_path);
            {
                let state = app_clone.state::<AppState>();
                state
                    .process
                    .lock()
                    .await
                    .session_output_files
                    .push(part_path.clone());
            }

            let conversion_res = {
                let (src, dst, part, cancel) = (
                    tmp_srt_path.clone(),
                    final_ass_path.clone(),
                    part_path.clone(),
                    cancel_token_clone.clone(),
                );
                tokio::task::spawn_blocking(move || {
                    write_ass_atomic_with_part(&src, &dst, &part, Some(&cancel))
                })
                .await
            };

            tokio::fs::remove_file(&tmp_srt_path).await.ok();
            {
                // Both temporary files are gone after every outcome, so stop tracking them.
                let state = app_clone.state::<AppState>();
                state
                    .process
                    .lock()
                    .await
                    .session_output_files
                    .retain(|p| p != &tmp_srt_path && p != &part_path);
            }

            match conversion_res {
                Ok(Ok(report)) if report.cue_count > 0 => {
                    if report.dropped_cues > 0 || report.encoding_guessed {
                        append_log(
                            &app_clone,
                            format!(
                                "  | ⚠️  Stream {} of {}: {} unreadable block(s){}",
                                stream.index,
                                file_name_clone,
                                report.dropped_cues,
                                if report.encoding_guessed {
                                    ", encoding guessed"
                                } else {
                                    ""
                                }
                            ),
                        );
                    }
                    Ok(TrackResult::Converted(stream, ass_filename))
                }
                Ok(Ok(_)) => Ok(TrackResult::Empty(stream)),
                Ok(Err(e)) if e.kind() == std::io::ErrorKind::Interrupted => Err(AppError::Aborted),
                Ok(Err(e)) => {
                    let err_msg =
                        format!("ASS conversion failed on stream {}: {}", stream.index, e);
                    Ok(TrackResult::Failed(err_msg))
                }
                Err(e) => {
                    let err_msg =
                        format!("Spawn blocking failed on stream {}: {}", stream.index, e);
                    Ok(TrackResult::Failed(err_msg))
                }
            }
        });
    }

    let mut conv_list: Vec<SubtitleMetadata> = Vec::new();
    let mut fail_list: Vec<crate::models::FailedFile> = Vec::new();
    let mut existing_skipped = 0usize;

    while let Some(res) = join_set.join_next().await {
        match res {
            Ok(Ok(TrackResult::Converted(stream, ass_filename))) => {
                let count = tracks_converted.fetch_add(1, Ordering::Relaxed) + 1;
                append_log(
                    app,
                    format!(
                        "✓ Converted stream {} [lang: {}] → {}",
                        stream.index, stream.language, ass_filename
                    ),
                );

                // Per-track events carry no folder: a file is counted once per folder, by the
                // final event below.
                let processed = files_processed.load(Ordering::Relaxed);
                let _ = on_progress.send(IpcPayloadData::FileProcessed {
                    processed,
                    converted: count,
                    file_completed: Some(file_name.clone()),
                    root_directory: None,
                });

                conv_list.push(SubtitleMetadata {
                    file: ass_filename,
                    language: stream.language.clone(),
                    track_name: if stream.title.is_empty() {
                        format!("Track {}", stream.index)
                    } else {
                        stream.title.clone()
                    },
                    codec: stream.codec.clone(),
                    source_file: file_name.clone(),
                    source: SourceKind::Embedded,
                });
            }
            Ok(Ok(TrackResult::ExistingSkipped(stream, ass_filename))) => {
                existing_skipped += 1;
                append_log(
                    app,
                    format!(
                        "  | ⏭️  Stream {} of {}: {} already exists, skipped",
                        stream.index, file_name, ass_filename
                    ),
                );
            }
            Ok(Ok(TrackResult::Empty(stream))) => {
                append_log(
                    app,
                    format!(
                        "  ℹ Stream {} in {} produced an empty subtitle track — skipped.",
                        stream.index, file_name
                    ),
                );
            }
            Ok(Ok(TrackResult::Failed(err_msg))) => {
                append_log(app, format!("  | [ERROR] {}", err_msg));
                fail_list.push(crate::models::FailedFile {
                    path: path_str.clone(),
                    reason: err_msg,
                });
            }
            Ok(Err(AppError::Aborted)) => return Err(AppError::Aborted),
            Ok(Err(e)) => {
                fail_list.push(crate::models::FailedFile {
                    path: path_str.clone(),
                    reason: format!("Internal error: {}", e),
                });
            }
            Err(e) => {
                fail_list.push(crate::models::FailedFile {
                    path: path_str.clone(),
                    reason: format!("Task join error: {}", e),
                });
            }
        }
    }

    let processed = files_processed.fetch_add(1, Ordering::Relaxed) + 1;
    let converted = tracks_converted.load(Ordering::Relaxed);
    let _ = on_progress.send(IpcPayloadData::FileProcessed {
        processed,
        converted,
        file_completed: Some(file_name),
        root_directory: Some(root_dir.to_string()),
    });

    if should_record_history(conv_list.len(), fail_list.len()) {
        new_history_records
            .lock()
            .await
            .insert((path_str, original_size, modified_ts));
    }

    let outcome = if conv_list.is_empty() && fail_list.is_empty() && existing_skipped > 0 {
        FileOutcome::ExistingSkipped
    } else {
        FileOutcome::Processed
    };
    Ok((conv_list, fail_list, outcome))
}

// -----------------------------------------------------------------------------
// Tests
// -----------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::subtitle::{convert_srt_to_ass, format_srt_time_to_ass, strip_srt_html};

    #[test]
    fn history_needs_an_existing_output() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        assert!(!has_embedded_outputs(d, "Movie"));
        std::fs::write(d.join("Movie_track2_x_default0_forced0.eng.ass"), b"x").unwrap();
        std::fs::write(d.join("Other_track1_x.eng.ass"), b"x").unwrap();
        assert!(has_embedded_outputs(d, "Movie"));
        assert!(!has_embedded_outputs(d, "Mov"));
        std::fs::remove_file(d.join("Movie_track2_x_default0_forced0.eng.ass")).unwrap();
        std::fs::write(d.join("Movie_track2_x_default0_forced0.eng (2).ASS"), b"x").unwrap();
        assert!(has_embedded_outputs(d, "Movie"));
    }

    #[test]
    fn test_embedded_track_filenames_are_stable() {
        let stream = SubtitleStream {
            index: 3,
            codec: "subrip".into(),
            language: "eng".into(),
            title: "English (SDH)".into(),
            default_flag: 1,
            forced_flag: 0,
        };
        assert_eq!(
            embedded_track_filenames("Movie", &stream),
            (
                "Movie_track3_English__SDH__default1_forced0_extracted.srt".to_string(),
                "Movie_track3_English__SDH__default1_forced0.eng.ass".to_string()
            )
        );
        let untitled = SubtitleStream {
            title: "  ".into(),
            ..stream
        };
        assert!(
            embedded_track_filenames("M", &untitled)
                .1
                .starts_with("M_track3_unnamed_")
        );
    }

    #[test]
    fn test_history_is_recorded_only_for_fully_successful_files() {
        assert!(should_record_history(2, 0));
        assert!(!should_record_history(2, 1));
        assert!(!should_record_history(0, 1));
        assert!(!should_record_history(0, 0));
    }

    #[test]
    fn test_language_tag_cannot_escape_output_folder() {
        for evil in [
            "..\\..\\x",
            "../x",
            "a/b",
            "a\\b",
            "..",
            "",
            "  ",
            "waytoolonglanguage",
            "e\u{301}n",
        ] {
            let stream = SubtitleStream {
                index: 1,
                codec: "subrip".into(),
                language: evil.into(),
                title: "t".into(),
                default_flag: 0,
                forced_flag: 0,
            };
            let (srt, ass) = embedded_track_filenames("M", &stream);
            for name in [srt, ass.clone()] {
                assert!(!name.contains('/') && !name.contains('\\'), "{name}");
            }
            assert!(ass.ends_with(".und.ass"), "{ass}");
        }
        assert_eq!(sanitize_language_tag("pt-BR"), "pt-BR");
        assert_eq!(sanitize_language_tag(" eng "), "eng");
    }

    #[test]
    fn test_history_skip_policy_matrix() {
        use crate::models::CollisionPolicy::*;
        assert!(should_skip_for_history(Skip, true));
        assert!(should_skip_for_history(KeepBoth, true));
        assert!(!should_skip_for_history(Overwrite, true));
        assert!(!should_skip_for_history(Skip, false));
        assert!(!should_skip_for_history(Overwrite, false));
    }

    #[test]
    fn test_format_srt_time_to_ass() {
        assert_eq!(format_srt_time_to_ass("01:23:45,678"), "1:23:45.67");
        assert_eq!(format_srt_time_to_ass("00:01:02,050"), "0:01:02.05");
        assert_eq!(format_srt_time_to_ass("bad_time"), "bad_time");
    }

    #[test]
    fn test_strip_srt_html() {
        assert_eq!(strip_srt_html("<i>Hello</i>"), "{\\i1}Hello{\\i0}");
        assert_eq!(strip_srt_html("<b>World</b>"), "{\\b1}World{\\b0}");
        assert_eq!(strip_srt_html("<u>Under</u>"), "{\\u1}Under{\\u0}");
        assert_eq!(strip_srt_html("<font color=\"red\">Color</font>"), "Color");
        assert_eq!(
            strip_srt_html("<i><b>Both</b></i>"),
            "{\\i1}{\\b1}Both{\\b0}{\\i0}"
        );
    }

    #[test]
    fn test_discover_mkv_files() {
        let temp = tempfile::tempdir().unwrap();
        let mkv1 = temp.path().join("1.mkv");
        let mkv2 = temp.path().join("2.MKV");
        let txt1 = temp.path().join("1.txt");
        let sub = temp.path().join("sub");
        std::fs::create_dir(&sub).unwrap();
        let mkv3 = sub.join("3.mkv");

        std::fs::File::create(&mkv1).unwrap();
        std::fs::File::create(&mkv2).unwrap();
        std::fs::File::create(&txt1).unwrap();
        std::fs::File::create(&mkv3).unwrap();

        let paths = vec![temp.path().to_string_lossy().into_owned()];

        let non_recursive = discover_mkv_files(&paths, false);
        assert_eq!(non_recursive.len(), 2);

        let recursive = discover_mkv_files(&paths, true);
        assert_eq!(recursive.len(), 3);
    }

    #[test]
    fn test_convert_srt_to_ass_edge_case() {
        let temp = tempfile::tempdir().unwrap();
        let input = temp.path().join("input.srt");
        let output = temp.path().join("output.ass");

        // The number 42 is followed by 2, which is the next valid cue number.
        // The old destructive read would consume '2', failing to parse the next cue.
        let srt_content = "1\n00:00:01,000 --> 00:00:02,000\nSome text\n\n42\n\n2\n00:00:03,000 --> 00:00:04,000\nNext text\n";
        std::fs::write(&input, srt_content).unwrap();

        let had_dialogue = convert_srt_to_ass(&input, &output).unwrap();
        assert!(had_dialogue);

        let ass_content = std::fs::read_to_string(&output).unwrap();
        assert!(
            ass_content.contains("Dialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,Some text")
        );
        assert!(
            ass_content.contains("Dialogue: 0,0:00:03.00,0:00:04.00,Default,,0,0,0,,Next text")
        );
    }

    #[test]
    fn test_parse_ffprobe_output_valid() {
        let json_output = r#"{
            "streams": [
                {
                    "index": 2,
                    "codec_name": "subrip",
                    "disposition": {
                        "default": 1,
                        "forced": 0
                    },
                    "tags": {
                        "language": "eng",
                        "title": "English (SDH)"
                    }
                },
                {
                    "index": 3,
                    "codec_name": "ass",
                    "disposition": {
                        "default": 0,
                        "forced": 1
                    }
                }
            ]
        }"#;

        let streams = parse_ffprobe_output(json_output.as_bytes()).unwrap();
        assert_eq!(streams.len(), 2);

        assert_eq!(streams[0].index, 2);
        assert_eq!(streams[0].codec, "subrip");
        assert_eq!(streams[0].language, "eng");
        assert_eq!(streams[0].title, "English (SDH)");
        assert_eq!(streams[0].default_flag, 1);
        assert_eq!(streams[0].forced_flag, 0);

        assert_eq!(streams[1].index, 3);
        assert_eq!(streams[1].codec, "ass");
        assert_eq!(streams[1].language, "und"); // missing tags falls back to und
        assert_eq!(streams[1].title, "");
        assert_eq!(streams[1].default_flag, 0);
        assert_eq!(streams[1].forced_flag, 1);
    }

    #[test]
    fn test_parse_ffprobe_output_invalid_json() {
        let json_output = r#"{ "streams": [ { "index": 2, "codec_name": "subrip" "#;
        let result = parse_ffprobe_output(json_output.as_bytes());
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_ffprobe_output_empty_language() {
        let json_output = r#"{
            "streams": [
                {
                    "index": 2,
                    "tags": {
                        "language": "   "
                    }
                }
            ]
        }"#;
        let streams = parse_ffprobe_output(json_output.as_bytes()).unwrap();
        assert_eq!(streams[0].language, "und");
    }

    use proptest::prelude::*;

    proptest! {
        #[test]
        fn test_convert_srt_to_ass_no_panic(ref input_str in "\\PC*") {
            let temp = tempfile::tempdir().unwrap();
            let input = temp.path().join("input.srt");
            let output = temp.path().join("output.ass");

            std::fs::write(&input, input_str).unwrap();

            let res = convert_srt_to_ass(&input, &output);
            assert!(res.is_ok());

            let ass_content = std::fs::read_to_string(&output).unwrap();
            assert!(ass_content.starts_with("[Script Info]"));
            assert!(ass_content.contains("[V4+ Styles]"));
            assert!(ass_content.contains("[Events]"));
        }

        #[test]
        fn test_convert_srt_to_ass_arbitrary_bytes(ref input_bytes in any::<Vec<u8>>()) {
            let temp = tempfile::tempdir().unwrap();
            let input = temp.path().join("input.srt");
            let output = temp.path().join("output.ass");

            std::fs::write(&input, input_bytes).unwrap();

            let _ = convert_srt_to_ass(&input, &output);
        }
    }
}
