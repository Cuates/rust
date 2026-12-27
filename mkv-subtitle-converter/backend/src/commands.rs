use indexmap::IndexMap;
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use tauri::ipc::Channel;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

/// Tauri event emitted when a large batch (>300 files) is detected.
pub const EVENT_LARGE_BATCH_WARNING: &str = "large-batch-warning";

use crate::error::AppError;
use crate::models::{
    AppState, CollisionPolicy, ConversionMode, DirectoryStats, FileStat, FolderReportStatus,
    IpcPayloadData, RunSummary, SourceCounts, SourceKind, SubtitleMetadata,
};
use crate::process::{
    FileOutcome, append_log, flush_log_writer, process_one_loose_srt, process_one_mkv_file,
};
use crate::work::{CollisionResolver, discover_work};

// =============================================================================
// PRIMARY PROCESSING COMMAND
// =============================================================================

type FolderResultsMap = HashMap<String, (Vec<SubtitleMetadata>, Vec<crate::models::FailedFile>)>;

/// Per-source tally of how every discovered file ended.
///
/// Every file ends in exactly one bucket, so for each source
/// `found = succeeded + failed + skipped + skipped_existing + no_tracks + not_started`.
#[derive(Debug, Default)]
pub struct RunTally {
    embedded: SourceCounts,
    loose: SourceCounts,
}

impl RunTally {
    fn counts_mut(&mut self, kind: SourceKind) -> &mut SourceCounts {
        match kind {
            SourceKind::Embedded => &mut self.embedded,
            SourceKind::Loose => &mut self.loose,
        }
    }

    pub fn add_found(&mut self, kind: SourceKind, n: usize) {
        self.counts_mut(kind).found += n;
    }

    pub fn record(&mut self, kind: SourceKind, category: &FileCategory) {
        let c = self.counts_mut(kind);
        match category {
            FileCategory::Success => c.succeeded += 1,
            FileCategory::Failed => c.failed += 1,
            FileCategory::HistorySkipped | FileCategory::Ghost => c.skipped += 1,
            FileCategory::ExistingSkipped => c.skipped_existing += 1,
            FileCategory::NoTracks => c.no_tracks += 1,
        }
    }

    /// An unexpected error while processing a file counts as a failure.
    pub fn record_error(&mut self, kind: SourceKind) {
        self.counts_mut(kind).failed += 1;
    }

    /// Fills `not_started` (files cancelled before they finished) and returns the totals.
    pub fn into_summary(mut self) -> RunSummary {
        for c in [&mut self.embedded, &mut self.loose] {
            let done = c.succeeded + c.failed + c.skipped + c.skipped_existing + c.no_tracks;
            c.not_started = c.found.saturating_sub(done);
        }
        let (e, l) = (&self.embedded, &self.loose);
        RunSummary {
            succeeded_files: e.succeeded + l.succeeded,
            failed_files: e.failed + l.failed,
            skipped_files: e.skipped + l.skipped,
            skipped_existing: e.skipped_existing + l.skipped_existing,
            no_tracks_files: e.no_tracks + l.no_tracks,
            not_started_files: e.not_started + l.not_started,
            embedded: self.embedded,
            loose: self.loose,
            ..RunSummary::default()
        }
    }
}

/// Removes the given temporary directories, but only the ones that are empty.
/// A directory with anything in it is left alone: there is no wildcard sweep.
pub fn remove_empty_tmp_dirs(dirs: &HashSet<PathBuf>) -> usize {
    dirs.iter()
        .filter(|d| std::fs::remove_dir(d).is_ok())
        .count()
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn process_mkv_directory<R: tauri::Runtime>(
    app: AppHandle<R>,
    state: tauri::State<'_, AppState>,
    paths: Vec<String>,
    recursive: bool,
    concurrency: usize,
    mode: ConversionMode,
    collision: CollisionPolicy,
    delete_source_srt: bool,
    on_progress: Channel<IpcPayloadData>,
) -> Result<RunSummary, AppError> {
    // A queue entry must be a folder. A file path would be walked as a one-item folder.
    if let Some(bad) = paths.iter().find(|p| !Path::new(p).is_dir()) {
        return Err(AppError::Process {
            message: format!("Not a folder: {}", bad),
        });
    }

    // --- Reset session state ---
    let cancel_token = {
        let mut session = state.process.lock().await;
        session.cancel = tokio_util::sync::CancellationToken::new();
        session.active_paths = paths.clone();
        session.session_output_files.clear();
        session.tmp_dirs.clear();
        session.children.clear();
        session.cancel.clone()
    };

    // --- Startup log messages ---
    append_log(
        &app,
        format!(
            "Session started at: {}",
            chrono::Local::now().format("%-m/%-d/%Y, %-I:%M:%S %p")
        ),
    );
    append_log(&app, "🚀 Initializing Core Engine Components...");

    // Loose-only runs never touch FFmpeg, so they do not look the sidecars up.
    if mode.includes_embedded() {
        let (ffmpeg_res, ffprobe_res) = tokio::join!(
            get_sidecar_version(app.clone(), "ffmpeg".to_string()),
            get_sidecar_version(app.clone(), "ffprobe".to_string())
        );

        for (binary, res) in [("ffmpeg", ffmpeg_res), ("ffprobe", ffprobe_res)] {
            match res {
                Ok(ver) => append_log(&app, format!("📦 Sidecar {}: {}", binary, ver)),
                Err(_) => append_log(&app, format!("📦 Sidecar {}: Unknown", binary)),
            }
        }
    }
    append_log(
        &app,
        format!(
            "Mode: {:?} · Existing files: {:?}{}",
            mode,
            collision,
            if mode.includes_loose() && delete_source_srt {
                " · Verified .srt sources will be deleted"
            } else {
                ""
            }
        ),
    );

    // A run killed earlier can leave intermediate files behind; remove ours before starting.
    {
        let sweep_paths = paths.clone();
        let swept = tokio::task::spawn_blocking(move || {
            crate::work::sweep_stale_tmp(&sweep_paths, recursive)
        })
        .await
        .unwrap_or(0);
        if swept > 0 {
            append_log(
                &app,
                format!(
                    "  ℹ Removed {} leftover temporary file(s) from an earlier run",
                    swept
                ),
            );
        }
    }

    // --- Discover work (C-3: Wrap in spawn_blocking) ---
    let paths_clone = paths.clone();
    let all_items =
        tokio::task::spawn_blocking(move || discover_work(&paths_clone, recursive, mode))
            .await
            .unwrap_or_default();

    let total_count = all_items.len();
    let mut tally = RunTally::default();
    let mut folder_counts = HashMap::new();
    for item in &all_items {
        *folder_counts.entry(item.root.clone()).or_insert(0) += 1;
        tally.add_found(item.kind, 1);
    }
    let mkv_count = tally.embedded.found;
    let srt_count = tally.loose.found;

    let _ = on_progress.send(IpcPayloadData::StartedScanned {
        total_count,
        folder_counts: folder_counts.clone(),
        mkv_count,
        srt_count,
    });
    append_log(
        &app,
        format!(
            "Analysis complete: Found {} MKV file(s) and {} loose SRT file(s) across {} folder(s).",
            mkv_count,
            srt_count,
            paths.len()
        ),
    );

    if total_count == 0 {
        // M-2: Removed redundant Finished emit
        return Ok(tally.into_summary());
    }

    if total_count > 300 {
        let _ = app.emit(EVENT_LARGE_BATCH_WARNING, total_count);
    }

    // --- History Cache (P-4) ---
    let history_cache = tokio::task::spawn_blocking({
        let app_clone = app.clone();
        move || {
            let st = app_clone.state::<AppState>();
            let guard = st.db.blocking_lock();
            if let Some(db) = guard.as_ref() {
                crate::history::load_cache(db).unwrap_or_default()
            } else {
                HashSet::new()
            }
        }
    })
    .await
    .unwrap_or_default();

    let history_cache = Arc::new(history_cache);
    let resolver = Arc::new(CollisionResolver::new(collision));
    let new_history_records = Arc::new(tokio::sync::Mutex::new(HashSet::new()));

    // --- Shared counters ---
    let files_processed = Arc::new(AtomicUsize::new(0));
    let tracks_converted = Arc::new(AtomicUsize::new(0));
    let sources_deleted = Arc::new(AtomicUsize::new(0));
    let tally = Arc::new(std::sync::Mutex::new(tally));

    // --- Per-folder result accumulator: folder_path → (successes, failures) ---
    let results: Arc<tokio::sync::Mutex<FolderResultsMap>> =
        Arc::new(tokio::sync::Mutex::new(HashMap::new()));
    {
        let mut r = results.lock().await;
        for path in &paths {
            r.insert(path.clone(), (Vec::new(), Vec::new()));
        }
    }

    let start_instant = std::time::Instant::now();

    // --- Concurrent processing via JoinSet + Semaphore (Per Folder) ---
    let actual_concurrency = if concurrency > 0 { concurrency } else { 1 };
    let sem = Arc::new(Semaphore::new(actual_concurrency));
    let mut join_set: JoinSet<String> = JoinSet::new();
    let mut announced_folders = HashSet::new(); // H-4: Deduplicate FolderStatusUpdate

    for path_str in &paths {
        for item in all_items.iter().filter(|i| &i.root == path_str) {
            if cancel_token.is_cancelled() {
                break;
            }

            let permit = match sem.clone().acquire_owned().await {
                Ok(p) => p,
                Err(_) => break,
            };

            // H-4: Only announce folder processing once
            if !announced_folders.contains(&item.root) {
                announced_folders.insert(item.root.clone());
                let _ = on_progress.send(IpcPayloadData::FolderStatusUpdate {
                    folder: item.root.clone(),
                    status: "processing".into(),
                });
            }

            let app_clone = app.clone();
            let cancel_clone = cancel_token.clone();
            let on_progress_clone = on_progress.clone();
            let results_clone = results.clone();
            let fp_clone = files_processed.clone();
            let tc_clone = tracks_converted.clone();
            let sd_clone = sources_deleted.clone();
            let tally_clone = tally.clone();
            let history_cache_clone = history_cache.clone();
            let resolver_clone = resolver.clone();
            let new_history_records_clone = new_history_records.clone();
            let folder_owned = item.root.clone();
            let file_owned = item.path.clone();
            let kind = item.kind;

            join_set.spawn(async move {
                let _permit = permit;

                if cancel_clone.is_cancelled() {
                    return folder_owned;
                }

                let ctx = crate::process::ProcessContext {
                    app: &app_clone,
                    file_path: &file_owned,
                    root_dir: &folder_owned,
                    cancel_token: &cancel_clone,
                    on_progress: &on_progress_clone,
                    files_processed: &fp_clone,
                    tracks_converted: &tc_clone,
                    sources_deleted: &sd_clone,
                    history_cache: &history_cache_clone,
                    resolver: &resolver_clone,
                    new_history_records: &new_history_records_clone,
                };
                let outcome = match kind {
                    SourceKind::Embedded => process_one_mkv_file(ctx).await,
                    SourceKind::Loose => process_one_loose_srt(ctx, delete_source_srt).await,
                };

                match outcome {
                    Ok((convs, fails, outcome)) => {
                        let category = classify_result(&convs, &fails, outcome);
                        tally_clone
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .record(kind, &category);

                        let mut r = results_clone.lock().await;
                        if let Some(entry) = r.get_mut(&folder_owned) {
                            entry.0.extend(convs);
                            entry.1.extend(fails);
                        }
                    }
                    Err(AppError::Aborted) => {}
                    Err(e) => {
                        tally_clone
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .record_error(kind);
                        append_log(
                            &app_clone,
                            format!("  | [ERROR] Unexpected file error: {}", e),
                        );
                    }
                }
                folder_owned
            });
        }
    }

    let mut completed_per_folder = HashMap::new();
    let mut any_success_dir = String::new();
    let mut any_failure_dir = String::new();
    let mut folder_statuses: IndexMap<String, &str> = IndexMap::new();
    // Reports are held back and written only when the run was not cancelled, so a cancelled
    // run never replaces or removes the reports of an earlier run.
    let mut pending_reports: Vec<(PathBuf, String)> = Vec::new();

    // Handle folders with 0 files immediately
    for path_str in &paths {
        if folder_counts.get(path_str).unwrap_or(&0) == &0 {
            folder_statuses.insert(path_str.clone(), "skipped");
            let _ = on_progress.send(IpcPayloadData::FolderStatusUpdate {
                folder: path_str.clone(),
                status: "skipped".into(),
            });
        }
    }

    while let Some(res) = join_set.join_next().await {
        if let Ok(folder_path) = res {
            let count = completed_per_folder.entry(folder_path.clone()).or_insert(0);
            *count += 1;

            if let Some(&total) = folder_counts.get(&folder_path)
                && *count == total
            {
                // Folder finished
                let mut status = "skipped";
                let root_path = Path::new(&folder_path);

                let mut conv_list = Vec::new();
                let mut fail_list = Vec::new();

                {
                    let results_map = results.lock().await;
                    if let Some((c, f)) = results_map.get(&folder_path) {
                        conv_list = c.clone();
                        fail_list = f.clone();
                    }
                }

                let success_count = conv_list.len();
                let fail_count = fail_list.len();

                if success_count > 0 && fail_count == 0 {
                    status = "done";
                } else if success_count == 0 && fail_count > 0 {
                    status = "error";
                } else if success_count > 0 && fail_count > 0 {
                    status = "warning";
                }

                if !conv_list.is_empty() {
                    conv_list.sort_by(sort_natural);

                    let mut report = IndexMap::new();
                    report.insert("target_folder", json!(folder_path));
                    report.insert(
                        "timestamp",
                        json!(chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()),
                    );
                    report.insert("files", json!(conv_list));

                    pending_reports.push((
                        root_path.join("converted_files.json"),
                        serde_json::to_string_pretty(&report).unwrap_or_default(),
                    ));
                    if any_success_dir.is_empty() {
                        any_success_dir = folder_path.clone();
                    }
                }

                if !fail_list.is_empty() {
                    fail_list.sort_by(|a, b| a.path.cmp(&b.path));

                    let mut report = IndexMap::new();
                    report.insert("target_folder", json!(folder_path));
                    report.insert(
                        "timestamp",
                        json!(chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()),
                    );
                    report.insert("failed_files", json!(fail_list));

                    pending_reports.push((
                        root_path.join("failed_files.json"),
                        serde_json::to_string_pretty(&report).unwrap_or_default(),
                    ));
                    if any_failure_dir.is_empty() {
                        any_failure_dir = folder_path.clone();
                    }
                }

                folder_statuses.insert(folder_path.clone(), status);

                let _ = on_progress.send(IpcPayloadData::FolderStatusUpdate {
                    folder: folder_path.clone(),
                    status: status.into(),
                });
            }
        }
    }

    // --- Flush history cache (P-4) ---
    {
        let new_records = new_history_records.lock().await.clone();
        if !new_records.is_empty() {
            tokio::task::spawn_blocking({
                let app_clone = app.clone();
                move || {
                    let st = app_clone.state::<AppState>();
                    let mut guard = st.db.blocking_lock();
                    if let Some(db) = guard.as_mut() {
                        let _ = crate::history::flush_cache(db, &new_records);
                    }
                }
            })
            .await
            .unwrap_or_default();
        }
    }

    let cancelled = cancel_token.is_cancelled();
    let delta = start_instant.elapsed();

    if !cancelled {
        for (path, text) in pending_reports {
            tokio::fs::write(path, text).await.ok();
        }
    }

    // --- Post-processing ---
    {
        let mut session = state.process.lock().await;
        if cancelled {
            for path in session.session_output_files.drain(..) {
                if path.exists() {
                    let _ = std::fs::remove_file(&path);
                }
            }
        }
        // Temporary folders are removed after every run, but only when they are empty.
        remove_empty_tmp_dirs(&session.tmp_dirs);
        session.tmp_dirs.clear();
        session.active_paths.clear();
    }

    let mut summary =
        std::mem::take(&mut *tally.lock().unwrap_or_else(|e| e.into_inner())).into_summary();
    summary.cancelled = cancelled;
    summary.seconds = delta.as_secs();
    summary.milliseconds = delta.subsec_millis();
    summary.source_deleted = sources_deleted.load(Ordering::Relaxed);
    summary.folder_statuses = folder_statuses
        .into_iter()
        .map(|(k, v)| (k, v.to_string()))
        .collect();

    if cancelled {
        append_log(
            &app,
            "🛑 Processing aborted. Session files have been cleaned up.",
        );
        flush_log_writer(&app);
        let _ = on_progress.send(IpcPayloadData::Cancelled("Interrupted.".into()));
        return Ok(summary);
    }

    let results_map = results.lock().await;
    let total_tracks_success: usize = results_map.values().map(|(c, _)| c.len()).sum();
    let total_tracks_fails: usize = results_map.values().map(|(_, f)| f.len()).sum();

    let mut time_parts = Vec::new();
    let (hours, minutes, seconds) = (
        delta.as_secs() / 3600,
        (delta.as_secs() % 3600) / 60,
        delta.as_secs() % 60,
    );
    if hours > 0 {
        time_parts.push(format!("{}h", hours));
    }
    if minutes > 0 {
        time_parts.push(format!("{}m", minutes));
    }
    if seconds > 0 {
        time_parts.push(format!("{}s", seconds));
    }
    time_parts.push(format!("{}ms", delta.subsec_millis()));

    append_log(
        &app,
        format!(
            "Conversion Complete!\nFiles: {} Succeeded, {} Failed, {} Skipped, {} Already Exist, {} No Tracks.\nSubtitles: {} Converted, {} Failed.{}\nSession finished at: {}\nTotal Conversion Time: {}",
            summary.succeeded_files,
            summary.failed_files,
            summary.skipped_files,
            summary.skipped_existing,
            summary.no_tracks_files,
            total_tracks_success,
            total_tracks_fails,
            if summary.source_deleted > 0 {
                format!("\nSource .srt files deleted: {}", summary.source_deleted)
            } else {
                String::new()
            },
            chrono::Local::now().format("%-m/%-d/%Y, %-I:%M:%S %p"),
            time_parts.join(" ")
        ),
    );
    flush_log_writer(&app);

    summary.success_file = any_success_dir;
    summary.failure_file = any_failure_dir;

    // M-2: Removed redundant Finished emit. Frontend uses invoke result.
    Ok(summary)
}

// =============================================================================
// ABORT COMMAND
// =============================================================================

#[tauri::command]
pub async fn abort_mkv_directory_processing(
    state: tauri::State<'_, AppState>,
) -> Result<(), AppError> {
    let mut session = state.process.lock().await;
    session.cancel.cancel();

    for (_, child) in session.children.drain() {
        let _ = child.kill();
    }

    Ok(())
}

// =============================================================================
// FILE REVEAL COMMAND
// =============================================================================

#[tauri::command]
pub fn show_item_in_folder(path: String) -> Result<(), AppError> {
    let path_buf = std::path::PathBuf::from(&path);
    if !path_buf.exists() {
        return Err(AppError::Process {
            message: format!("The target path does not exist: {}", path),
        });
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let win_path = path_buf.to_string_lossy().replace('/', "\\");
        std::process::Command::new("explorer.exe")
            .raw_arg(format!("/select,\"{}\"", win_path))
            .spawn()
            .map_err(|e| AppError::Process {
                message: format!("Windows Explorer failed: {}", e),
            })?;
    }

    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .args(["-R", &path_buf.to_string_lossy()])
            .spawn()
            .map_err(|e| AppError::Process {
                message: e.to_string(),
            })?;
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        if let Some(parent) = path_buf.parent() {
            std::process::Command::new("xdg-open")
                .arg(parent.to_string_lossy().as_ref())
                .spawn()
                .map_err(|e| AppError::Process {
                    message: e.to_string(),
                })?;
        }
    }

    Ok(())
}

// =============================================================================
// FOLDER REPORT STATUS
// =============================================================================

#[tauri::command]
pub fn check_folder_reports(
    paths: Vec<String>,
) -> Result<HashMap<String, FolderReportStatus>, AppError> {
    let mut results = HashMap::new();
    for path_str in paths {
        let base = Path::new(&path_str);
        results.insert(
            path_str.clone(),
            FolderReportStatus {
                has_success: base.join("converted_files.json").exists(),
                has_failure: base.join("failed_files.json").exists(),
            },
        );
    }
    Ok(results)
}

// =============================================================================
// DIRECTORY STATS & REPORTS
// =============================================================================

#[tauri::command]
pub async fn read_report_file(dir_path: String, report_type: String) -> Result<String, AppError> {
    let filename = if report_type == "success" {
        "converted_files.json"
    } else {
        "failed_files.json"
    };
    let path = Path::new(&dir_path).join(filename);
    tokio::fs::read_to_string(path).await.map_err(AppError::Io)
}
// =============================================================================

/// Counts what a run in `mode` would find under `dir`.
///
/// `file_count`, `total_size_bytes` and `files` cover every counted file (MKVs and/or loose SRTs).
pub fn compute_directory_stats(
    dir: &Path,
    recursive: bool,
    mode: ConversionMode,
) -> DirectoryStats {
    if !dir.is_dir() {
        return DirectoryStats {
            exists: false,
            file_count: 0,
            total_size_bytes: 0,
            mkv_count: 0,
            srt_count: 0,
            files: Vec::new(),
        };
    }

    let root = dir.to_string_lossy().into_owned();
    let mut found: Vec<PathBuf> = Vec::new();
    let mut mkv_count = 0usize;
    let mut srt_count = 0usize;

    if mode.includes_embedded() {
        let mkvs = crate::work::walk_by_extension(&root, recursive, "mkv");
        mkv_count = mkvs.len();
        found.extend(mkvs);
    }
    if mode.includes_loose() {
        let srts: Vec<PathBuf> = crate::work::walk_by_extension(&root, recursive, "srt")
            .into_iter()
            .filter(|p| !crate::work::is_extraction_leftover(p))
            .collect();
        srt_count = srts.len();
        found.extend(srts);
    }

    let mut total_size_bytes = 0u64;
    let mut files = Vec::with_capacity(found.len());
    for p in &found {
        let size_bytes = std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
        total_size_bytes += size_bytes;
        files.push(FileStat {
            name: p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            size_bytes,
        });
    }

    DirectoryStats {
        exists: true,
        file_count: found.len(),
        total_size_bytes,
        mkv_count,
        srt_count,
        files,
    }
}

#[tauri::command]
pub async fn get_directory_stats(
    dir_path: String,
    recursive: bool,
    mode: ConversionMode,
) -> Result<DirectoryStats, AppError> {
    tokio::task::spawn_blocking(move || {
        compute_directory_stats(Path::new(&dir_path), recursive, mode)
    })
    .await
    .map_err(|e| AppError::Process {
        message: format!("Task join error: {}", e),
    })
}

// =============================================================================
// SIDECAR VERSION
// =============================================================================

pub fn parse_sidecar_version(stdout: &[u8]) -> String {
    std::str::from_utf8(stdout)
        .unwrap_or("")
        .lines()
        .next()
        .unwrap_or("Unknown")
        .to_string()
}

#[tauri::command]
pub async fn get_sidecar_version<R: tauri::Runtime>(
    app: AppHandle<R>,
    binary_name: String,
) -> Result<String, AppError> {
    use tauri_plugin_shell::ShellExt;
    let sidecar = app
        .shell()
        .sidecar(&binary_name)
        .map_err(|e| AppError::Sidecar {
            binary: binary_name.clone(),
            message: format!("Sidecar not found: {}", e),
        })?;

    let output = sidecar
        .arg("-version")
        .output()
        .await
        .map_err(|e| AppError::Sidecar {
            binary: binary_name.clone(),
            message: e.to_string(),
        })?;

    Ok(parse_sidecar_version(&output.stdout))
}

// =============================================================================
// SESSION LOG COMMANDS
// =============================================================================

#[tauri::command]
pub fn initialize_session_log<R: tauri::Runtime>(app: AppHandle<R>) -> Result<(), AppError> {
    let log_dir = app.path().app_log_dir().map_err(|e| AppError::Process {
        message: format!("Failed to resolve log directory: {}", e),
    })?;

    if !log_dir.exists() {
        std::fs::create_dir_all(&log_dir).map_err(AppError::Io)?;
    }

    let log_file_path = log_dir.join("session.log");
    let file = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(&log_file_path)
        .map_err(AppError::Io)?;

    let state = app.state::<AppState>();
    let mut guard = state.log_writer.lock().map_err(|e| AppError::Process {
        message: e.to_string(),
    })?;
    *guard = Some(crate::models::SessionLog {
        writer: std::io::BufWriter::new(file),
        bytes_written: 0,
    });

    Ok(())
}

#[tauri::command]
pub async fn check_session_log<R: tauri::Runtime>(app: AppHandle<R>) -> Result<bool, AppError> {
    if let Ok(log_dir) = app.path().app_log_dir() {
        Ok(tokio::fs::try_exists(log_dir.join("session.log"))
            .await
            .unwrap_or(false))
    } else {
        Ok(false)
    }
}

#[tauri::command]
pub async fn read_session_log<R: tauri::Runtime>(app: AppHandle<R>) -> Result<String, AppError> {
    flush_log_writer(&app);
    let log_dir = app.path().app_log_dir().map_err(|e| AppError::Process {
        message: format!("Failed to resolve log directory: {}", e),
    })?;
    let log_path = log_dir.join("session.log");
    tokio::fs::read_to_string(&log_path)
        .await
        .map_err(AppError::Io)
}

#[tauri::command]
pub async fn save_log_file<R: tauri::Runtime>(
    app: AppHandle<R>,
    path: String,
) -> Result<(), AppError> {
    flush_log_writer(&app);

    let log_dir = app.path().app_log_dir().map_err(|e| AppError::Process {
        message: format!("Failed to resolve log directory: {}", e),
    })?;

    let mut final_content = String::new();

    // Read rotated logs in chronological order
    let rotations = ["session.2.log", "session.1.log", "session.log"];
    for rot in rotations {
        let rot_path = log_dir.join(rot);
        if let Ok(content) = std::fs::read_to_string(&rot_path) {
            final_content.push_str(&content);
            if !final_content.ends_with('\n') {
                final_content.push('\n');
            }
        }
    }

    tokio::fs::write(Path::new(&path), final_content)
        .await
        .map_err(AppError::Io)?;

    Ok(())
}

#[tauri::command]
pub fn log_message<R: tauri::Runtime>(app: AppHandle<R>, message: String) {
    append_log(&app, &message);
}

// =============================================================================
// PROCESSING HISTORY
// =============================================================================

#[tauri::command]
pub async fn get_history_count<R: tauri::Runtime>(app: AppHandle<R>) -> Result<usize, AppError> {
    tokio::task::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let db_mutex = state.db.blocking_lock();
        if let Some(db) = db_mutex.as_ref() {
            crate::history::get_history_count(db)
        } else {
            Ok(0)
        }
    })
    .await
    .map_err(|e| AppError::Process {
        message: format!("Task join error: {}", e),
    })?
}

#[tauri::command]
pub async fn clear_processing_history<R: tauri::Runtime>(
    app: AppHandle<R>,
) -> Result<(), AppError> {
    tokio::task::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let db_mutex = state.db.blocking_lock();
        if let Some(db) = db_mutex.as_ref() {
            crate::history::clear_history(db)
        } else {
            Ok(())
        }
    })
    .await
    .map_err(|e| AppError::Process {
        message: format!("Task join error: {}", e),
    })?
}

// =============================================================================
// OPEN FOLDER
// =============================================================================

#[tauri::command]
pub fn open_folder<R: tauri::Runtime>(app: AppHandle<R>, path: String) -> Result<(), AppError> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_path(&path, None::<&str>)
        .map_err(|e| AppError::Process {
            message: e.to_string(),
        })
}

#[derive(Debug, PartialEq, Eq)]
pub enum FileCategory {
    HistorySkipped,
    ExistingSkipped,
    NoTracks,
    Failed,
    Success,
    Ghost,
}

pub fn classify_result(
    convs: &[SubtitleMetadata],
    fails: &[crate::models::FailedFile],
    outcome: FileOutcome,
) -> FileCategory {
    match outcome {
        FileOutcome::HistorySkipped => FileCategory::HistorySkipped,
        FileOutcome::ExistingSkipped => FileCategory::ExistingSkipped,
        FileOutcome::NoTracks => FileCategory::NoTracks,
        FileOutcome::Processed => {
            if convs.is_empty() && !fails.is_empty() {
                FileCategory::Failed
            } else if !convs.is_empty() {
                FileCategory::Success
            } else {
                FileCategory::Ghost
            }
        }
    }
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Token<'a> {
    Str(&'a str),
    Num(u64),
}

fn tokenize(s: &str) -> Vec<Token<'_>> {
    let mut tokens = Vec::new();
    let mut start = 0;
    let mut is_digit = false;

    for (i, c) in s.char_indices() {
        let current_is_digit = c.is_ascii_digit();
        if i == 0 {
            is_digit = current_is_digit;
        } else if is_digit != current_is_digit {
            let slice = &s[start..i];
            if is_digit {
                tokens.push(Token::Num(slice.parse().unwrap_or(0)));
            } else {
                tokens.push(Token::Str(slice));
            }
            start = i;
            is_digit = current_is_digit;
        }
    }
    if start < s.len() {
        let slice = &s[start..];
        if is_digit {
            tokens.push(Token::Num(slice.parse().unwrap_or(0)));
        } else {
            tokens.push(Token::Str(slice));
        }
    }
    tokens
}

pub fn sort_natural(a: &SubtitleMetadata, b: &SubtitleMetadata) -> std::cmp::Ordering {
    tokenize(&a.file).cmp(&tokenize(&b.file))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::SourceKind;

    #[test]
    fn test_classify_result() {
        assert_eq!(
            classify_result(&[], &[], FileOutcome::HistorySkipped),
            FileCategory::HistorySkipped
        );
        assert_eq!(
            classify_result(&[], &[], FileOutcome::NoTracks),
            FileCategory::NoTracks
        );

        // Ghost file (processed, but 0 conversions and 0 failures)
        assert_eq!(
            classify_result(&[], &[], FileOutcome::Processed),
            FileCategory::Ghost
        );

        // Success
        let md = SubtitleMetadata {
            file: "test".into(),
            language: String::new(),
            track_name: String::new(),
            codec: String::new(),
            source_file: String::new(),
            source: SourceKind::Embedded,
        };
        assert_eq!(
            classify_result(std::slice::from_ref(&md), &[], FileOutcome::Processed),
            FileCategory::Success
        );

        // Success with some failures (still counts as file success in logic)
        assert_eq!(
            classify_result(
                &[md],
                &[crate::models::FailedFile {
                    path: "test".into(),
                    reason: "fail".into()
                }],
                FileOutcome::Processed
            ),
            FileCategory::Success
        );

        // Failed
        assert_eq!(
            classify_result(
                &[],
                &[crate::models::FailedFile {
                    path: "test".into(),
                    reason: "fail".into()
                }],
                FileOutcome::Processed
            ),
            FileCategory::Failed
        );
    }

    #[test]
    fn test_classify_existing_skipped() {
        assert_eq!(
            classify_result(&[], &[], FileOutcome::ExistingSkipped),
            FileCategory::ExistingSkipped
        );
    }

    #[test]
    fn test_sort_natural() {
        let mut items = [
            SubtitleMetadata {
                file: "Track 10".into(),
                language: String::new(),
                track_name: String::new(),
                codec: String::new(),
                source_file: String::new(),
                source: SourceKind::Embedded,
            },
            SubtitleMetadata {
                file: "Track 2".into(),
                language: String::new(),
                track_name: String::new(),
                codec: String::new(),
                source_file: String::new(),
                source: SourceKind::Embedded,
            },
            SubtitleMetadata {
                file: "Track 1".into(),
                language: String::new(),
                track_name: String::new(),
                codec: String::new(),
                source_file: String::new(),
                source: SourceKind::Embedded,
            },
        ];
        items.sort_by(sort_natural);
        assert_eq!(items[0].file, "Track 1");
        assert_eq!(items[1].file, "Track 2");
        assert_eq!(items[2].file, "Track 10");
    }

    #[tokio::test]
    async fn test_get_directory_stats_command() {
        use std::fs::File;

        let temp = tempfile::tempdir().unwrap();
        let mkv1 = temp.path().join("test1.mkv");
        let txt1 = temp.path().join("test1.txt");

        File::create(&mkv1).unwrap();
        File::create(&txt1).unwrap();

        let stats = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            get_directory_stats(
                temp.path().to_string_lossy().into_owned(),
                false,
                ConversionMode::Embedded,
            ),
        )
        .await
        .expect("test timed out")
        .unwrap();

        assert!(stats.exists);
        assert_eq!(stats.file_count, 1);
        assert_eq!(stats.mkv_count, 1);
        assert_eq!(stats.srt_count, 0);
        assert_eq!(stats.files.len(), 1);
        assert_eq!(stats.files[0].name, "test1.mkv");
    }

    #[tokio::test]
    async fn test_check_folder_reports_command() {
        let temp = tempfile::tempdir().unwrap();
        let path_str = temp.path().to_string_lossy().into_owned();

        // wrap the synchronous function in spawn_blocking
        let mut reports = tokio::task::spawn_blocking({
            let path_str = path_str.clone();
            move || check_folder_reports(vec![path_str]).unwrap()
        })
        .await
        .unwrap();
        let status = reports.remove(&path_str).unwrap();
        assert!(!status.has_success);
        assert!(!status.has_failure);

        std::fs::File::create(temp.path().join("converted_files.json")).unwrap();
        std::fs::File::create(temp.path().join("failed_files.json")).unwrap();

        let mut reports = tokio::task::spawn_blocking({
            let path_str = path_str.clone();
            move || check_folder_reports(vec![path_str]).unwrap()
        })
        .await
        .unwrap();
        let status = reports.remove(&path_str).unwrap();
        assert!(status.has_success);
        assert!(status.has_failure);
    }

    #[test]
    fn test_parse_sidecar_version() {
        assert_eq!(
            parse_sidecar_version(b"ffmpeg version 5.1.2\nbuilt with gcc\n"),
            "ffmpeg version 5.1.2"
        );
        assert_eq!(parse_sidecar_version(b""), "Unknown");
        assert_eq!(parse_sidecar_version(&[255, 255, 255]), "Unknown");
    }

    #[tokio::test]
    #[cfg(not(target_os = "windows"))] // Fix Windows headless WebView2 issues
    async fn test_abort_mkv_directory_processing() {
        let builder = tauri::test::mock_builder();
        let app = crate::app_builder(builder)
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();

        let state = app.state::<crate::models::AppState>();

        abort_mkv_directory_processing(state.clone()).await.unwrap();

        // Verify token is cancelled
        let session = state.process.lock().await;
        assert!(session.cancel.is_cancelled());
    }

    #[tokio::test]
    #[cfg(not(target_os = "windows"))]
    async fn test_history_commands() {
        let builder = tauri::test::mock_builder();
        let app = crate::app_builder(builder)
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();

        let handle = app.app_handle();
        let state = handle.state::<crate::models::AppState>();

        // Setup db
        let conn = crate::history::init_db(handle).unwrap();
        crate::history::mark_file_processed(&conn, "/dummy/path.mkv", 12345, 67890).unwrap();
        *state.db.lock().await = Some(conn);

        let count = get_history_count(handle.clone()).await.unwrap();
        assert_eq!(count, 1);

        clear_processing_history(handle.clone()).await.unwrap();
        let count_after = get_history_count(handle.clone()).await.unwrap();
        assert_eq!(count_after, 0);
    }

    #[tokio::test]
    #[cfg(not(target_os = "windows"))]
    async fn test_session_logs() {
        let builder = tauri::test::mock_builder();
        let app = crate::app_builder(builder)
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();

        let handle = app.app_handle();

        // initialize the log
        initialize_session_log(handle.clone()).unwrap();

        // log a message
        log_message(handle.clone(), "test log message".to_string());

        // check log exists
        let exists = check_session_log(handle.clone()).await.unwrap();
        assert!(exists);

        // read the log
        let content = read_session_log(handle.clone()).await.unwrap();
        assert!(content.contains("test log message"));

        // test save log file
        let temp_dir = tempfile::tempdir().unwrap();
        let save_path = temp_dir.path().join("saved.log");
        save_log_file(handle.clone(), save_path.to_string_lossy().into_owned())
            .await
            .unwrap();

        let saved_content = tokio::fs::read_to_string(&save_path).await.unwrap();
        assert!(saved_content.contains("test log message"));
    }
    #[tokio::test]
    #[cfg(not(target_os = "windows"))]
    async fn test_process_mkv_directory_empty() {
        let builder = tauri::test::mock_builder();
        let app = crate::app_builder(builder)
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();

        let handle = app.app_handle();
        let state = handle.state::<crate::models::AppState>();

        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let on_progress = tauri::ipc::Channel::new(move |payload| {
            let data = match &payload {
                tauri::ipc::InvokeResponseBody::Json(s) => {
                    serde_json::from_str::<crate::models::IpcPayloadData>(s).unwrap()
                }
                tauri::ipc::InvokeResponseBody::Raw(b) => {
                    serde_json::from_slice::<crate::models::IpcPayloadData>(b).unwrap()
                }
                _ => panic!("Unknown payload variant"),
            };
            let _ = tx.send(data);
            Ok(())
        });

        // Test with empty path
        let temp_dir = tempfile::tempdir().unwrap();
        let paths = vec![temp_dir.path().to_string_lossy().into_owned()];

        let result = process_mkv_directory(
            handle.clone(),
            state.clone(),
            paths,
            false,
            1,
            ConversionMode::Both,
            CollisionPolicy::Skip,
            false,
            on_progress,
        )
        .await
        .unwrap();

        // With 0 files, it returns an empty payload
        assert_eq!(result, RunSummary::default());

        // Verify the initial scan event was sent
        let msg = rx.recv().await.unwrap();
        match msg {
            crate::models::IpcPayloadData::StartedScanned { total_count, .. } => {
                assert_eq!(total_count, 0);
            }
            _ => panic!("Expected StartedScanned event"),
        }
    }

    #[test]
    fn test_directory_stats_counts_by_mode() {
        let temp = tempfile::tempdir().unwrap();
        let d = temp.path();
        std::fs::write(d.join("a.mkv"), b"12345").unwrap();
        std::fs::write(d.join("b.SRT"), b"123").unwrap();
        std::fs::write(d.join("c_track1_x_extracted.srt"), b"1").unwrap();
        std::fs::create_dir_all(d.join(".processing_tmp")).unwrap();
        std::fs::write(d.join(".processing_tmp").join("t.srt"), b"1").unwrap();
        std::fs::create_dir_all(d.join("sub")).unwrap();
        std::fs::write(d.join("sub").join("e.srt"), b"1").unwrap();

        let both = compute_directory_stats(d, false, ConversionMode::Both);
        assert_eq!((both.mkv_count, both.srt_count, both.file_count), (1, 1, 2));
        assert_eq!(both.total_size_bytes, 8);

        let loose = compute_directory_stats(d, true, ConversionMode::Loose);
        assert_eq!((loose.mkv_count, loose.srt_count), (0, 2));

        let embedded = compute_directory_stats(d, true, ConversionMode::Embedded);
        assert_eq!((embedded.mkv_count, embedded.srt_count), (1, 0));

        assert!(!compute_directory_stats(&d.join("missing"), false, ConversionMode::Both).exists);
    }

    #[test]
    fn test_tally_invariant_holds_for_every_source() {
        let mut t = RunTally::default();
        t.add_found(SourceKind::Embedded, 6);
        t.add_found(SourceKind::Loose, 7);
        for c in [
            FileCategory::Success,
            FileCategory::Failed,
            FileCategory::HistorySkipped,
            FileCategory::Ghost,
            FileCategory::NoTracks,
        ] {
            t.record(SourceKind::Embedded, &c);
        }
        for c in [
            FileCategory::Success,
            FileCategory::Success,
            FileCategory::ExistingSkipped,
            FileCategory::NoTracks,
        ] {
            t.record(SourceKind::Loose, &c);
        }
        t.record_error(SourceKind::Loose);

        let s = t.into_summary();
        for c in [&s.embedded, &s.loose] {
            assert_eq!(
                c.found,
                c.succeeded
                    + c.failed
                    + c.skipped
                    + c.skipped_existing
                    + c.no_tracks
                    + c.not_started
            );
        }
        // Cancelled files show up as not started.
        assert_eq!(s.embedded.not_started, 1);
        assert_eq!(s.loose.not_started, 2);
        assert_eq!(s.loose.failed, 1);
        assert_eq!(s.succeeded_files, 3);
        assert_eq!(s.skipped_files, 2);
        assert_eq!(s.skipped_existing, 1);
        assert_eq!(s.no_tracks_files, 2);
        assert_eq!(s.not_started_files, 3);
    }

    #[test]
    fn test_remove_empty_tmp_dirs_only_removes_empty_ones() {
        let temp = tempfile::tempdir().unwrap();
        let empty = temp.path().join("a").join(".processing_tmp");
        let busy = temp.path().join("b").join(".processing_tmp");
        std::fs::create_dir_all(&empty).unwrap();
        std::fs::create_dir_all(&busy).unwrap();
        std::fs::write(busy.join("keep.part"), b"x").unwrap();
        let missing = temp.path().join("c").join(".processing_tmp");

        let set: HashSet<PathBuf> = [empty.clone(), busy.clone(), missing].into_iter().collect();
        assert_eq!(remove_empty_tmp_dirs(&set), 1);
        assert!(!empty.exists());
        assert!(busy.join("keep.part").exists());
    }
}
