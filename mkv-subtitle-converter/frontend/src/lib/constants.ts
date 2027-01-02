// Tauri command names — keep in sync with backend src/commands.rs
export const CMD_PROCESS_MKV_DIRECTORY = 'process_mkv_directory';
export const CMD_ABORT_PROCESSING = 'abort_mkv_directory_processing';
export const CMD_GET_SIDECAR_VERSION = 'get_sidecar_version';
export const CMD_INIT_SESSION_LOG = 'initialize_session_log';
export const CMD_CHECK_SESSION_LOG = 'check_session_log';
export const CMD_GET_DIRECTORY_STATS = 'get_directory_stats';
export const CMD_READ_REPORT_FILE = 'read_report_file';
export const CMD_GET_HISTORY_COUNT = 'get_history_count';
export const CMD_READ_SESSION_LOG = 'read_session_log';
export const CMD_SAVE_LOG_FILE = 'save_log_file';
export const CMD_CLEAR_PROCESSING_HISTORY = 'clear_processing_history';
export const CMD_GET_HISTORY_NOTICE = 'get_history_notice';

// Tauri event names — keep in sync with backend src/constants.rs
export const EVENT_PROCESS_LOG = 'process-log';
export const EVENT_LARGE_BATCH_WARNING = 'large-batch-warning';
export const EVENT_DB_INIT_FAILED = 'db-init-failed';

// User-facing copy for the conversion options. Kept in one place so the cards, tooltips and
// settings page always say the same thing.
export const UI_STRINGS = {
  mode: {
    embedded: {
      label: 'Embedded',
      description: 'Extract subtitle tracks from inside .mkv files'
    },
    loose: {
      label: 'Loose',
      description: 'Convert .srt files that sit next to your videos'
    },
    both: {
      label: 'Both',
      description: 'Do both in one run'
    }
  },
  collision: {
    skip: { label: 'Skip', description: 'Keep the existing .ass file and skip the conversion' },
    overwrite: {
      label: 'Overwrite',
      description: 'Replace existing .ass files (previously converted MKVs run again)'
    },
    keepBoth: { label: 'Keep both', description: 'Write a new file with a numbered name' }
  },
  deleteSource: {
    label: 'Delete the .srt after a verified conversion',
    description:
      'Permanent: the .srt is removed (not sent to the recycle bin) only after its .ass was written and checked. It is kept when the encoding was guessed, any cue could not be converted, any formatting could not be carried over, or the file is read-only.',
    startWarning:
      'Starting will permanently delete each .srt file once its .ass file is written and verified.'
  },
  styleChip: 'Trebuchet MS · 20 pt · white'
} as const;

/** Timings and offsets (in ms and px) for the queue pill tooltip. */
export const UI_CONSTANTS = {
  TOOLTIP_HIDE_DELAY_MS: 150,
  TOOLTIP_OFFSET_PX: 8,
  TOOLTIP_BOUNDARY_MARGIN: 10
} as const;

/** DOM event names used by the queue pill tooltip. */
export const DOM_EVENTS = {
  MOUSE_ENTER: 'mouseenter',
  MOUSE_LEAVE: 'mouseleave'
} as const;

/** Shown in the queue pill tooltip when the selected source matches no file. */
export const QUEUE_TOOLTIP_EMPTY = 'No matching files';

/** Native window color per resolved theme; must match `--bg-canvas` in styles/_variables.scss. */
export const WINDOW_BACKGROUND: Record<'dark' | 'light', string> = {
  dark: '#0e1117',
  light: '#f0f2f5'
};

/** Longest wait for a painted frame before the window is shown, in case frames don't fire while it is hidden. */
export const PAINT_WAIT_TIMEOUT_MS = 150;

/** Set on the root element for the frames of a theme switch, so colors change all at once. */
export const THEME_SWITCHING_CLASS = 'theme-switching';

/** localStorage key holding the chosen theme so app.html can apply it before the first paint. */
export const THEME_STORAGE_KEY = 'mkv-subtitle-converter-theme';
/** Last FFmpeg/FFprobe version lines, so About shows them at once on the next launch. */
export const TOOL_VERSIONS_STORAGE_KEY = 'mkv-subtitle-converter-tool-versions';
