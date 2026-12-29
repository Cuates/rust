use serde::{Deserialize, Serialize};
use std::path::PathBuf;

// -----------------------------------------------------------------------------
// Conversion Options
// -----------------------------------------------------------------------------

/// Which subtitle sources a run converts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum ConversionMode {
    /// Subtitle tracks embedded in `.mkv` files.
    #[default]
    Embedded,
    /// Loose `.srt` files next to the videos.
    Loose,
    /// Both of the above.
    Both,
}

impl ConversionMode {
    pub fn includes_embedded(self) -> bool {
        matches!(self, Self::Embedded | Self::Both)
    }

    pub fn includes_loose(self) -> bool {
        matches!(self, Self::Loose | Self::Both)
    }
}

/// What to do when the output `.ass` file already exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum CollisionPolicy {
    /// Leave the existing file alone and skip the conversion.
    #[default]
    Skip,
    /// Replace the existing file (and ignore the MKV processing history).
    Overwrite,
    /// Write a new file next to the existing one, with a numeric suffix.
    KeepBoth,
}

/// Where a converted subtitle came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum SourceKind {
    Embedded,
    Loose,
}

// -----------------------------------------------------------------------------
// IPC Payload Types
// -----------------------------------------------------------------------------

#[derive(Clone, Serialize, serde::Deserialize, specta::Type)]
#[serde(tag = "type", content = "payload", rename_all = "camelCase")]
pub enum IpcPayloadData {
    StartedScanned {
        #[serde(rename = "totalCount")]
        #[specta(type = f64)]
        total_count: usize,
        #[serde(rename = "folderCounts")]
        #[specta(type = std::collections::HashMap<String, f64>)]
        folder_counts: std::collections::HashMap<String, usize>,
        #[serde(rename = "mkvCount")]
        #[specta(type = f64)]
        mkv_count: usize,
        #[serde(rename = "srtCount")]
        #[specta(type = f64)]
        srt_count: usize,
    },
    FolderStatusUpdate {
        folder: String,
        status: String,
    },
    FileProcessed {
        #[specta(type = f64)]
        processed: usize,
        #[specta(type = f64)]
        converted: usize,
        #[serde(rename = "fileCompleted")]
        file_completed: Option<String>,
        #[serde(rename = "rootDirectory")]
        root_directory: Option<String>,
    },
    Cancelled(String),
}

// -----------------------------------------------------------------------------
// Report Types
// -----------------------------------------------------------------------------

/// Per-folder report status returned by `check_folder_reports`.
#[derive(Serialize, specta::Type)]
pub struct FolderReportStatus {
    #[serde(rename = "hasSuccess")]
    pub has_success: bool,
    #[serde(rename = "hasFailure")]
    pub has_failure: bool,
}

/// A structured failure entry for a file.
#[derive(Serialize, Debug, Clone, specta::Type)]
pub struct FailedFile {
    pub path: String,
    pub reason: String,
}

/// Metadata about a single successfully converted subtitle track.
#[derive(Serialize, Debug, Clone, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SubtitleMetadata {
    pub file: String,
    pub language: String,
    pub track_name: String,
    pub codec: String,
    pub source_file: String,
    pub source: SourceKind,
}

/// Summary returned by `get_directory_stats`.
#[derive(Serialize, Debug, Clone, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct DirectoryStats {
    pub exists: bool,
    #[specta(type = f64)]
    pub file_count: usize,
    #[specta(type = f64)]
    pub total_size_bytes: u64,
    /// Number of `.mkv` files found (only counted when the mode includes embedded).
    #[specta(type = f64)]
    pub mkv_count: usize,
    /// Number of loose `.srt` files found (only counted when the mode includes loose).
    #[specta(type = f64)]
    pub srt_count: usize,
    pub files: Vec<FileStat>,
}

/// A single file entry inside `DirectoryStats`.
#[derive(Serialize, Debug, Clone, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct FileStat {
    pub name: String,
    #[specta(type = f64)]
    pub size_bytes: u64,
}

/// Per-source tally of the files in a run. For each source,
/// `found = succeeded + failed + skipped + skipped_existing + no_tracks + not_started`.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SourceCounts {
    #[specta(type = f64)]
    pub found: usize,
    #[specta(type = f64)]
    pub succeeded: usize,
    #[specta(type = f64)]
    pub failed: usize,
    /// Skipped because the MKV was already converted in an earlier run.
    #[specta(type = f64)]
    pub skipped: usize,
    /// Skipped because the output file already exists (Skip policy).
    #[specta(type = f64)]
    pub skipped_existing: usize,
    /// No convertible tracks or cues.
    #[specta(type = f64)]
    pub no_tracks: usize,
    /// Never started because the run was cancelled.
    #[specta(type = f64)]
    pub not_started: usize,
}

/// Typed summary returned by `process_mkv_directory`.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RunSummary {
    pub success_file: String,
    pub failure_file: String,
    #[specta(type = f64)]
    pub seconds: u64,
    #[specta(type = f64)]
    pub milliseconds: u32,
    pub folder_statuses: std::collections::HashMap<String, String>,
    /// Files with at least one converted subtitle.
    #[specta(type = f64)]
    pub succeeded_files: usize,
    #[specta(type = f64)]
    pub failed_files: usize,
    #[specta(type = f64)]
    pub skipped_files: usize,
    #[specta(type = f64)]
    pub skipped_existing: usize,
    #[specta(type = f64)]
    pub no_tracks_files: usize,
    #[specta(type = f64)]
    pub not_started_files: usize,
    /// Source `.srt` files permanently deleted after a verified conversion.
    #[specta(type = f64)]
    pub source_deleted: usize,
    pub cancelled: bool,
    pub embedded: SourceCounts,
    pub loose: SourceCounts,
}

// -----------------------------------------------------------------------------
// Session Logging
// -----------------------------------------------------------------------------

/// A buffered file writer for the session log with rotation tracking.
pub struct SessionLog {
    pub writer: std::io::BufWriter<std::fs::File>,
    pub bytes_written: usize,
}

// -----------------------------------------------------------------------------
// Process Session (tracks in-flight work for cancellation and cleanup)
// -----------------------------------------------------------------------------

pub struct ProcessSession {
    /// `CancellationToken` — set on every new run, cancelled on abort.
    pub cancel: tokio_util::sync::CancellationToken,
    /// Running sidecar child processes keyed by their output file path.
    pub children: std::collections::HashMap<PathBuf, tauri_plugin_shell::process::CommandChild>,
    /// The input folder paths for the current run (used for cleanup on abort).
    pub active_paths: Vec<String>,
    /// Temporary files of the current session (deleted on abort; never a wildcard sweep). Finished subtitles are not listed.
    pub session_output_files: Vec<PathBuf>,
    /// `.processing_tmp` directories used during the current run (removed at the end only if empty).
    pub tmp_dirs: std::collections::HashSet<PathBuf>,
}

// -----------------------------------------------------------------------------
// Application State (managed by Tauri)
// -----------------------------------------------------------------------------

pub struct AppState {
    pub process: tokio::sync::Mutex<ProcessSession>,
    pub log_writer: std::sync::Mutex<Option<SessionLog>>,
    pub db: tokio::sync::Mutex<Option<rusqlite::Connection>>,
    /// A message about the history database for the user (it was reset, or it is unavailable).
    pub db_notice: std::sync::Mutex<Option<String>>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            process: tokio::sync::Mutex::new(ProcessSession {
                cancel: tokio_util::sync::CancellationToken::new(),
                children: std::collections::HashMap::new(),
                active_paths: Vec::new(),
                session_output_files: Vec::new(),
                tmp_dirs: std::collections::HashSet::new(),
            }),
            log_writer: std::sync::Mutex::new(None),
            db: tokio::sync::Mutex::new(None),
            db_notice: std::sync::Mutex::new(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ipc_payload_data_serialization() {
        // Test StartedScanned
        let mut folder_counts = std::collections::HashMap::new();
        folder_counts.insert("folder1".to_string(), 10);

        let payload = IpcPayloadData::StartedScanned {
            total_count: 10,
            folder_counts,
            mkv_count: 7,
            srt_count: 3,
        };
        let json = serde_json::to_string(&payload).unwrap();
        // Check structural matching to TypeScript
        // Expected: {"type":"startedScanned","payload":{"totalCount":10,"folderCounts":{"folder1":10},"mkvCount":7,"srtCount":3}}
        assert!(json.contains(r#""type":"startedScanned""#));
        assert!(json.contains(
            r#""payload":{"totalCount":10,"folderCounts":{"folder1":10},"mkvCount":7,"srtCount":3}"#
        ));

        // Test FolderStatusUpdate
        let payload = IpcPayloadData::FolderStatusUpdate {
            folder: "f1".to_string(),
            status: "processing".to_string(),
        };
        let json = serde_json::to_string(&payload).unwrap();
        assert!(json.contains(r#""type":"folderStatusUpdate""#));
        assert!(json.contains(r#""payload":{"folder":"f1","status":"processing"}"#));

        // Test FileProcessed
        let payload = IpcPayloadData::FileProcessed {
            processed: 1,
            converted: 1,
            file_completed: Some("file.mkv".to_string()),
            root_directory: Some("root".to_string()),
        };
        let json = serde_json::to_string(&payload).unwrap();
        assert!(json.contains(r#""type":"fileProcessed""#));
        assert!(json.contains(r#""payload":{"processed":1,"converted":1,"fileCompleted":"file.mkv","rootDirectory":"root"}"#));

        // Test Cancelled
        let payload = IpcPayloadData::Cancelled("aborted".to_string());
        let json = serde_json::to_string(&payload).unwrap();
        assert!(json.contains(r#""type":"cancelled""#));
        assert!(json.contains(r#""payload":"aborted""#));
    }

    #[test]
    fn test_options_serialize_as_camel_case() {
        assert_eq!(
            serde_json::to_string(&ConversionMode::Both).unwrap(),
            "\"both\""
        );
        assert_eq!(
            serde_json::from_str::<CollisionPolicy>("\"keepBoth\"").unwrap(),
            CollisionPolicy::KeepBoth
        );
        assert_eq!(
            serde_json::to_string(&SourceKind::Loose).unwrap(),
            "\"loose\""
        );
        assert!(ConversionMode::Both.includes_embedded() && ConversionMode::Both.includes_loose());
        assert!(!ConversionMode::Embedded.includes_loose());
        assert!(!ConversionMode::Loose.includes_embedded());
        assert_eq!(CollisionPolicy::default(), CollisionPolicy::Skip);
    }

    #[test]
    fn test_run_summary_round_trip() {
        let summary = RunSummary {
            succeeded_files: 2,
            source_deleted: 1,
            cancelled: true,
            loose: SourceCounts {
                found: 3,
                succeeded: 2,
                ..Default::default()
            },
            ..Default::default()
        };
        let json = serde_json::to_string(&summary).unwrap();
        assert!(json.contains(r#""succeededFiles":2"#));
        assert!(json.contains(r#""sourceDeleted":1"#));
        assert!(json.contains(r#""skippedExisting":0"#));
        let back: RunSummary = serde_json::from_str(&json).unwrap();
        assert_eq!(back, summary);
    }
}
