pub const EVENT_PROCESS_LOG: &str = "process-log";
pub const EVENT_PROCESS_PROGRESS: &str = "process-progress";
pub const EVENT_LARGE_BATCH_WARNING: &str = "large-batch-warning";
pub const EVENT_DB_INIT_FAILED: &str = "db-init-failed";
pub const EVENT_RESOURCE_THROTTLE: &str = "resource-throttle";

pub const BINARY_FFMPEG: &str = "ffmpeg";
pub const BINARY_FFPROBE: &str = "ffprobe";
pub const BINARY_MKVMERGE: &str = "mkvmerge";

pub const LOG_MSG_PIPELINE_ABORTED: &str = "Pipeline aborted by user";
pub const LOG_MSG_PIPELINE_ERROR: &str = "Pipeline encountered an error";
pub const LOG_MSG_COMPLETED: &str = "completed successfully";
pub const LOG_MSG_SYSTEM_GUARD_PAUSE: &str = "  | [SYSTEM GUARD] System congested (CPU: {:.1}%, Mem Avail: {:.1}%). Pausing pipeline to protect OS...";
pub const LOG_MSG_SYSTEM_GUARD_RESUME: &str = "  | [SYSTEM GUARD] Resources freed. Resuming pipeline operations (CPU: {:.1}%, Mem Avail: {:.1}%)...";
pub const LOG_MSG_GRACEFUL_SHUTDOWN: &str =
    "Graceful shutdown initiated. Waiting for sidecars to terminate...";

pub const DIR_PROCESSED_FILES: &str = "processed_files";
/// Hidden folder, beside `processed_files`, that holds in-progress outputs until they are verified.
pub const DIR_PROCESSING_TMP: &str = ".processing_tmp";
/// Prefix of every temp output name; the stale sweep only ever touches files with this prefix.
pub const TMP_FILE_PREFIX: &str = "mkvfm_";
/// A temp file untouched for this long is treated as a crash leftover and removed.
pub const STALE_TMP_AGE_SECS: u64 = 600;
pub const RENAME_RETRY_ATTEMPTS: u32 = 8;
pub const RENAME_RETRY_DELAY_MS: u64 = 200;
/// Allowed duration difference between source and output: the larger of the two limits applies.
pub const VERIFY_DURATION_TOLERANCE_SECS: f64 = 2.0;
pub const VERIFY_DURATION_TOLERANCE_RATIO: f64 = 0.01;
pub const LOG_MSG_ERROR_PREFIX: &str = "  | [ERROR]";
pub const SUMMARY_HEADER_SUCCESS: &str = "[SUCCESS] Success!";
pub const SUMMARY_HEADER_PARTIAL: &str = "[WARNING] Completed with failures!";
pub const SUMMARY_HEADER_FAILED: &str = "[ERROR] All files failed!";
pub const LOG_MSG_OUTPUT_REPLACED: &str = "  | [INFO] Replaced earlier output";
pub const LOG_MSG_STALE_TMP_REMOVED: &str = "[INFO] Removed stale temporary file";

pub const FFMPEG_ARG_ANALYZEDURATION: &str = "-analyzeduration";
pub const FFMPEG_ARG_PROBESIZE: &str = "-probesize";
pub const FFMPEG_ARG_100M: &str = "100M";
pub const FFMPEG_ARG_MAX_MUXING_QUEUE_SIZE: &str = "-max_muxing_queue_size";
pub const FFMPEG_ARG_4096: &str = "4096";

pub const SESSION_LOG_FILE: &str = "session.log";
pub const SESSION_LOG_1_FILE: &str = "session.1.log";
pub const SESSION_LOG_2_FILE: &str = "session.2.log";

pub const CODEC_SUFFIX_NVENC: &str = "_nvenc";
pub const CODEC_SUFFIX_AMF: &str = "_amf";
pub const CODEC_SUFFIX_QSV: &str = "_qsv";
pub const CODEC_SUFFIX_VIDEOTOOLBOX: &str = "_videotoolbox";

pub const LOG_MSG_INIT_STREAM_COPY: &str =
    "  | [INFO] Initializing primary stream copy protocol (FFmpeg)...";
pub const LOG_MSG_ASS_CONVERSION_FAILED: &str = "  | [ERROR] ASS conversion retry also failed. Subtitle codec may be undecodable (e.g. WebVTT/none). File marked as failed.";
pub const LOG_MSG_PIPELINE_ACTIVE: &str =
    "Pipeline is already actively processing. Please wait for operations to conclude.";

/// Pause between launches of sidecar work, so processes do not all start at once.
pub const LAUNCH_STAGGER_MS: u64 = 250;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_system_guard_logging_constants() {
        assert!(LOG_MSG_SYSTEM_GUARD_PAUSE.contains("[SYSTEM GUARD]"));
        assert!(LOG_MSG_SYSTEM_GUARD_PAUSE.contains("Pausing pipeline"));
        assert!(LOG_MSG_SYSTEM_GUARD_RESUME.contains("[SYSTEM GUARD]"));
        assert!(LOG_MSG_SYSTEM_GUARD_RESUME.contains("Resuming pipeline"));
    }

    #[test]
    fn test_graceful_shutdown_constant() {
        assert!(LOG_MSG_GRACEFUL_SHUTDOWN.contains("Graceful shutdown"));
    }

    #[test]
    fn test_ffmpeg_args() {
        assert_eq!(FFMPEG_ARG_ANALYZEDURATION, "-analyzeduration");
        assert_eq!(FFMPEG_ARG_PROBESIZE, "-probesize");
        assert_eq!(FFMPEG_ARG_100M, "100M");
    }
}

/// Label Tauri gives the window in `tauri.conf.json` when none is set.
pub const MAIN_WINDOW_LABEL: &str = "main";
/// How long the page gets to show the window before the backend does it.
pub const WINDOW_SHOW_FALLBACK: std::time::Duration = std::time::Duration::from_secs(3);
