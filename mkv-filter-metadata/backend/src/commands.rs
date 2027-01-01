use std::fs;
use std::path::Path;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_opener::OpenerExt;
use tauri_plugin_shell::ShellExt;

use crate::error::AppError;
use crate::models::{
    AppState, ConversionMode, DirectoryStats, FileStat, HistoryOptions, VideoPipelinePayload,
};
use crate::process::{
    FfmpegJobConfig, ReencodeConfig, SubtitleCodec, append_log, build_ffmpeg_args,
    flush_log_writer, get_matching_subtitle_maps, parse_comma_list, run_sidecar_command,
    stderr_indicates_subtitle_incompatibility,
};

fn validate_character_list(
    raw: &str,
    entity_name: &str,
    allow_hyphen: bool,
) -> Result<(), AppError> {
    for item in parse_comma_list(raw) {
        let is_valid = item
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || (allow_hyphen && c == '-'));
        if !is_valid {
            return Err(AppError::Process(format!(
                "Invalid {}: '{}'",
                entity_name, item
            )));
        }
    }
    Ok(())
}

async fn check_file_processed<R: tauri::Runtime>(
    app: &AppHandle<R>,
    path_str: String,
    original_size: u64,
    modified_timestamp: u64,
    options_key: String,
) -> bool {
    let app_clone = app.clone();
    tokio::task::spawn_blocking(move || {
        let state = app_clone.state::<AppState>();
        let db_guard = state.db.blocking_lock();
        if let Some(db) = db_guard.as_ref() {
            crate::history::is_file_processed(
                db,
                &path_str,
                original_size,
                modified_timestamp,
                &options_key,
            )
            .unwrap_or(false)
        } else {
            false
        }
    })
    .await
    .unwrap_or(false)
}

async fn mark_file_processed_async<R: tauri::Runtime>(
    app: &AppHandle<R>,
    path_str: String,
    original_size: u64,
    modified_timestamp: u64,
    output_path: String,
    options_key: String,
) {
    let app_clone = app.clone();
    let _ = tokio::task::spawn_blocking(move || {
        let state = app_clone.state::<AppState>();
        let db_guard = state.db.blocking_lock();
        if let Some(db) = db_guard.as_ref() {
            let _ = crate::history::mark_file_processed(
                db,
                &path_str,
                original_size,
                modified_timestamp,
                Some(&output_path),
                &options_key,
            );
        }
    })
    .await;
}

struct RetryAssContext<'a> {
    file_path: &'a std::path::Path,
    output_file_path: &'a std::path::Path,
    subtitle_maps: &'a [String],
    file_key: &'a str,
    mode: ConversionMode,
    reencode_config: Option<ReencodeConfig<'a>>,
}

async fn retry_with_ass_conversion<'a, R: tauri::Runtime>(
    app: &AppHandle<R>,
    state: &tauri::State<'_, AppState>,
    context: RetryAssContext<'a>,
) -> Result<(bool, Vec<String>), AppError> {
    let RetryAssContext {
        file_path,
        output_file_path,
        subtitle_maps,
        file_key,
        mode,
        reencode_config,
    } = context;
    append_log(
        app,
        "  | [WARNING] Subtitle codec incompatible with container. Retrying with ASS conversion...",
    );

    if output_file_path.exists() {
        let _ = std::fs::remove_file(output_file_path);
    }

    let retry_args = build_ffmpeg_args(&FfmpegJobConfig {
        input: file_path,
        output: output_file_path,
        subtitle_maps,
        mode,
        subtitle_codec: SubtitleCodec::Ass,
        reencode: reencode_config,
    });

    run_sidecar_command(
        app,
        state,
        crate::constants::BINARY_FFMPEG,
        retry_args,
        output_file_path.to_path_buf().into(),
        file_key,
    )
    .await
}

async fn run_mkvmerge_fallback<R: tauri::Runtime>(
    app: &AppHandle<R>,
    state: &tauri::State<'_, AppState>,
    file_path: &std::path::Path,
    output_file_path: &std::path::Path,
    subtitle_maps: &[String],
    file_key: &str,
) -> Result<bool, AppError> {
    append_log(
        app,
        "  | [WARNING] FFmpeg stream copy failed. Initiating fallback to MKVMerge...",
    );

    if output_file_path.exists() {
        let _ = std::fs::remove_file(output_file_path);
    }

    let mut mkvmerge_args = vec![
        "--gui-mode".to_string(),
        "-o".to_string(),
        output_file_path.to_string_lossy().into_owned(),
    ];

    if !subtitle_maps.is_empty() {
        let mkv_track_ids: Vec<String> = subtitle_maps
            .iter()
            .filter_map(|s| s.split(':').next_back().map(|id| id.to_string()))
            .collect();
        mkvmerge_args.push("--subtitle-tracks".to_string());
        mkvmerge_args.push(mkv_track_ids.join(","));
    } else {
        mkvmerge_args.push("--no-subtitles".to_string());
    }

    mkvmerge_args.push("--title".to_string());
    mkvmerge_args.push(String::new());

    mkvmerge_args.push(file_path.to_string_lossy().into_owned());

    let (mkvmerge_success, _) = run_sidecar_command(
        app,
        state,
        crate::constants::BINARY_MKVMERGE,
        mkvmerge_args,
        output_file_path.to_path_buf().into(),
        file_key,
    )
    .await?;

    Ok(mkvmerge_success)
}

pub(crate) fn scan_directory(
    path: &std::path::Path,
    extensions: &[String],
    recursive: bool,
) -> DirectoryStats {
    if !path.exists() || !path.is_dir() {
        return DirectoryStats {
            exists: false,
            file_count: 0,
            total_size_bytes: 0,
            files: Vec::new(),
            history_skipped_count: 0,
            history_skipped_bytes: 0,
        };
    }

    let mut file_count = 0;
    let mut total_size_bytes = 0;
    let mut files = Vec::new();

    let mut walker = walkdir::WalkDir::new(path);
    if !recursive {
        walker = walker.max_depth(1);
    }

    for entry in walker
        .into_iter()
        .filter_entry(|e| !crate::output::is_internal_dir(e))
        .flatten()
    {
        let p = entry.path();
        if p.is_file()
            && let Some(ext) = p.extension().and_then(|e| e.to_str())
            && extensions.contains(&ext.to_lowercase())
        {
            file_count += 1;
            let mut size_bytes = 0;
            if let Ok(meta) = entry.metadata() {
                size_bytes = meta.len();
                total_size_bytes += size_bytes;
            }
            // Relative path, so files in sub-folders can be told apart and found again.
            let name = p
                .strip_prefix(path)
                .unwrap_or(p)
                .to_string_lossy()
                .into_owned();
            files.push(FileStat { name, size_bytes });
        }
    }

    DirectoryStats {
        exists: true,
        file_count,
        total_size_bytes,
        files,
        history_skipped_count: 0,
        history_skipped_bytes: 0,
    }
}

/// Executes the `get_directory_stats` operation.
#[tauri::command]
pub async fn get_directory_stats(
    dir_path: String,
    file_extensions: String,
    recursive: bool,
    options: HistoryOptions,
    state: tauri::State<'_, AppState>,
) -> Result<DirectoryStats, AppError> {
    let options_key = options.key();
    let dir_path_cloned = dir_path.clone();
    let mut stats = tokio::task::spawn_blocking(move || {
        let path = Path::new(&dir_path_cloned);
        let extensions = parse_comma_list(&file_extensions);
        scan_directory(path, &extensions, recursive)
    })
    .await
    .map_err(|e| AppError::Process(format!("Task join error: {}", e)))?;

    if stats.exists && stats.file_count > 0 {
        let db_guard = state.db.lock().await;
        if let Some(db) = db_guard.as_ref() {
            let mut skipped_count = 0;
            let mut skipped_bytes = 0;
            for f in &stats.files {
                let full_path = std::path::Path::new(&dir_path).join(&f.name);
                let path_str = full_path.to_string_lossy().to_string();
                if let Ok(metadata) = std::fs::metadata(&full_path) {
                    let modified = metadata
                        .modified()
                        .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
                    let modified_timestamp = modified
                        .duration_since(std::time::SystemTime::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_secs();
                    if let Ok(true) = crate::history::is_file_processed(
                        db,
                        &path_str,
                        f.size_bytes,
                        modified_timestamp,
                        &options_key,
                    ) {
                        skipped_count += 1;
                        skipped_bytes += f.size_bytes;
                    }
                }
            }
            stats.history_skipped_count = skipped_count;
            stats.history_skipped_bytes = skipped_bytes;
        }
    }

    Ok(stats)
}

fn validate_preset_codec_compat(
    codec: &crate::models::VideoCodec,
    preset: &crate::models::Preset,
) -> Result<(), AppError> {
    use crate::models::{Preset, VideoCodec};
    match codec {
        VideoCodec::Libx264 | VideoCodec::Libx265 => match preset {
            Preset::Ultrafast
            | Preset::Superfast
            | Preset::Veryfast
            | Preset::Faster
            | Preset::Fast
            | Preset::Medium
            | Preset::Slow
            | Preset::Slower
            | Preset::Veryslow => Ok(()),
            _ => Err(AppError::Process(format!(
                "Preset '{}' is not compatible with software encoder '{}'",
                preset, codec
            ))),
        },
        VideoCodec::HevcNvenc | VideoCodec::H264Nvenc | VideoCodec::Av1Nvenc => match preset {
            Preset::P1
            | Preset::P2
            | Preset::P3
            | Preset::P4
            | Preset::P5
            | Preset::P6
            | Preset::P7 => Ok(()),
            _ => Err(AppError::Process(format!(
                "Preset '{}' is not compatible with NVENC encoder '{}'",
                preset, codec
            ))),
        },
        VideoCodec::HevcAmf | VideoCodec::H264Amf | VideoCodec::Av1Amf => match preset {
            Preset::Speed | Preset::Balanced | Preset::Quality => Ok(()),
            _ => Err(AppError::Process(format!(
                "Preset '{}' is not compatible with AMF encoder '{}'",
                preset, codec
            ))),
        },
        VideoCodec::HevcVideotoolbox | VideoCodec::H264Videotoolbox => match preset {
            Preset::Default => Ok(()),
            _ => Err(AppError::Process(format!(
                "Preset '{}' is not compatible with hardware encoder '{}'. Use 'default'.",
                preset, codec
            ))),
        },
        VideoCodec::HevcQsv | VideoCodec::H264Qsv | VideoCodec::Av1Qsv => match preset {
            Preset::Ultrafast
            | Preset::Superfast
            | Preset::Veryfast
            | Preset::Faster
            | Preset::Fast
            | Preset::Medium
            | Preset::Slow
            | Preset::Slower
            | Preset::Veryslow
            | Preset::Default => Ok(()),
            _ => Err(AppError::Process(format!(
                "Preset '{}' is not compatible with QSV encoder '{}'. Use a standard preset (ultrafast–veryslow) or 'default'.",
                preset, codec
            ))),
        },
    }
}

/// Smallest and largest number of files processed at the same time.
const MIN_CONCURRENCY: usize = 1;
const MAX_CONCURRENCY: usize = 4;
/// Longest output extension accepted, without the leading dot.
const MAX_OUTPUT_EXTENSION_LEN: usize = 8;

/// Accepts a short alphanumeric extension with an optional leading dot. Anything else
/// (separators, drive or stream markers such as `:`, spaces) is rejected.
fn validate_output_extension(extension: &str) -> Result<(), AppError> {
    let name = extension.strip_prefix('.').unwrap_or(extension);
    if name.is_empty() {
        return Err(AppError::Process("Output extension is required".into()));
    }
    if name.len() > MAX_OUTPUT_EXTENSION_LEN || !name.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(AppError::Process(format!(
            "Invalid output extension: use 1 to {} letters or digits",
            MAX_OUTPUT_EXTENSION_LEN
        )));
    }
    Ok(())
}

fn validate_payload(payload: &VideoPipelinePayload) -> Result<(), AppError> {
    if let Some(dir) = payload
        .input_directories
        .iter()
        .find(|dir| !Path::new(dir).is_absolute())
    {
        return Err(AppError::Process(format!(
            "Input directory must be an absolute path: '{}'",
            dir
        )));
    }
    validate_character_list(&payload.file_extensions, "file extension", false)?;
    validate_character_list(&payload.subtitle_tracks, "subtitle track", true)?;

    if payload.conversion_mode == crate::models::ConversionMode::Reencode {
        validate_preset_codec_compat(&payload.video_codec, &payload.preset)?;

        if payload.video_codec.is_software() && payload.reencode_concurrency > 2 {
            return Err(AppError::Process(
                "reencode_concurrency must be <= 2 for software encoders".into(),
            ));
        }

        let crf: u32 = payload
            .crf
            .parse()
            .map_err(|_| AppError::Process("Invalid CRF value. Must be a number.".into()))?;
        if crf > 51 {
            return Err(AppError::Process("CRF must be between 0 and 51".into()));
        }
    }

    if payload.storage_type == crate::models::StorageType::Hdd
        && payload.conversion_mode == ConversionMode::Remux
        && payload.remux_concurrency > 1
    {
        return Err(AppError::Process(
            "Remux concurrency must be 1 on HDD - concurrent stream copies thrash the physical read/write head.".into(),
        ));
    }

    let active_concurrency = if payload.conversion_mode == ConversionMode::Reencode {
        payload.reencode_concurrency
    } else {
        payload.remux_concurrency
    };
    if !(MIN_CONCURRENCY..=MAX_CONCURRENCY).contains(&active_concurrency) {
        return Err(AppError::Process(format!(
            "Concurrency must be between {} and {}",
            MIN_CONCURRENCY, MAX_CONCURRENCY
        )));
    }

    validate_output_extension(&payload.output_extension)?;

    Ok(())
}

#[derive(serde::Serialize, specta::Type)]
pub struct PipelineSummary {
    pub message: String,
    pub original_size_bytes: u64,
    pub output_size_bytes: u64,
    pub skipped_files: usize,
    pub successful_files: usize,
    pub failed_files: usize,
}

struct ProcessResult {
    success: bool,
    skipped: bool,
    failed_path: Option<String>,
    original_size: u64,
    output_size: u64,
    ffmpeg_fallback_failures: usize,
    reencode_subtitle_retry_attempts: usize,
    reencode_subtitle_retry_successes: usize,
}

struct ProcessFileContext {
    payload: VideoPipelinePayload,
    queue_dir: String,
    current_index: usize,
    total_files: usize,
    cancel_token: tokio_util::sync::CancellationToken,
    /// Held while waiting out the launch stagger, so sidecar launches are spaced apart.
    launch_gate: std::sync::Arc<tokio::sync::Mutex<()>>,
}

/// Picks the summary header for a finished run from its outcome counts.
fn summary_header_for(successful: usize, failed: usize, skipped: usize) -> &'static str {
    if failed == 0 {
        crate::constants::SUMMARY_HEADER_SUCCESS
    } else if successful == 0 && skipped == 0 {
        crate::constants::SUMMARY_HEADER_FAILED
    } else {
        crate::constants::SUMMARY_HEADER_PARTIAL
    }
}

/// Builds the result for a file whose processing returned an error: logs the
/// cause, tells the UI the file finished unsuccessfully and records it as failed.
fn failed_process_result<R: tauri::Runtime>(
    app: &AppHandle<R>,
    file_name: &str,
    file_key: &str,
    root_dir: &str,
    error: &AppError,
) -> ProcessResult {
    append_log(
        app,
        format!(
            "{} {}: {}",
            crate::constants::LOG_MSG_ERROR_PREFIX,
            file_name,
            error
        ),
    );
    let _ = app.emit(
        crate::constants::EVENT_PROCESS_PROGRESS,
        serde_json::json!({
            "file_completed": file_key,
            "root_directory": root_dir,
            "success": false
        }),
    );
    ProcessResult {
        success: false,
        skipped: false,
        failed_path: Some(file_name.to_string()),
        original_size: 0,
        output_size: 0,
        ffmpeg_fallback_failures: 0,
        reencode_subtitle_retry_attempts: 0,
        reencode_subtitle_retry_successes: 0,
    }
}

async fn process_one_file<R: tauri::Runtime>(
    app: AppHandle<R>,
    state: tauri::State<'_, AppState>,
    file_path: std::path::PathBuf,
    context: ProcessFileContext,
) -> Result<ProcessResult, AppError> {
    let ProcessFileContext {
        payload,
        queue_dir,
        current_index,
        total_files,
        cancel_token,
        launch_gate,
    } = context;
    let mut res = ProcessResult {
        success: false,
        skipped: false,
        failed_path: None,
        original_size: 0,
        output_size: 0,
        ffmpeg_fallback_failures: 0,
        reencode_subtitle_retry_attempts: 0,
        reencode_subtitle_retry_successes: 0,
    };

    if cancel_token.is_cancelled() {
        return Err(AppError::Aborted);
    }

    let file_name = file_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("Unknown")
        .to_string();

    let path_str = file_path.to_string_lossy().to_string();
    let (original_size, modified_timestamp) = match std::fs::metadata(&file_path) {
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
    res.original_size = original_size;

    let options_key = HistoryOptions::from(&payload).key();

    {
        let is_processed = check_file_processed(
            &app,
            path_str.clone(),
            original_size,
            modified_timestamp,
            options_key.clone(),
        )
        .await;

        if is_processed {
            append_log(
                &app,
                format!(
                    "[SKIPPED] Skipping previously processed file: {}",
                    file_name
                ),
            );
            res.skipped = true;
            return Ok(res);
        }
    }

    append_log(
        &app,
        format!(
            "[{}/{}] Preparing file: {}",
            current_index, total_files, file_name
        ),
    );

    // Space out launches of real work so sidecars do not all start at once. Skipped files
    // returned above and never wait here.
    {
        let _gate = launch_gate.lock().await;
        tokio::select! {
            _ = tokio::time::sleep(std::time::Duration::from_millis(
                crate::constants::LAUNCH_STAGGER_MS,
            )) => {}
            _ = cancel_token.cancelled() => return Err(AppError::Aborted),
        }
    }

    let current_progress = ((current_index as f32 / total_files as f32) * 100.0) as u32;
    let _ = app.emit(
        crate::constants::EVENT_PROCESS_PROGRESS,
        serde_json::json!({
            "progress": current_progress,
            "current_index": current_index,
            "total_files": total_files,
            "active_directory": queue_dir,
            "current_filename": file_name
        }),
    );

    let parent_dir = file_path.parent().ok_or_else(|| {
        AppError::Process("Unable to resolve parent path contextual tracking.".to_string())
    })?;
    let processed_dir_path = parent_dir.join(crate::constants::DIR_PROCESSED_FILES);

    if !processed_dir_path.exists() {
        std::fs::create_dir_all(&processed_dir_path).map_err(|e| {
            AppError::Process(format!(
                "Failed to instantiate target subfolder workspace directory: {e}"
            ))
        })?;
    }

    let file_stub = file_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("output");
    let formatted_ext = if payload.output_extension.starts_with('.') {
        payload.output_extension.clone()
    } else {
        format!(".{}", payload.output_extension)
    };

    let output_file_path = {
        let db_guard = state.db.lock().await;
        let mut session = state.process.lock().await;
        if !session.output_dirs.contains(&processed_dir_path) {
            session.output_dirs.push(processed_dir_path.clone());
        }

        let candidate = crate::output::choose_output_name(
            &processed_dir_path,
            file_stub,
            &formatted_ext,
            &session.output_set,
            &path_str,
            |existing| {
                db_guard.as_ref().and_then(|db| {
                    crate::history::find_source_for_output(db, &existing.to_string_lossy())
                        .ok()
                        .flatten()
                })
            },
        );
        session
            .output_set
            .insert(std::sync::Arc::new(candidate.clone()));
        candidate
    };

    let mut temp_output = crate::output::TempOutput::create(parent_dir, &formatted_ext)?;
    {
        let tmp_dir = crate::output::tmp_dir_path(parent_dir);
        let mut session = state.process.lock().await;
        if !session.tmp_dirs.contains(&tmp_dir) {
            session.tmp_dirs.push(tmp_dir);
        }
    }
    let source_probe = crate::output::probe_file(&app, &file_path, &cancel_token)
        .await
        .ok();

    let sub_langs = parse_comma_list(&payload.subtitle_tracks);
    let subtitle_maps = get_matching_subtitle_maps(&app, &file_path, &sub_langs, &cancel_token)
        .await
        .unwrap_or_else(|e| {
            if matches!(e, AppError::Aborted) {
                return Vec::new();
            }
            append_log(
                &app,
                format!(
                    "  | [WARNING] FFprobe parsing error, defaulting to no subtitles. Error: {}",
                    e
                ),
            );
            Vec::new()
        });

    // Stop during a probe: leave before any sidecar starts or any warning is logged.
    if cancel_token.is_cancelled() {
        temp_output.discard().await;
        return Err(AppError::Aborted);
    }

    // The file counts as running only from here, when its first sidecar is about to start.
    let _ = app.emit(
        crate::constants::EVENT_PROCESS_PROGRESS,
        serde_json::json!({
            "file_started": &path_str,
            "current_filename": &file_name,
            "root_directory": &queue_dir
        }),
    );

    let run_result: Result<bool, AppError> = async {
        let mut file_success;

        if payload.conversion_mode == ConversionMode::Reencode {
            let ffmpeg_args = build_ffmpeg_args(&FfmpegJobConfig {
                input: &file_path,
                output: temp_output.path(),
                subtitle_maps: &subtitle_maps,
                mode: ConversionMode::Reencode,
                subtitle_codec: SubtitleCodec::Copy,
                reencode: Some(ReencodeConfig {
                    video_codec: &payload.video_codec,
                    preset: &payload.preset,
                    crf: &payload.crf,
                }),
            });

            let (success, stderr_lines) = run_sidecar_command(
                &app,
                &state,
                crate::constants::BINARY_FFMPEG,
                ffmpeg_args,
                temp_output.path().to_path_buf().into(),
                &path_str,
            )
            .await?;
            file_success = success;

            if !file_success && stderr_indicates_subtitle_incompatibility(&stderr_lines) {
                res.reencode_subtitle_retry_attempts += 1;

                let (retry_success, _) = retry_with_ass_conversion(
                    &app,
                    &state,
                    RetryAssContext {
                        file_path: &file_path,
                        output_file_path: temp_output.path(),
                        subtitle_maps: &subtitle_maps,
                        file_key: &path_str,
                        mode: ConversionMode::Reencode,
                        reencode_config: Some(ReencodeConfig {
                            video_codec: &payload.video_codec,
                            preset: &payload.preset,
                            crf: &payload.crf,
                        }),
                    },
                )
                .await?;
                file_success = retry_success;

                if file_success {
                    res.reencode_subtitle_retry_successes += 1;
                } else {
                    append_log(&app, crate::constants::LOG_MSG_ASS_CONVERSION_FAILED);
                }
            }
        } else {
            append_log(&app, crate::constants::LOG_MSG_INIT_STREAM_COPY);

            let ffmpeg_copy_args = build_ffmpeg_args(&FfmpegJobConfig {
                input: &file_path,
                output: temp_output.path(),
                subtitle_maps: &subtitle_maps,
                mode: ConversionMode::Remux,
                subtitle_codec: SubtitleCodec::Copy,
                reencode: None,
            });

            let (success, stderr_lines) = run_sidecar_command(
                &app,
                &state,
                crate::constants::BINARY_FFMPEG,
                ffmpeg_copy_args,
                temp_output.path().to_path_buf().into(),
                &path_str,
            )
            .await?;
            file_success = success;

            if !file_success && stderr_indicates_subtitle_incompatibility(&stderr_lines) {
                let (retry_success, retry_stderr) = retry_with_ass_conversion(
                    &app,
                    &state,
                    RetryAssContext {
                        file_path: &file_path,
                        output_file_path: temp_output.path(),
                        subtitle_maps: &subtitle_maps,
                        file_key: &path_str,
                        mode: ConversionMode::Remux,
                        reencode_config: None,
                    },
                )
                .await?;
                file_success = retry_success;

                if !file_success && stderr_indicates_subtitle_incompatibility(&retry_stderr) {
                    file_success = false;
                }
            }

            if !file_success {
                file_success = run_mkvmerge_fallback(
                    &app,
                    &state,
                    &file_path,
                    temp_output.path(),
                    &subtitle_maps,
                    &path_str,
                )
                .await?;
                if file_success {
                    res.ffmpeg_fallback_failures += 1;
                }
            }
        }
        Ok(file_success)
    }
    .await;

    let mut file_success = match run_result {
        Ok(success) => success,
        Err(e) => {
            temp_output.discard().await;
            return Err(e);
        }
    };

    if file_success {
        let verified = crate::output::verify_output(
            &app,
            temp_output.path(),
            source_probe.as_ref(),
            &cancel_token,
        )
        .await;
        let published = match verified {
            Ok(()) => temp_output.finalize(&output_file_path).await,
            Err(e) => Err(e),
        };
        match published {
            Ok(replaced) => {
                if replaced {
                    append_log(&app, crate::constants::LOG_MSG_OUTPUT_REPLACED);
                }
                if let Ok(metadata) = std::fs::metadata(&output_file_path) {
                    res.output_size = metadata.len();
                }
                res.success = true;
                mark_file_processed_async(
                    &app,
                    path_str.clone(),
                    original_size,
                    modified_timestamp,
                    output_file_path.to_string_lossy().into_owned(),
                    options_key.clone(),
                )
                .await;
            }
            Err(e) => {
                append_log(
                    &app,
                    format!("{} {}", crate::constants::LOG_MSG_ERROR_PREFIX, e),
                );
                file_success = false;
            }
        }
    }

    if !file_success {
        res.failed_path = Some(file_name.clone());
        temp_output.discard().await;
        append_log(
            &app,
            "  | [INFO] Discarded unfinished temporary file; any earlier output was kept",
        );
    }

    let root_dir = payload
        .input_directories
        .iter()
        .find(|d| file_path.starts_with(*d))
        .cloned()
        .unwrap_or_default();

    let _ = app.emit(
        crate::constants::EVENT_PROCESS_PROGRESS,
        serde_json::json!({
            "file_completed": &path_str,
            "root_directory": root_dir,
            "success": res.success
        }),
    );

    Ok(res)
}

#[derive(Clone, serde::Serialize)]
pub struct ResourceThrottlePayload {
    pub throttled: bool,
    pub cpu_percent: f32,
    pub available_memory_percent: f32,
}

pub struct ResourceThresholds {
    pub max_cpu_percent: f32,
    pub min_available_mem_percent: f32,
}

impl Default for ResourceThresholds {
    fn default() -> Self {
        Self {
            max_cpu_percent: 90.0,
            min_available_mem_percent: 20.0,
        }
    }
}

/// Executes the `is_system_congested` operation.
pub fn is_system_congested(cpu: f32, avail_pct: f32, thresholds: &ResourceThresholds) -> bool {
    cpu > thresholds.max_cpu_percent || avail_pct < thresholds.min_available_mem_percent
}

/// Executes the `wait_for_resources` operation.
pub async fn wait_for_resources<R: tauri::Runtime>(
    app: &AppHandle<R>,
    state: &tauri::State<'_, AppState>,
    thresholds: &ResourceThresholds,
    cancel_token: &tokio_util::sync::CancellationToken,
) {
    let mut announced = false;
    loop {
        // Sleep first to ensure sysinfo has time to calculate CPU delta,
        // especially immediately after a pipeline abort/start.
        tokio::select! {
            _ = tokio::time::sleep(std::time::Duration::from_millis(200)) => {}
            _ = cancel_token.cancelled() => {
                return;
            }
        }

        let (cpu, avail_pct) = {
            let mut monitor = state.resource_monitor.lock().await;
            let Some(sys) = monitor.as_mut() else {
                return;
            };
            sys.refresh_cpu_usage();
            sys.refresh_memory();
            let cpu = sys.global_cpu_usage();
            let avail_pct = if sys.total_memory() > 0 {
                (sys.available_memory() as f32 / sys.total_memory() as f32) * 100.0
            } else {
                100.0
            };
            (cpu, avail_pct)
        };

        let congested = is_system_congested(cpu, avail_pct, thresholds);

        if !congested {
            if announced {
                let _ = app.emit(
                    crate::constants::EVENT_RESOURCE_THROTTLE,
                    ResourceThrottlePayload {
                        throttled: false,
                        cpu_percent: cpu,
                        available_memory_percent: avail_pct,
                    },
                );
                crate::process::append_log(
                    app,
                    crate::constants::LOG_MSG_SYSTEM_GUARD_RESUME
                        .replacen("{:.1}%", &format!("{:.1}%", cpu), 1)
                        .replacen("{:.1}%", &format!("{:.1}%", avail_pct), 1),
                );
            }
            return;
        }

        if !announced {
            let _ = app.emit(
                crate::constants::EVENT_RESOURCE_THROTTLE,
                ResourceThrottlePayload {
                    throttled: true,
                    cpu_percent: cpu,
                    available_memory_percent: avail_pct,
                },
            );
            crate::process::append_log(
                app,
                crate::constants::LOG_MSG_SYSTEM_GUARD_PAUSE
                    .replacen("{:.1}%", &format!("{:.1}%", cpu), 1)
                    .replacen("{:.1}%", &format!("{:.1}%", avail_pct), 1),
            );
            announced = true;
        }

        tokio::time::sleep(std::time::Duration::from_millis(750)).await;
    }
}

struct ProcessingGuard<'a>(&'a std::sync::atomic::AtomicBool);

impl<'a> Drop for ProcessingGuard<'a> {
    fn drop(&mut self) {
        self.0.store(false, std::sync::atomic::Ordering::SeqCst);
    }
}

/// Executes the `process_video_pipeline` operation.
#[tauri::command]
pub async fn process_video_pipeline<R: tauri::Runtime>(
    app: AppHandle<R>,
    state: tauri::State<'_, AppState>,
    payload: VideoPipelinePayload,
) -> Result<PipelineSummary, AppError> {
    if state
        .is_processing
        .swap(true, std::sync::atomic::Ordering::SeqCst)
    {
        return Err(AppError::Process(
            crate::constants::LOG_MSG_PIPELINE_ACTIVE.into(),
        ));
    }
    let _processing_guard = ProcessingGuard(&state.is_processing);

    validate_payload(&payload)?;

    let cancel_token;
    {
        let mut session = state.process.lock().await;
        *session = crate::models::ProcessSession {
            cancel: tokio_util::sync::CancellationToken::new(),
            output_set: std::collections::HashSet::new(),
            output_dirs: Vec::new(),
            tmp_dirs: Vec::new(),
        };
        cancel_token = session.cancel.clone();
    }

    append_log(&app, "Analyzing targets and indexing directories...");

    let extensions = parse_comma_list(&payload.file_extensions);
    let input_directories = payload.input_directories.clone();
    let recursive = payload.recursive;

    let cancel_token_clone = cancel_token.clone();
    let mut target_files = tokio::task::spawn_blocking(move || {
        let mut target_files = Vec::new();

        for dir_path in &input_directories {
            if cancel_token_clone.is_cancelled() {
                return Err(AppError::Aborted);
            }

            let mut walker = walkdir::WalkDir::new(dir_path);
            if !recursive {
                walker = walker.max_depth(1);
            }

            for entry in walker
                .into_iter()
                .filter_entry(|e| !crate::output::is_internal_dir(e))
                .flatten()
            {
                let path = entry.path();
                if path.is_file()
                    && let Some(ext) = path.extension().and_then(|e| e.to_str())
                    && extensions.contains(&ext.to_lowercase())
                {
                    target_files.push((dir_path.clone(), path.to_path_buf()));
                }
            }
        }
        Ok(target_files)
    })
    .await
    .map_err(|e| AppError::Process(format!("Task join error: {}", e)))??;

    // A stable order keeps the `_1`, `_2` suffixes for same-named outputs identical on every run.
    target_files.sort_by(|a, b| a.1.cmp(&b.1));

    let sweep_roots = payload.input_directories.clone();
    let sweep_recursive = payload.recursive;
    let removed_stale = tokio::task::spawn_blocking(move || {
        let mut removed = Vec::new();
        for root in &sweep_roots {
            for tmp_dir in crate::output::find_tmp_dirs(std::path::Path::new(root), sweep_recursive)
            {
                removed.extend(crate::output::sweep_stale(&tmp_dir));
            }
        }
        removed
    })
    .await
    .unwrap_or_default();
    for name in removed_stale {
        append_log(
            &app,
            format!("{}: {}", crate::constants::LOG_MSG_STALE_TMP_REMOVED, name),
        );
    }

    let total_files = target_files.len();
    let total_bytes: u64 = target_files
        .iter()
        .map(|(_, p)| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0))
        .sum();
    append_log(&app, format!("Scanned file total: {}", total_files));
    // Tell the UI the total as data, so it does not have to parse it out of log text.
    let _ = app.emit(
        crate::constants::EVENT_PROCESS_PROGRESS,
        serde_json::json!({ "scan_total": total_files }),
    );
    append_log(
        &app,
        format!("Scanned file total size: {}", format_bytes(total_bytes)),
    );

    if total_files > 300 {
        let _ = app.emit(crate::constants::EVENT_LARGE_BATCH_WARNING, total_files);
    }

    if total_files == 0 {
        return Ok(PipelineSummary {
            message: "Pipeline terminated: No valid files matched filter parameters.".to_string(),
            original_size_bytes: 0,
            output_size_bytes: 0,
            skipped_files: 0,
            successful_files: 0,
            failed_files: 0,
        });
    }

    let mut successful_files = 0;
    let mut failed_files = 0;
    let mut ffmpeg_fallback_failures = 0;
    let mut reencode_subtitle_retry_attempts = 0;
    let mut reencode_subtitle_retry_successes = 0;
    let mut total_original_bytes: u64 = 0;
    let mut total_output_bytes: u64 = 0;
    let mut failed_paths: Vec<String> = Vec::new();
    let mut skipped_files = 0;

    let concurrency_limit = if payload.conversion_mode == ConversionMode::Reencode {
        payload.reencode_concurrency
    } else {
        payload.remux_concurrency
    };

    let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(concurrency_limit));
    let mut set = tokio::task::JoinSet::new();
    let launch_gate = std::sync::Arc::new(tokio::sync::Mutex::new(()));

    let resource_thresholds = ResourceThresholds::default();

    // Option 2: Grace Period
    // Prime the CPU measurements before sleeping so sysinfo has a baseline.
    {
        if let Some(sys) = state.resource_monitor.lock().await.as_mut() {
            sys.refresh_cpu_usage();
        }
    }

    // Sleep for 1.5 seconds at the very beginning of the pipeline before it begins taking its first measurements,
    // giving the application time to finish its initial spin-up and avoiding false-positive System Guard pauses.
    tokio::select! {
        _ = tokio::time::sleep(std::time::Duration::from_millis(1500)) => {}
        _ = cancel_token.cancelled() => {
            return Err(AppError::Aborted);
        }
    }

    for (index, (queue_dir, file_path)) in target_files.into_iter().enumerate() {
        if cancel_token.is_cancelled() {
            break;
        }

        let permit = tokio::select! {
            res = sem.clone().acquire_owned() => {
                match res {
                    Ok(p) => p,
                    Err(_) => break,
                }
            }
            _ = cancel_token.cancelled() => {
                break;
            }
        };

        wait_for_resources(&app, &state, &resource_thresholds, &cancel_token).await;
        if cancel_token.is_cancelled() {
            break;
        }

        let app_clone = app.clone();
        let payload_clone = payload.clone();
        let cancel_token_clone = cancel_token.clone();
        let launch_gate_clone = launch_gate.clone();

        let failure_root_dir = payload
            .input_directories
            .iter()
            .find(|d| file_path.starts_with(*d))
            .cloned()
            .unwrap_or_default();
        let failure_file_name = file_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("Unknown")
            .to_string();
        let failure_file_key = file_path.to_string_lossy().to_string();

        set.spawn(async move {
            let state = app_clone.state::<AppState>();
            let result = process_one_file(
                app_clone.clone(),
                state.clone(),
                file_path,
                ProcessFileContext {
                    payload: payload_clone,
                    queue_dir,
                    current_index: index + 1,
                    total_files,
                    cancel_token: cancel_token_clone,
                    launch_gate: launch_gate_clone,
                },
            )
            .await;
            drop(permit);
            match result {
                Err(AppError::Aborted) => Err(AppError::Aborted),
                Err(e) => Ok(failed_process_result(
                    &app_clone,
                    &failure_file_name,
                    &failure_file_key,
                    &failure_root_dir,
                    &e,
                )),
                ok => ok,
            }
        });

        if cancel_token.is_cancelled() {
            break;
        }
    }

    while let Some(res) = set.join_next().await {
        match res {
            Ok(Ok(proc_res)) => {
                if proc_res.skipped {
                    skipped_files += 1;
                } else if proc_res.success {
                    successful_files += 1;
                    total_original_bytes += proc_res.original_size;
                    total_output_bytes += proc_res.output_size;
                } else {
                    failed_files += 1;
                    if let Some(path) = proc_res.failed_path {
                        failed_paths.push(path);
                    }
                }
                ffmpeg_fallback_failures += proc_res.ffmpeg_fallback_failures;
                reencode_subtitle_retry_attempts += proc_res.reencode_subtitle_retry_attempts;
                reencode_subtitle_retry_successes += proc_res.reencode_subtitle_retry_successes;
            }
            Ok(Err(e)) => {
                if let AppError::Aborted = e {
                    // Ignored, pipeline will return Aborted soon
                } else {
                    failed_files += 1;
                }
            }
            Err(_) => {
                failed_files += 1;
            }
        }
    }

    remove_empty_tmp_dirs(&state).await;

    if cancel_token.is_cancelled() {
        return Err(AppError::Aborted);
    }

    let _ = app.emit(
        crate::constants::EVENT_PROCESS_PROGRESS,
        serde_json::json!({
            "progress": 100,
            "current_index": total_files,
            "total_files": total_files
        }),
    );

    if payload.conversion_mode != ConversionMode::Reencode && ffmpeg_fallback_failures > 0 {
        append_log(
            &app,
            format!(
                "[METRICS] Session Metrics -> Primary FFmpeg Stream Copy Failures resolved via mkvmerge fallback: {}",
                ffmpeg_fallback_failures
            ),
        );
    }

    if payload.conversion_mode == ConversionMode::Reencode && reencode_subtitle_retry_attempts > 0 {
        let reencode_subtitle_retry_failures =
            reencode_subtitle_retry_attempts - reencode_subtitle_retry_successes;
        append_log(
            &app,
            format!(
                "[METRICS] Session Metrics -> Reencode Subtitle Codec Retries: {} triggered, {} resolved via ASS conversion, {} still failed.",
                reencode_subtitle_retry_attempts,
                reencode_subtitle_retry_successes,
                reencode_subtitle_retry_failures,
            ),
        );
    }

    let summary_header = summary_header_for(successful_files, failed_files, skipped_files);

    let summary_message = format!(
        "{}\n{} Succeeded\n{} Failed\n{} Skipped\nFfmpeg Failures Resolved via mkvmerge: {}\nRe-encode Retry Successes: {}",
        summary_header,
        successful_files,
        failed_files,
        skipped_files,
        ffmpeg_fallback_failures,
        reencode_subtitle_retry_successes
    );

    let final_summary = if !failed_paths.is_empty() {
        format!(
            "{}\nFailed Files:\n  - {}",
            summary_message,
            failed_paths.join("\n  - ")
        )
    } else {
        summary_message
    };

    append_log(&app, final_summary.clone());

    flush_log_writer(&app);
    Ok(PipelineSummary {
        message: final_summary,
        original_size_bytes: total_original_bytes,
        output_size_bytes: total_output_bytes,
        skipped_files,
        successful_files,
        failed_files,
    })
}

/// Executes the `get_sidecar_version` operation.
#[tauri::command]
pub async fn get_sidecar_version<R: tauri::Runtime>(
    app: AppHandle<R>,
    binary_name: String,
) -> Result<String, AppError> {
    let args = if binary_name == crate::constants::BINARY_MKVMERGE {
        vec!["--version".to_string()]
    } else {
        vec!["-version".to_string()]
    };

    let cmd = crate::process::sidecar_command(&app, &binary_name)
        .map_err(|e| AppError::Sidecar(format!("Failed to initialize sidecar configuration: {e}")))?
        .args(args);

    let output = cmd
        .output()
        .await
        .map_err(|e| AppError::Sidecar(format!("Binary execution error: {e}")))?;

    if output.status.success() {
        let stdout_str = String::from_utf8_lossy(&output.stdout);
        if let Some(first_line) = stdout_str.lines().next() {
            return Ok(first_line.to_string());
        }
        Ok(stdout_str.into_owned())
    } else {
        let stderr_str = String::from_utf8_lossy(&output.stderr);
        Err(AppError::Sidecar(format!(
            "Sidecar diagnostic failure: {}",
            stderr_str
        )))
    }
}

/// Executes the `get_encoder_capabilities` operation.
#[tauri::command]
pub async fn get_encoder_capabilities<R: tauri::Runtime>(
    app: AppHandle<R>,
) -> crate::models::EncoderCapabilities {
    let state = app.state::<AppState>();
    if let Some(caps) = state.encoder_caps.get() {
        return caps.clone();
    }

    let mut caps = crate::models::EncoderCapabilities {
        nvenc: false,
        amf: false,
        qsv: false,
        videotoolbox: false,
    };

    let shell = app.shell();
    if let Ok(cmd) = shell.sidecar(crate::constants::BINARY_FFMPEG)
        && let Ok(output) = cmd.args(["-encoders"]).output().await
    {
        let stdout = String::from_utf8_lossy(&output.stdout);

        let has_nvenc = stdout.contains(crate::constants::CODEC_SUFFIX_NVENC);
        let has_amf = stdout.contains(crate::constants::CODEC_SUFFIX_AMF);
        let has_qsv = stdout.contains(crate::constants::CODEC_SUFFIX_QSV);
        let has_videotoolbox = stdout.contains(crate::constants::CODEC_SUFFIX_VIDEOTOOLBOX);

        let test_codec = |app: AppHandle<R>, codec: &'static str| async move {
            if let Ok(test_cmd) = app.shell().sidecar(crate::constants::BINARY_FFMPEG)
                && let Ok(test_out) = test_cmd
                    .args([
                        "-f",
                        "lavfi",
                        "-i",
                        "nullsrc=s=256x256:d=0.1",
                        "-c:v",
                        codec,
                        "-f",
                        "null",
                        "-",
                    ])
                    .output()
                    .await
            {
                return test_out.status.success();
            }
            false
        };

        let (nvenc, amf, qsv, videotoolbox) = tokio::join!(
            async {
                if has_nvenc {
                    test_codec(app.clone(), "hevc_nvenc").await
                } else {
                    false
                }
            },
            async {
                if has_amf {
                    test_codec(app.clone(), "hevc_amf").await
                } else {
                    false
                }
            },
            async {
                if has_qsv {
                    test_codec(app.clone(), "hevc_qsv").await
                } else {
                    false
                }
            },
            async {
                if has_videotoolbox {
                    test_codec(app.clone(), "hevc_videotoolbox").await
                } else {
                    false
                }
            }
        );

        caps.nvenc = nvenc;
        caps.amf = amf;
        caps.qsv = qsv;
        caps.videotoolbox = videotoolbox;
    }

    let _ = state.encoder_caps.set(caps.clone());
    caps
}

/// Removes the session's `.processing_tmp` folders once nothing is left in them.
async fn remove_empty_tmp_dirs(state: &tauri::State<'_, AppState>) {
    let dirs = {
        let mut session = state.process.lock().await;
        std::mem::take(&mut session.tmp_dirs)
    };
    let _ = tokio::task::spawn_blocking(move || {
        for dir in dirs {
            crate::output::remove_dir_if_empty(&dir);
        }
    })
    .await;
}

/// Executes the `abort_video_pipeline` operation.
#[tauri::command]
pub async fn abort_video_pipeline<R: tauri::Runtime>(
    app: AppHandle<R>,
    state: tauri::State<'_, AppState>,
) -> Result<(), AppError> {
    let dirs_to_check = {
        let mut session = state.process.lock().await;

        session.cancel.cancel(); // Trigger CancellationToken

        // We only clean up output_dirs asynchronously; files are cleaned by process_one_file locally
        let dirs = session.output_dirs.clone();

        session.output_dirs.clear();

        dirs
    };

    // The running pipeline removes its own empty .processing_tmp folders once its children
    // have stopped and their temporary files are gone. Removing them here would race that
    // cleanup, take the folder list away from it and leave an empty folder behind.

    for dir in dirs_to_check {
        if dir.exists()
            && dir.is_dir()
            && let Ok(mut entries) = fs::read_dir(&dir)
            && entries.next().is_none()
        {
            if let Err(e) = fs::remove_dir(&dir) {
                append_log(
                    &app,
                    format!(
                        "[ERROR] Failed to remove empty {} directory: {}",
                        crate::constants::DIR_PROCESSED_FILES,
                        e
                    ),
                );
            } else {
                append_log(
                    &app,
                    format!(
                        "Cleaned up empty workspace folder safely: \"{}\"",
                        dir.to_string_lossy()
                    ),
                );
            }
        }
    }

    flush_log_writer(&app);
    Ok(())
}

/// Extension a saved session log must have.
const LOG_FILE_EXTENSION: &str = "log";

/// The web view picks the save location with the OS dialog, but the path still arrives as
/// a plain string, so only accept a `.log` file name here.
fn validate_log_save_path(path: &str) -> Result<&Path, AppError> {
    let target = Path::new(path);
    let has_log_extension = target
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case(LOG_FILE_EXTENSION));
    if path.is_empty() || !has_log_extension || target.file_name().is_none() {
        return Err(AppError::Process(format!(
            "Session logs can only be saved to a .{} file.",
            LOG_FILE_EXTENSION
        )));
    }
    Ok(target)
}

/// Executes the `save_log_file` operation.
#[tauri::command]
pub fn save_log_file<R: tauri::Runtime>(app: AppHandle<R>, path: String) -> Result<(), AppError> {
    let target = validate_log_save_path(&path)?;
    flush_log_writer(&app);

    // Read the logs first so a missing log never truncates an existing target file.
    let mut combined: Vec<u8> = Vec::new();
    if let Ok(log_dir) = app.path().app_log_dir() {
        for file_name in [
            crate::constants::SESSION_LOG_2_FILE,
            crate::constants::SESSION_LOG_1_FILE,
            crate::constants::SESSION_LOG_FILE,
        ] {
            if let Ok(bytes) = std::fs::read(log_dir.join(file_name)) {
                combined.extend_from_slice(&bytes);
            }
        }
    }
    if combined.is_empty() {
        return Err(AppError::Process(
            "No active session log found to save.".to_string(),
        ));
    }

    std::fs::write(target, combined)
        .map_err(|e| AppError::Process(format!("Failed to create target file: {}", e)))
}

/// Executes the `read_session_log` operation.
#[tauri::command]
pub fn read_session_log<R: tauri::Runtime>(app: AppHandle<R>) -> Result<String, AppError> {
    flush_log_writer(&app);
    let mut content = String::new();
    if let Ok(log_dir) = app.path().app_log_dir() {
        for file_name in [
            crate::constants::SESSION_LOG_2_FILE,
            crate::constants::SESSION_LOG_1_FILE,
            crate::constants::SESSION_LOG_FILE,
        ] {
            let log_file = log_dir.join(file_name);
            if log_file.exists()
                && let Ok(text) = std::fs::read_to_string(&log_file)
            {
                content.push_str(&text);
            }
        }
    }
    Ok(content)
}

/// Executes the `initialize_session_log` operation.
#[tauri::command]
pub fn initialize_session_log<R: tauri::Runtime>(app: AppHandle<R>) -> Result<(), AppError> {
    if let Ok(log_dir) = app.path().app_log_dir() {
        if !log_dir.exists() {
            let _ = std::fs::create_dir_all(&log_dir);
        }
        let log_file = log_dir.join(crate::constants::SESSION_LOG_FILE);

        // Release the file lock from the previous session before truncating
        let state = app.state::<AppState>();
        if let Ok(mut guard) = state.log_writer.lock() {
            *guard = None;
        }

        let file = std::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(log_file)
            .map_err(|e| AppError::Process(format!("Failed to initialize session log: {}", e)))?;

        if let Ok(mut guard) = state.log_writer.lock() {
            *guard = Some(crate::models::SessionLog {
                writer: std::io::BufWriter::new(file),
                bytes_written: 0,
            });
        };
    }
    Ok(())
}

/// Executes the `log_message` operation.
#[tauri::command]
pub fn log_message<R: tauri::Runtime>(app: AppHandle<R>, message: String) {
    crate::process::append_log(&app, message);
    flush_log_writer(&app);
}

/// Executes the `check_session_log` operation.
#[tauri::command]
pub fn check_session_log<R: tauri::Runtime>(app: AppHandle<R>) -> Result<bool, AppError> {
    flush_log_writer(&app);
    if let Ok(log_dir) = app.path().app_log_dir() {
        let log_file = log_dir.join(crate::constants::SESSION_LOG_FILE);
        if let Ok(metadata) = std::fs::metadata(&log_file) {
            return Ok(metadata.is_file() && metadata.len() > 0);
        }
    }
    Ok(false)
}

/// Executes the `resolve_existing_parent_path` operation.
pub fn resolve_existing_parent_path(path: &std::path::Path) -> std::path::PathBuf {
    let mut target_path = path.to_path_buf();

    // If the exact folder (like 'processed_files' at the root) doesn't exist
    // because files were processed in nested subfolders, traverse upwards.
    while !target_path.exists() {
        if let Some(parent) = target_path.parent() {
            target_path = parent.to_path_buf();
        } else {
            break;
        }
    }

    target_path
}

/// Rejects anything that is not a directory so `open_folder` never opens or runs a file.
pub fn ensure_directory(path: &std::path::Path) -> Result<(), AppError> {
    if path.is_dir() {
        Ok(())
    } else {
        Err(AppError::Process(format!(
            "Refusing to open a non-directory path: {}",
            path.display()
        )))
    }
}

/// Executes the `open_folder` operation.
#[tauri::command]
pub fn open_folder<R: tauri::Runtime>(app: AppHandle<R>, path: String) -> Result<(), AppError> {
    let target_path = resolve_existing_parent_path(std::path::Path::new(&path));
    ensure_directory(&target_path)?;
    let resolved_path = target_path.to_string_lossy().to_string();

    app.opener()
        .open_path(resolved_path, None::<&str>)
        .map_err(|e| AppError::Process(format!("Failed to open folder: {}", e)))?;
    Ok(())
}

/// Executes the `clear_processing_history` operation.
#[tauri::command]
pub async fn clear_processing_history(state: tauri::State<'_, AppState>) -> Result<(), AppError> {
    let db_guard = state.db.lock().await;
    if let Some(db) = db_guard.as_ref() {
        crate::history::clear_history(db)?;
    }
    Ok(())
}

/// Returns the pending message about the history database (damaged and replaced, or
/// unavailable) once, then clears it, so the page can show it after it has loaded.
#[tauri::command]
pub fn take_history_notice(state: tauri::State<'_, AppState>) -> Option<String> {
    state
        .history_notice
        .lock()
        .ok()
        .and_then(|mut slot| slot.take())
}

/// Executes the `get_history_count` operation.
#[tauri::command]
pub async fn get_history_count(state: tauri::State<'_, AppState>) -> Result<i64, AppError> {
    let db_guard = state.db.lock().await;
    if let Some(db) = db_guard.as_ref() {
        crate::history::get_history_count(db)
    } else {
        Ok(0)
    }
}

fn format_bytes(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;
    const TB: u64 = GB * 1024;

    if bytes >= TB {
        format!("{:.2} TB", bytes as f64 / TB as f64)
    } else if bytes >= GB {
        format!("{:.2} GB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.2} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.2} KB", bytes as f64 / KB as f64)
    } else {
        format!("{} Bytes", bytes)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn summary_header_reflects_outcome() {
        use crate::constants::{
            SUMMARY_HEADER_FAILED, SUMMARY_HEADER_PARTIAL, SUMMARY_HEADER_SUCCESS,
        };
        assert_eq!(summary_header_for(3, 0, 1), SUMMARY_HEADER_SUCCESS);
        assert_eq!(summary_header_for(0, 0, 0), SUMMARY_HEADER_SUCCESS);
        assert_eq!(summary_header_for(2, 1, 0), SUMMARY_HEADER_PARTIAL);
        assert_eq!(summary_header_for(0, 1, 2), SUMMARY_HEADER_PARTIAL);
        assert_eq!(summary_header_for(0, 3, 0), SUMMARY_HEADER_FAILED);
    }

    use super::*;

    #[test]
    fn qsv_accepts_standard_presets() {
        use crate::models::{Preset, VideoCodec};
        assert!(validate_preset_codec_compat(&VideoCodec::HevcQsv, &Preset::Fast).is_ok());
        assert!(validate_preset_codec_compat(&VideoCodec::HevcQsv, &Preset::P4).is_err());
    }

    #[test]
    fn nvenc_rejects_standard_presets() {
        use crate::models::{Preset, VideoCodec};
        assert!(validate_preset_codec_compat(&VideoCodec::HevcNvenc, &Preset::P4).is_ok());
        assert!(validate_preset_codec_compat(&VideoCodec::HevcNvenc, &Preset::Fast).is_err());
    }

    #[test]
    fn software_codec_accepts_x264_presets() {
        use crate::models::{Preset, VideoCodec};
        assert!(validate_preset_codec_compat(&VideoCodec::Libx265, &Preset::Veryslow).is_ok());
        assert!(validate_preset_codec_compat(&VideoCodec::Libx265, &Preset::P1).is_err());
    }

    #[test]
    fn amf_and_videotoolbox_tests() {
        use crate::models::{Preset, VideoCodec};
        assert!(validate_preset_codec_compat(&VideoCodec::HevcAmf, &Preset::Quality).is_ok());
        assert!(validate_preset_codec_compat(&VideoCodec::HevcAmf, &Preset::P1).is_err());
        assert!(
            validate_preset_codec_compat(&VideoCodec::HevcVideotoolbox, &Preset::Default).is_ok()
        );
        assert!(
            validate_preset_codec_compat(&VideoCodec::HevcVideotoolbox, &Preset::Fast).is_err()
        );
    }

    #[test]
    fn test_validate_payload_hdd_remux_clamping() {
        use crate::models::{
            ConversionMode, Preset, StorageType, VideoCodec, VideoPipelinePayload,
        };
        let mut payload = VideoPipelinePayload {
            input_directories: vec![std::env::temp_dir().to_string_lossy().into_owned()],
            file_extensions: "mkv".into(),
            recursive: true,
            subtitle_tracks: "eng".into(),
            output_extension: "mp4".into(),
            conversion_mode: ConversionMode::Remux,
            video_codec: VideoCodec::Libx264,
            preset: Preset::Default,
            crf: "23".into(),
            reencode_concurrency: 4,
            remux_concurrency: 2,
            storage_type: StorageType::Hdd,
        };

        // HDD + Remux + remux_concurrency > 1 should fail
        assert!(validate_payload(&payload).is_err());

        // HDD + Remux + remux_concurrency == 1 should pass
        payload.remux_concurrency = 1;
        assert!(validate_payload(&payload).is_ok());

        // HDD + Reencode + reencode_concurrency > 1 should pass (reencode concurrency is decoupled)
        payload.conversion_mode = ConversionMode::Reencode;
        payload.video_codec = VideoCodec::HevcNvenc; // Hardware codec allows > 2
        payload.preset = Preset::P4;
        payload.reencode_concurrency = 4;
        payload.remux_concurrency = 2; // ignored during Reencode validation for HDD
        assert!(validate_payload(&payload).is_ok());

        // SSD + Remux + remux_concurrency > 1 should pass
        payload.storage_type = StorageType::Ssd;
        payload.conversion_mode = ConversionMode::Remux;
        payload.remux_concurrency = 4;
        assert!(validate_payload(&payload).is_ok());
    }

    #[test]
    fn log_save_path_must_be_a_log_file() {
        assert!(validate_log_save_path("/tmp/session_20260101.log").is_ok());
        assert!(validate_log_save_path("C:\\logs\\SESSION.LOG").is_ok());
        for bad in ["", "/tmp/payload.exe", "/tmp/noextension", "/tmp/dir/"] {
            assert!(validate_log_save_path(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn scan_directory_reports_relative_paths_for_nested_files() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join("a")).unwrap();
        std::fs::create_dir_all(root.path().join("b")).unwrap();
        std::fs::write(root.path().join("a").join("x.mkv"), b"1").unwrap();
        std::fs::write(root.path().join("b").join("x.mkv"), b"22").unwrap();
        std::fs::write(root.path().join("top.mkv"), b"333").unwrap();

        let stats = super::scan_directory(root.path(), &["mkv".to_string()], true);
        let mut names: Vec<String> = stats.files.iter().map(|f| f.name.clone()).collect();
        names.sort();

        let expected = |parts: &[&str]| {
            parts
                .iter()
                .collect::<std::path::PathBuf>()
                .to_string_lossy()
                .into_owned()
        };
        assert_eq!(
            names,
            vec![
                expected(&["a", "x.mkv"]),
                expected(&["b", "x.mkv"]),
                "top.mkv".to_string()
            ]
        );
        for file in &stats.files {
            assert!(root.path().join(&file.name).is_file());
        }
    }

    #[test]
    fn output_extension_is_restricted() {
        for ok in ["mkv", ".mp4", "MKV", "webm", "a1b2c3d4"] {
            assert!(validate_output_extension(ok).is_ok(), "{ok}");
        }
        for bad in [
            "",
            ".",
            "mkv:x",
            "a/b",
            "a\\b",
            "m kv",
            "toolongext",
            "mk.v",
            "mkv\u{e9}",
        ] {
            assert!(validate_output_extension(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn concurrency_must_be_in_range() {
        use crate::models::{Preset, StorageType, VideoCodec};
        let mut payload = VideoPipelinePayload {
            input_directories: vec![std::env::temp_dir().to_string_lossy().into_owned()],
            file_extensions: "mkv".into(),
            recursive: false,
            subtitle_tracks: "eng".into(),
            output_extension: "mkv".into(),
            conversion_mode: ConversionMode::Remux,
            video_codec: VideoCodec::Libx264,
            preset: Preset::Default,
            crf: "23".into(),
            reencode_concurrency: 0,
            remux_concurrency: 0,
            storage_type: StorageType::Ssd,
        };
        // Remux validates remux_concurrency only; the unused reencode value is ignored.
        assert!(validate_payload(&payload).is_err());
        payload.remux_concurrency = 1;
        assert!(validate_payload(&payload).is_ok());
        payload.remux_concurrency = MAX_CONCURRENCY + 1;
        assert!(validate_payload(&payload).is_err());
        payload.remux_concurrency = MAX_CONCURRENCY;
        assert!(validate_payload(&payload).is_ok());

        payload.input_directories = vec!["relative/dir".into()];
        assert!(validate_payload(&payload).is_err());
        payload.input_directories = vec!["-rf".into()];
        assert!(validate_payload(&payload).is_err());
    }

    #[test]
    fn test_ensure_directory() {
        let temp = std::env::temp_dir();
        assert!(super::ensure_directory(&temp).is_ok());

        let file = temp.join("ensure_directory_test_file.txt");
        std::fs::write(&file, b"x").unwrap();
        assert!(super::ensure_directory(&file).is_err());
        std::fs::remove_file(&file).unwrap();
    }

    #[test]
    fn test_resolve_existing_parent_path() {
        let temp = std::env::temp_dir();

        // Exact existing path
        assert_eq!(super::resolve_existing_parent_path(&temp), temp);

        // Non-existent target, existing parent
        let fake_child = temp.join("does_not_exist_12345");
        assert_eq!(super::resolve_existing_parent_path(&fake_child), temp);

        // Multiple levels of non-existent targets
        let deep_fake = temp
            .join("fake1_12345")
            .join("fake2_12345")
            .join("fake3_12345");
        assert_eq!(super::resolve_existing_parent_path(&deep_fake), temp);
    }

    #[test]
    fn test_is_system_congested() {
        let thresholds = ResourceThresholds {
            max_cpu_percent: 90.0,
            min_available_mem_percent: 20.0,
        };

        // Normal state
        assert!(!is_system_congested(50.0, 50.0, &thresholds));

        // CPU maxed
        assert!(is_system_congested(95.0, 50.0, &thresholds));

        // Mem starved
        assert!(is_system_congested(50.0, 10.0, &thresholds));

        // Edge case bounds
        assert!(!is_system_congested(90.0, 20.0, &thresholds));
    }

    #[test]
    fn test_validate_character_list() {
        // Valid
        assert!(super::validate_character_list("eng,spa", "Subtitle", false).is_ok());
        assert!(super::validate_character_list("mp4,mkv", "Ext", false).is_ok());

        // Invalid chars
        assert!(super::validate_character_list("eng,spa!?", "Subtitle", false).is_err());

        // Let's see how parse_comma_list handles space. parse_comma_list trims.
        // So "mp4, mkv" becomes ["mp4", "mkv"] which is valid.
        assert!(super::validate_character_list("mp4, mkv", "Ext", false).is_ok());

        // But internal spaces like "m p 4"
        assert!(super::validate_character_list("m p 4", "Ext", false).is_err());

        // Hyphen allowed
        assert!(super::validate_character_list("zh-CN,eng", "Subtitle", true).is_ok());
        assert!(super::validate_character_list("zh-CN", "Subtitle", false).is_err());
    }

    #[test]
    fn test_scan_directory() {
        let temp_dir = std::env::temp_dir().join(format!(
            "mkv_test_scan_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::SystemTime::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&temp_dir).unwrap();

        let file1 = temp_dir.join("test1.mkv");
        let file2 = temp_dir.join("test2.mp4");
        let sub_dir = temp_dir.join("sub");
        std::fs::create_dir_all(&sub_dir).unwrap();
        let file3 = sub_dir.join("test3.mkv");

        std::fs::write(&file1, "dummy").unwrap();
        std::fs::write(&file2, "dummy").unwrap();
        std::fs::write(&file3, "dummy").unwrap();

        // Test non-recursive
        let stats = super::scan_directory(&temp_dir, &["mkv".to_string()], false);
        assert!(stats.exists);
        assert_eq!(stats.file_count, 1);
        assert_eq!(stats.files.len(), 1);
        assert_eq!(stats.files[0].name, "test1.mkv");

        // Test recursive
        let stats_rec = super::scan_directory(&temp_dir, &["mkv".to_string()], true);
        assert_eq!(stats_rec.file_count, 2);

        // Test multiple extensions
        let stats_multi =
            super::scan_directory(&temp_dir, &["mkv".to_string(), "mp4".to_string()], false);
        assert_eq!(stats_multi.file_count, 2);

        // Test non-existent path
        let stats_none = super::scan_directory(
            &temp_dir.join("does_not_exist"),
            &["mkv".to_string()],
            false,
        );
        assert!(!stats_none.exists);
        assert_eq!(stats_none.file_count, 0);

        std::fs::remove_dir_all(temp_dir).unwrap();
    }
}
