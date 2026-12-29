//! Temp-then-rename output handling.
//!
//! Every sidecar writes into a hidden `.processing_tmp` folder that sits beside `processed_files`
//! (same parent, therefore same volume). A finished file is verified and then moved over its final
//! name with `std::fs::rename`, so `processed_files` only ever holds complete files and an earlier
//! output is replaced in one step or not at all.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::Deserialize;
use tauri::AppHandle;
use tauri_plugin_shell::ShellExt;

use crate::constants::{
    BINARY_FFPROBE, DIR_PROCESSED_FILES, DIR_PROCESSING_TMP, RENAME_RETRY_ATTEMPTS,
    RENAME_RETRY_DELAY_MS, STALE_TMP_AGE_SECS, TMP_FILE_PREFIX, VERIFY_DURATION_TOLERANCE_RATIO,
    VERIFY_DURATION_TOLERANCE_SECS,
};
use crate::error::{AppError, OutputError, VerifyCheck};

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Returns `<parent>/.processing_tmp`.
pub fn tmp_dir_path(parent: &Path) -> PathBuf {
    parent.join(DIR_PROCESSING_TMP)
}

/// Creates the hidden temp folder if needed and returns its path.
pub fn ensure_tmp_dir(parent: &Path) -> Result<PathBuf, OutputError> {
    let dir = tmp_dir_path(parent);
    if !dir.is_dir() {
        std::fs::create_dir_all(&dir).map_err(|source| OutputError::TempDirCreate {
            path: dir.to_string_lossy().into_owned(),
            source,
        })?;
        hide_directory(&dir);
    }
    Ok(dir)
}

/// A leading dot hides the folder on Linux and macOS; Windows needs the hidden attribute.
#[cfg(windows)]
fn hide_directory(dir: &Path) {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_HIDDEN, FILE_FLAGS_AND_ATTRIBUTES, GetFileAttributesW,
        INVALID_FILE_ATTRIBUTES, SetFileAttributesW,
    };
    use windows::core::PCWSTR;

    let wide: Vec<u16> = dir
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let name = PCWSTR(wide.as_ptr());
    // SAFETY: `wide` is a NUL-terminated UTF-16 string that outlives both calls.
    let result = unsafe {
        let current = GetFileAttributesW(name);
        let base = if current == INVALID_FILE_ATTRIBUTES {
            0
        } else {
            current
        };
        SetFileAttributesW(
            name,
            FILE_FLAGS_AND_ATTRIBUTES(base | FILE_ATTRIBUTE_HIDDEN.0),
        )
    };
    if result.is_err() {
        tracing::warn!("Could not mark {} as hidden", dir.display());
    }
}

#[cfg(not(windows))]
fn hide_directory(_dir: &Path) {}

/// Builds a temp file name that cannot collide with another job or another app instance.
/// The real output extension is kept because FFmpeg picks the muxer from it.
pub fn unique_tmp_name(ext_with_dot: &str) -> String {
    let counter = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::SystemTime::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    format!(
        "{}{}_{}_{}{}",
        TMP_FILE_PREFIX,
        std::process::id(),
        counter,
        nanos,
        ext_with_dot
    )
}

/// Owns one in-progress output file. Removing it on drop covers early returns and panics;
/// `discard` is the awaited version that retries, for Windows locks held by a just-killed child.
pub struct TempOutput {
    path: PathBuf,
    armed: bool,
}

impl TempOutput {
    /// Reserves a unique temp path inside `<parent>/.processing_tmp`. The file itself is created
    /// by the sidecar.
    pub fn create(parent: &Path, ext_with_dot: &str) -> Result<Self, OutputError> {
        let dir = ensure_tmp_dir(parent)?;
        Ok(Self {
            path: dir.join(unique_tmp_name(ext_with_dot)),
            armed: true,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Moves the temp file over `dest`, replacing any earlier output in one rename.
    /// On error the temp file is still owned by the guard, so the caller can `discard` it.
    /// Returns whether an earlier file was replaced.
    pub async fn finalize(&mut self, dest: &Path) -> Result<bool, OutputError> {
        let replaced = dest.exists();
        let mut last_err: Option<std::io::Error> = None;
        for attempt in 0..RENAME_RETRY_ATTEMPTS {
            match std::fs::rename(&self.path, dest) {
                Ok(()) => {
                    self.armed = false;
                    return Ok(replaced);
                }
                Err(e) if e.kind() == std::io::ErrorKind::CrossesDevices => {
                    return Err(OutputError::CrossVolume {
                        path: dest.to_string_lossy().into_owned(),
                    });
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    return Err(OutputError::Io {
                        path: self.path.to_string_lossy().into_owned(),
                        source: e,
                    });
                }
                Err(e) => {
                    last_err = Some(e);
                    if attempt + 1 < RENAME_RETRY_ATTEMPTS {
                        tokio::time::sleep(std::time::Duration::from_millis(RENAME_RETRY_DELAY_MS))
                            .await;
                    }
                }
            }
        }
        Err(OutputError::DestinationLocked {
            path: dest.to_string_lossy().into_owned(),
            source: last_err.unwrap_or_else(|| std::io::Error::other("rename failed")),
        })
    }

    /// Deletes the temp file, retrying so a just-killed child has time to release its lock.
    pub async fn discard(&mut self) {
        if !self.armed {
            return;
        }
        for attempt in 0..RENAME_RETRY_ATTEMPTS {
            match std::fs::remove_file(&self.path) {
                Ok(()) => break,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => break,
                Err(_) if attempt + 1 < RENAME_RETRY_ATTEMPTS => {
                    tokio::time::sleep(std::time::Duration::from_millis(RENAME_RETRY_DELAY_MS))
                        .await;
                }
                Err(_) => {}
            }
        }
        self.armed = false;
    }
}

impl Drop for TempOutput {
    fn drop(&mut self) {
        if self.armed {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

/// Picks the final output name inside `dest_dir`.
///
/// A source may only replace its own earlier output. A name is usable when no other source of this
/// run claimed it and the file either does not exist, has no history record, or is recorded as
/// this source's output. Otherwise the next `_1`, `_2`, ... name is tried.
pub fn choose_output_name(
    dest_dir: &Path,
    stem: &str,
    ext_with_dot: &str,
    claimed: &HashSet<Arc<PathBuf>>,
    source: &str,
    owner_of: impl Fn(&Path) -> Option<String>,
) -> PathBuf {
    let mut counter = 0u32;
    loop {
        let name = if counter == 0 {
            format!("{stem}{ext_with_dot}")
        } else {
            format!("{stem}_{counter}{ext_with_dot}")
        };
        let candidate = dest_dir.join(name);
        counter += 1;
        if claimed.contains(&candidate) {
            continue;
        }
        if !candidate.exists() {
            return candidate;
        }
        match owner_of(&candidate) {
            Some(owner) if owner != source => continue,
            _ => return candidate,
        }
    }
}

/// What verification needs to know about a media file.
#[derive(Debug, Clone, PartialEq)]
pub struct ProbeSummary {
    pub video_streams: usize,
    pub duration_secs: Option<f64>,
}

#[derive(Deserialize)]
struct ProbeJson {
    #[serde(default)]
    streams: Vec<ProbeStream>,
    format: Option<ProbeFormat>,
}

#[derive(Deserialize)]
struct ProbeStream {
    codec_type: Option<String>,
}

#[derive(Deserialize)]
struct ProbeFormat {
    duration: Option<String>,
}

const CODEC_TYPE_VIDEO: &str = "video";

/// Parses `ffprobe -of json -show_entries format=duration:stream=codec_type` output.
pub fn parse_probe_json(raw: &str) -> Option<ProbeSummary> {
    let parsed: ProbeJson = serde_json::from_str(raw).ok()?;
    let video_streams = parsed
        .streams
        .iter()
        .filter(|s| s.codec_type.as_deref() == Some(CODEC_TYPE_VIDEO))
        .count();
    let duration_secs = parsed
        .format
        .and_then(|f| f.duration)
        .and_then(|d| d.trim().parse::<f64>().ok())
        .filter(|d| d.is_finite() && *d >= 0.0);
    Some(ProbeSummary {
        video_streams,
        duration_secs,
    })
}

/// What a finished ffprobe run left behind.
pub struct FfprobeRun {
    pub success: bool,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

/// Runs ffprobe with `args` and collects its output. When `cancel` fires first, the child is
/// killed and `AppError::Aborted` is returned, so Stop never waits on a stalled probe.
pub async fn run_ffprobe<R: tauri::Runtime>(
    app: &AppHandle<R>,
    args: Vec<String>,
    cancel: &tokio_util::sync::CancellationToken,
) -> Result<FfprobeRun, AppError> {
    use tauri_plugin_shell::process::CommandEvent;

    let (mut rx, child) = app
        .shell()
        .sidecar(BINARY_FFPROBE)
        .map_err(|e| AppError::Sidecar(format!("Failed to initialize ffprobe: {e}")))?
        .args(args)
        .spawn()
        .map_err(|e| AppError::Sidecar(format!("ffprobe execution error: {e}")))?;

    let mut run = FfprobeRun {
        success: false,
        stdout: Vec::new(),
        stderr: Vec::new(),
    };
    loop {
        tokio::select! {
            _ = cancel.cancelled() => {
                let _ = child.kill();
                return Err(AppError::Aborted);
            }
            event = rx.recv() => match event {
                Some(CommandEvent::Stdout(bytes)) => {
                    run.stdout.extend_from_slice(&bytes);
                    run.stdout.push(b'\n');
                }
                Some(CommandEvent::Stderr(bytes)) => {
                    run.stderr.extend_from_slice(&bytes);
                    run.stderr.push(b'\n');
                }
                Some(CommandEvent::Terminated(payload)) => {
                    run.success = payload.code == Some(0);
                    return Ok(run);
                }
                Some(CommandEvent::Error(e)) => {
                    return Err(AppError::Sidecar(format!("ffprobe execution error: {e}")));
                }
                Some(_) => {}
                None => return Ok(run),
            }
        }
    }
}

/// Runs ffprobe on `path` and summarizes video streams and duration.
pub async fn probe_file<R: tauri::Runtime>(
    app: &AppHandle<R>,
    path: &Path,
    cancel: &tokio_util::sync::CancellationToken,
) -> Result<ProbeSummary, AppError> {
    let output = run_ffprobe(
        app,
        vec![
            "-v".into(),
            "error".into(),
            "-show_entries".into(),
            "format=duration:stream=codec_type".into(),
            "-of".into(),
            "json".into(),
            path.to_string_lossy().into_owned(),
        ],
        cancel,
    )
    .await?;
    if !output.success {
        return Err(AppError::FfprobeFailed(
            "ffprobe could not read the file".to_string(),
        ));
    }
    parse_probe_json(&String::from_utf8_lossy(&output.stdout))
        .ok_or_else(|| AppError::FfprobeFailed("ffprobe returned unreadable output".to_string()))
}

/// Decides whether a probed output is acceptable. `source` is `None` when the source could not
/// be probed; then a video stream is required and the duration check is skipped.
pub fn evaluate_probe(
    source: Option<&ProbeSummary>,
    output: &ProbeSummary,
) -> Result<(), VerifyCheck> {
    let needs_video = source.is_none_or(|s| s.video_streams > 0);
    if needs_video && output.video_streams == 0 {
        return Err(VerifyCheck::VideoStream);
    }
    if let Some(source_secs) = source.and_then(|s| s.duration_secs) {
        let tolerance =
            VERIFY_DURATION_TOLERANCE_SECS.max(source_secs * VERIFY_DURATION_TOLERANCE_RATIO);
        match output.duration_secs {
            Some(out_secs) if (out_secs - source_secs).abs() <= tolerance => {}
            _ => return Err(VerifyCheck::Duration),
        }
    }
    Ok(())
}

/// Checks that the finished temp file exists, is not empty and passes the probe checks.
pub async fn verify_output<R: tauri::Runtime>(
    app: &AppHandle<R>,
    temp_path: &Path,
    source: Option<&ProbeSummary>,
    cancel: &tokio_util::sync::CancellationToken,
) -> Result<(), OutputError> {
    match std::fs::metadata(temp_path) {
        Ok(m) if m.len() > 0 => {}
        _ => {
            return Err(OutputError::EmptyOutput {
                path: temp_path.to_string_lossy().into_owned(),
            });
        }
    }
    let probed =
        probe_file(app, temp_path, cancel)
            .await
            .map_err(|_| OutputError::VerificationFailed {
                check: VerifyCheck::Probe,
            })?;
    evaluate_probe(source, &probed).map_err(|check| OutputError::VerificationFailed { check })
}

/// True for the two app-owned folders that folder scans must never enter below the chosen root.
pub fn is_internal_dir(entry: &walkdir::DirEntry) -> bool {
    entry.depth() > 0
        && entry.file_type().is_dir()
        && entry
            .file_name()
            .to_str()
            .is_some_and(|n| n == DIR_PROCESSED_FILES || n == DIR_PROCESSING_TMP)
}

/// Finds every `.processing_tmp` folder under `root` (only `root` itself when not recursive).
pub fn find_tmp_dirs(root: &Path, recursive: bool) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let direct = tmp_dir_path(root);
    if direct.is_dir() {
        found.push(direct);
    }
    if recursive {
        let walker = walkdir::WalkDir::new(root)
            .min_depth(1)
            .into_iter()
            .filter_entry(|e| {
                !(e.file_type().is_dir()
                    && e.file_name()
                        .to_str()
                        .is_some_and(|n| n == DIR_PROCESSED_FILES || n == DIR_PROCESSING_TMP))
            });
        for entry in walker.flatten() {
            if entry.file_type().is_dir() {
                let tmp = tmp_dir_path(entry.path());
                if tmp.is_dir() {
                    found.push(tmp);
                }
            }
        }
    }
    found
}

/// Removes crash leftovers from one temp folder: files with our prefix that nothing has written
/// to for `STALE_TMP_AGE_SECS`. Other files are never touched. The folder is removed if it ends
/// up empty. Returns the removed file names.
pub fn sweep_stale(tmp_dir: &Path) -> Vec<String> {
    sweep_stale_older_than(tmp_dir, std::time::Duration::from_secs(STALE_TMP_AGE_SECS))
}

pub fn sweep_stale_older_than(tmp_dir: &Path, max_age: std::time::Duration) -> Vec<String> {
    let mut removed = Vec::new();
    let Ok(entries) = std::fs::read_dir(tmp_dir) else {
        return removed;
    };
    let now = std::time::SystemTime::now();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with(TMP_FILE_PREFIX) {
            continue;
        }
        let Ok(meta) = entry.metadata() else { continue };
        if !meta.is_file() {
            continue;
        }
        let age = meta
            .modified()
            .ok()
            .and_then(|m| now.duration_since(m).ok())
            .unwrap_or_default();
        if age >= max_age && std::fs::remove_file(entry.path()).is_ok() {
            removed.push(name);
        }
    }
    remove_dir_if_empty(tmp_dir);
    removed
}

/// Removes `dir` only when it has no entries.
pub fn remove_dir_if_empty(dir: &Path) -> bool {
    let is_empty = std::fs::read_dir(dir).is_ok_and(|mut it| it.next().is_none());
    is_empty && std::fs::remove_dir(dir).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    fn summary(video: usize, secs: Option<f64>) -> ProbeSummary {
        ProbeSummary {
            video_streams: video,
            duration_secs: secs,
        }
    }

    #[tokio::test]
    async fn success_publishes_only_on_finalize_and_leaves_no_temp() {
        let root = scratch();
        let dest_dir = root.path().join(DIR_PROCESSED_FILES);
        std::fs::create_dir_all(&dest_dir).unwrap();
        let dest = dest_dir.join("a.mkv");

        let mut tmp = TempOutput::create(root.path(), ".mkv").unwrap();
        std::fs::write(tmp.path(), b"new").unwrap();
        assert!(!dest.exists(), "output must not be visible before finalize");
        assert_eq!(tmp.path().extension().unwrap(), "mkv");

        let replaced = tmp.finalize(&dest).await.unwrap();
        assert!(!replaced);
        assert_eq!(std::fs::read(&dest).unwrap(), b"new");
        let tmp_dir = tmp_dir_path(root.path());
        assert_eq!(std::fs::read_dir(&tmp_dir).unwrap().count(), 0);
        drop(tmp);
        assert!(dest.exists(), "dropping a finalized guard keeps the output");
    }

    #[tokio::test]
    async fn finalize_replaces_existing_output_with_a_single_file() {
        let root = scratch();
        let dest = root.path().join("a.mkv");
        std::fs::write(&dest, b"old").unwrap();
        let mut tmp = TempOutput::create(root.path(), ".mkv").unwrap();
        std::fs::write(tmp.path(), b"new").unwrap();
        assert!(tmp.finalize(&dest).await.unwrap());
        assert_eq!(std::fs::read(&dest).unwrap(), b"new");
        assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 2); // a.mkv + .processing_tmp
    }

    #[tokio::test]
    async fn failure_discards_temp_and_keeps_old_output() {
        let root = scratch();
        let dest = root.path().join("a.mkv");
        std::fs::write(&dest, b"old").unwrap();
        let mut tmp = TempOutput::create(root.path(), ".mkv").unwrap();
        std::fs::write(tmp.path(), b"partial").unwrap();
        let path = tmp.path().to_path_buf();
        tmp.discard().await;
        assert!(!path.exists());
        assert_eq!(std::fs::read(&dest).unwrap(), b"old");
    }

    #[test]
    fn cancel_drop_removes_partial_file_and_keeps_old_output() {
        let root = scratch();
        let dest = root.path().join("a.mkv");
        std::fs::write(&dest, b"old").unwrap();
        let path;
        {
            let tmp = TempOutput::create(root.path(), ".mkv").unwrap();
            std::fs::write(tmp.path(), b"half written").unwrap();
            path = tmp.path().to_path_buf();
        }
        assert!(!path.exists());
        assert_eq!(std::fs::read(&dest).unwrap(), b"old");
    }

    #[tokio::test]
    async fn failed_rename_keeps_old_output_and_temp_for_discard() {
        let root = scratch();
        // Destination is a non-empty directory, so the rename cannot succeed on any platform.
        let dest = root.path().join("a.mkv");
        std::fs::create_dir_all(dest.join("inner")).unwrap();
        let mut tmp = TempOutput::create(root.path(), ".mkv").unwrap();
        std::fs::write(tmp.path(), b"new").unwrap();
        let err = tmp.finalize(&dest).await.unwrap_err();
        assert!(matches!(
            err,
            OutputError::DestinationLocked { .. } | OutputError::Io { .. }
        ));
        assert!(dest.join("inner").exists());
        let path = tmp.path().to_path_buf();
        tmp.discard().await;
        assert!(!path.exists());
    }

    #[test]
    fn temp_names_are_unique_and_keep_extension() {
        let names: HashSet<String> = (0..1000).map(|_| unique_tmp_name(".mkv")).collect();
        assert_eq!(names.len(), 1000);
        assert!(
            names
                .iter()
                .all(|n| n.starts_with(TMP_FILE_PREFIX) && n.ends_with(".mkv"))
        );
    }

    #[test]
    fn two_sources_with_one_name_get_distinct_names() {
        let dir = scratch();
        let mut claimed: HashSet<Arc<PathBuf>> = HashSet::new();
        let none = |_: &Path| None;
        let first = choose_output_name(dir.path(), "a", ".mkv", &claimed, "/in/a.mkv", none);
        claimed.insert(Arc::new(first.clone()));
        let second = choose_output_name(dir.path(), "a", ".mkv", &claimed, "/in/a.mp4", none);
        claimed.insert(Arc::new(second.clone()));
        let third = choose_output_name(dir.path(), "a", ".mkv", &claimed, "/in/a.avi", none);
        assert_eq!(first.file_name().unwrap(), "a.mkv");
        assert_eq!(second.file_name().unwrap(), "a_1.mkv");
        assert_eq!(third.file_name().unwrap(), "a_2.mkv");
    }

    #[test]
    fn existing_output_of_another_source_is_never_replaced() {
        let dir = scratch();
        std::fs::write(dir.path().join("a.mkv"), b"x").unwrap();
        let claimed = HashSet::new();
        let owner = |p: &Path| (p.file_name().unwrap() == "a.mkv").then(|| "/in/a.mkv".to_string());
        let mine = choose_output_name(dir.path(), "a", ".mkv", &claimed, "/in/a.mkv", owner);
        let other = choose_output_name(dir.path(), "a", ".mkv", &claimed, "/in/a.mp4", owner);
        assert_eq!(mine.file_name().unwrap(), "a.mkv");
        assert_eq!(other.file_name().unwrap(), "a_1.mkv");
    }

    #[test]
    fn existing_output_without_history_record_is_replaced() {
        let dir = scratch();
        std::fs::write(dir.path().join("a.mkv"), b"x").unwrap();
        let name = choose_output_name(
            dir.path(),
            "a",
            ".mkv",
            &HashSet::new(),
            "/in/a.mkv",
            |_| None,
        );
        assert_eq!(name.file_name().unwrap(), "a.mkv");
    }

    #[test]
    fn stale_sweep_removes_only_old_prefixed_files() {
        let root = scratch();
        let tmp_dir = ensure_tmp_dir(root.path()).unwrap();
        let stale = tmp_dir.join(unique_tmp_name(".mkv"));
        let unrelated = tmp_dir.join("notes.txt");
        std::fs::write(&stale, b"x").unwrap();
        std::fs::write(&unrelated, b"x").unwrap();

        // A fresh file is kept by the real threshold.
        assert!(sweep_stale(&tmp_dir).is_empty());
        assert!(stale.exists());

        // Zero age makes it stale; the unrelated file and the folder stay.
        let removed = sweep_stale_older_than(&tmp_dir, std::time::Duration::ZERO);
        assert_eq!(removed.len(), 1);
        assert!(!stale.exists());
        assert!(unrelated.exists());
        assert!(tmp_dir.exists());
    }

    #[test]
    fn stale_sweep_removes_empty_folder() {
        let root = scratch();
        let tmp_dir = ensure_tmp_dir(root.path()).unwrap();
        std::fs::write(tmp_dir.join(unique_tmp_name(".mp4")), b"x").unwrap();
        sweep_stale_older_than(&tmp_dir, std::time::Duration::ZERO);
        assert!(!tmp_dir.exists());
    }

    #[test]
    fn find_tmp_dirs_covers_nested_folders_only_when_recursive() {
        let root = scratch();
        let nested = root.path().join("season1");
        std::fs::create_dir_all(&nested).unwrap();
        ensure_tmp_dir(root.path()).unwrap();
        ensure_tmp_dir(&nested).unwrap();
        assert_eq!(find_tmp_dirs(root.path(), false).len(), 1);
        assert_eq!(find_tmp_dirs(root.path(), true).len(), 2);
    }

    #[test]
    fn scans_skip_internal_folders_but_not_a_root_with_that_name() {
        let root = scratch();
        let processed = root.path().join(DIR_PROCESSED_FILES);
        let tmp = root.path().join(DIR_PROCESSING_TMP);
        std::fs::create_dir_all(&processed).unwrap();
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::write(root.path().join("in.mkv"), b"x").unwrap();
        std::fs::write(processed.join("out.mkv"), b"x").unwrap();
        std::fs::write(tmp.join("part.mkv"), b"x").unwrap();

        let from_root: Vec<_> = walkdir::WalkDir::new(root.path())
            .into_iter()
            .filter_entry(|e| !is_internal_dir(e))
            .flatten()
            .filter(|e| e.file_type().is_file())
            .collect();
        assert_eq!(from_root.len(), 1);

        let from_processed: Vec<_> = walkdir::WalkDir::new(&processed)
            .into_iter()
            .filter_entry(|e| !is_internal_dir(e))
            .flatten()
            .filter(|e| e.file_type().is_file())
            .collect();
        assert_eq!(from_processed.len(), 1, "a chosen root is never skipped");
    }

    #[test]
    fn probe_json_is_parsed() {
        let raw = r#"{"streams":[{"codec_type":"video"},{"codec_type":"audio"}],"format":{"duration":"120.5"}}"#;
        assert_eq!(parse_probe_json(raw), Some(summary(1, Some(120.5))));
        assert_eq!(parse_probe_json("not json"), None);
        assert_eq!(parse_probe_json("{}"), Some(summary(0, None)));
    }

    #[test]
    fn verification_rules() {
        let src = summary(1, Some(1000.0));
        assert_eq!(
            evaluate_probe(Some(&src), &summary(1, Some(1000.0))),
            Ok(())
        );
        // 1 percent of 1000 s is 10 s
        assert_eq!(evaluate_probe(Some(&src), &summary(1, Some(995.0))), Ok(()));
        assert_eq!(
            evaluate_probe(Some(&src), &summary(1, Some(980.0))),
            Err(VerifyCheck::Duration)
        );
        assert_eq!(
            evaluate_probe(Some(&src), &summary(1, None)),
            Err(VerifyCheck::Duration)
        );
        assert_eq!(
            evaluate_probe(Some(&src), &summary(0, Some(1000.0))),
            Err(VerifyCheck::VideoStream)
        );
        // short clip: the 2 second floor applies
        let short = summary(1, Some(10.0));
        assert_eq!(
            evaluate_probe(Some(&short), &summary(1, Some(11.5))),
            Ok(())
        );
        // audio-only source needs no video; unknown source still needs video
        let audio = summary(0, Some(60.0));
        assert_eq!(
            evaluate_probe(Some(&audio), &summary(0, Some(60.0))),
            Ok(())
        );
        assert_eq!(
            evaluate_probe(None, &summary(0, Some(60.0))),
            Err(VerifyCheck::VideoStream)
        );
        assert_eq!(evaluate_probe(None, &summary(1, None)), Ok(()));
    }

    #[test]
    fn remove_dir_if_empty_keeps_non_empty_folders() {
        let root = scratch();
        let dir = root.path().join("d");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("f"), b"x").unwrap();
        assert!(!remove_dir_if_empty(&dir));
        std::fs::remove_file(dir.join("f")).unwrap();
        assert!(remove_dir_if_empty(&dir));
    }
}
