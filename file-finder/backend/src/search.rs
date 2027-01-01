//! File search and JSON export. Nothing here depends on Tauri, so it can be tested directly.

use glob::{Pattern, PatternError};
use jiff::{Timestamp, ZonedDateTime};
use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};
use std::collections::BTreeMap;
use std::fmt;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use walkdir::WalkDir;

/// Name of the progress event. The frontend declares the same name in `src/lib/ipc.ts`.
pub const SEARCH_PROGRESS_EVENT: &str = "search-progress";
const PROGRESS_INTERVAL: usize = 100;
const TEMP_PATH_MARKER: &str = " at path \"";
const TIMESTAMP_FORMAT: &str = "%Y-%m-%dT%H:%M:%S%.6f";
const TIMESTAMP_UTC_FORMAT: &str = "%Y-%m-%dT%H:%M:%S%.6fZ";

#[derive(Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DirectoryResult {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub matching_files: Vec<String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub subdirectories: BTreeMap<String, DirectoryResult>,
}

#[derive(Debug, Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Metadata {
    pub start_time: String,
    pub end_time: String,
    /// The same instants in UTC (RFC 3339, trailing `Z`), for tools that need an unambiguous time.
    pub start_time_utc: String,
    pub end_time_utc: String,
    pub execution_time_seconds: f64,
    pub execution_time_formatted: String,
    pub root_directory: String,
    pub file_types_searched: Vec<String>,
    pub exclusion_patterns: Vec<String>,
    pub total_directories_processed: usize,
    pub total_matching_files: usize,
}

/// A path the scan could not read, and why.
#[derive(Debug, Serialize, Clone, PartialEq)]
pub struct SkippedPath {
    pub path: String,
    pub reason: String,
}

#[derive(Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct OutputData {
    pub metadata: Metadata,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub skipped_paths: Vec<SkippedPath>,
    pub results: DirectoryResult,
}

/// Why a command failed. Sent to the frontend as `{ kind, message }`, so the UI switches on
/// `kind` and shows `message`. Keep the kinds in step with `SearchErrorKind` in `src/lib/ipc.ts`.
#[derive(Debug, Clone, PartialEq)]
pub enum SearchError {
    Cancelled,
    Busy,
    NoDestination,
    InvalidRoot(String),
    InvalidPattern(String),
    SaveFailed(String),
    RevealFailed(String),
    Internal(String),
}

impl SearchError {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Cancelled => "cancelled",
            Self::Busy => "busy",
            Self::NoDestination => "noDestination",
            Self::InvalidRoot(_) => "invalidRoot",
            Self::InvalidPattern(_) => "invalidPattern",
            Self::SaveFailed(_) => "saveFailed",
            Self::RevealFailed(_) => "revealFailed",
            Self::Internal(_) => "internal",
        }
    }
}

impl fmt::Display for SearchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cancelled => f.write_str("Operation cancelled by user"),
            Self::Busy => f.write_str("A search is already running"),
            Self::NoDestination => f.write_str("No save destination selected"),
            Self::InvalidRoot(message)
            | Self::InvalidPattern(message)
            | Self::SaveFailed(message)
            | Self::RevealFailed(message)
            | Self::Internal(message) => f.write_str(message),
        }
    }
}

impl Serialize for SearchError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut error = serializer.serialize_struct("SearchError", 2)?;
        error.serialize_field("kind", self.kind())?;
        error.serialize_field("message", &self.to_string())?;
        error.end()
    }
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub files_found: usize,
    pub dirs_scanned: usize,
}

/// Search input that has passed validation.
#[derive(Debug)]
pub struct SearchRequest {
    root: PathBuf,
    root_text: String,
    file_types: Vec<String>,
    extensions: Vec<String>,
    exclude_text: Vec<String>,
    excludes: Vec<Pattern>,
}

impl SearchRequest {
    pub fn new(
        root_dir: String,
        file_types: Vec<String>,
        exclude_patterns: Vec<String>,
    ) -> Result<Self, SearchError> {
        let root = PathBuf::from(&root_dir);
        if !root.is_absolute() {
            return Err(SearchError::InvalidRoot(format!(
                "Path is not absolute: {root_dir}"
            )));
        }
        if !root.exists() {
            return Err(SearchError::InvalidRoot(format!(
                "Path does not exist: {root_dir}"
            )));
        }
        if !root.is_dir() {
            return Err(SearchError::InvalidRoot(format!(
                "Path is not a directory: {root_dir}"
            )));
        }
        let excludes = exclude_patterns
            .iter()
            .map(|p| {
                compile_exclude(p).map_err(|e| {
                    SearchError::InvalidPattern(format!("Invalid exclusion pattern \"{p}\": {e}"))
                })
            })
            .collect::<Result<_, _>>()?;

        Ok(Self {
            root,
            root_text: root_dir,
            extensions: file_types.iter().map(|t| normalize_extension(t)).collect(),
            file_types,
            exclude_text: exclude_patterns,
            excludes,
        })
    }

    fn is_excluded(&self, name: &str) -> bool {
        let name = name.to_lowercase();
        self.excludes.iter().any(|p| p.matches(&name))
    }

    fn matches_extension(&self, path: &Path) -> bool {
        let ext = path.extension().unwrap_or_default().to_string_lossy();
        self.extensions.contains(&normalize_extension(&ext))
    }
}

/// Lowercases the pattern; names are lowercased too, so matching ignores case.
/// `glob`'s own case-insensitive option only covers ASCII.
fn compile_exclude(pattern: &str) -> Result<Pattern, PatternError> {
    Pattern::new(&pattern.to_lowercase())
}

/// Lowercases an extension and ensures a leading dot, so `XML` and `.xml` are the same.
fn normalize_extension(ext: &str) -> String {
    let ext = ext.trim().to_lowercase();
    if ext.starts_with('.') {
        ext
    } else {
        format!(".{ext}")
    }
}

/// Scans the root folder. Paths that cannot be read are recorded and skipped.
pub fn run(
    request: SearchRequest,
    cancel: &AtomicBool,
    mut on_progress: impl FnMut(Progress),
) -> Result<OutputData, SearchError> {
    let started = Instant::now();
    let start_time = timestamp();
    let start_time_utc = timestamp_utc();

    let mut progress = Progress {
        files_found: 0,
        dirs_scanned: 0,
    };
    let mut processed = 0;
    let mut results = DirectoryResult::default();
    let mut skipped_paths = Vec::new();

    // Exclusions apply to folder names only. Depth 0 is the folder the user picked, so it is
    // never excluded, and a file is never excluded by its name.
    let entries = WalkDir::new(&request.root).into_iter().filter_entry(|e| {
        e.depth() == 0
            || !e.file_type().is_dir()
            || !request.is_excluded(&e.file_name().to_string_lossy())
    });

    for entry in entries {
        if cancel.load(Ordering::SeqCst) {
            return Err(SearchError::Cancelled);
        }

        match entry {
            Ok(entry) if entry.file_type().is_dir() => progress.dirs_scanned += 1,
            // A link to a folder is not entered, so it is neither a scanned folder nor a file.
            Ok(entry) if entry.path_is_symlink() && entry.path().is_dir() => {}
            Ok(entry) => {
                if request.matches_extension(entry.path()) {
                    if let Ok(relative) = entry.path().strip_prefix(&request.root) {
                        progress.files_found += 1;
                        let name = entry.file_name().to_string_lossy().into_owned();
                        insert_into_tree(&mut results, relative, name);
                    }
                }
            }
            Err(error) => {
                let reason = match error.io_error() {
                    Some(io_error) => io_error.to_string(),
                    None => error.to_string(),
                };
                let path = error.path().unwrap_or(&request.root);
                if path == request.root {
                    return Err(SearchError::InvalidRoot(format!(
                        "Cannot read {}: {reason}",
                        request.root_text
                    )));
                }
                skipped_paths.push(SkippedPath {
                    path: path.to_string_lossy().into_owned(),
                    reason,
                });
            }
        }

        processed += 1;
        if processed % PROGRESS_INTERVAL == 0 {
            on_progress(progress);
        }
    }

    sort_all_files(&mut results);
    skipped_paths.sort_by(|a, b| a.path.cmp(&b.path));
    let elapsed = started.elapsed();

    Ok(OutputData {
        metadata: Metadata {
            start_time,
            end_time: timestamp(),
            start_time_utc,
            end_time_utc: timestamp_utc(),
            execution_time_seconds: elapsed.as_secs_f64(),
            execution_time_formatted: format_duration(elapsed),
            root_directory: request.root_text,
            file_types_searched: request.file_types,
            exclusion_patterns: request.exclude_text,
            total_directories_processed: progress.dirs_scanned,
            total_matching_files: progress.files_found,
        },
        skipped_paths,
        results,
    })
}

/// Writes to a temporary file beside `path`, then renames it into place, so a failed
/// write never leaves a truncated export or destroys the previous one.
pub fn save(path: &Path, output: &OutputData) -> Result<(), SearchError> {
    let folder = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    let failed = |e: &io::Error| {
        SearchError::SaveFailed(format!(
            "Could not save to {}: {}",
            path.display(),
            reason(e)
        ))
    };
    let mut file = temp_file_in(folder).map_err(|e| failed(&e))?;
    write_json(&mut file, output).map_err(|e| failed(&e))?;
    file.as_file().sync_all().map_err(|e| failed(&e))?;
    file.persist(path).map_err(|e| failed(&e.error))?;
    Ok(())
}

/// The operating system's message for an error. `tempfile` appends ` at path "<temp file>"`
/// to its errors, which would leak the temporary name, so that suffix is cut off.
fn reason(error: &io::Error) -> String {
    let text = error.to_string();
    match text.rfind(TEMP_PATH_MARKER) {
        Some(end) => text[..end].to_owned(),
        None => text,
    }
}

fn temp_file_in(folder: &Path) -> io::Result<tempfile::NamedTempFile> {
    // tempfile defaults to owner-only access; use the normal umask-based mode instead.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .permissions(std::os::unix::fs::PermissionsExt::from_mode(0o666))
        .tempfile_in(folder);
    #[cfg(not(unix))]
    tempfile::NamedTempFile::new_in(folder)
}

fn write_json(writer: impl Write, output: &OutputData) -> io::Result<()> {
    let mut writer = BufWriter::new(writer);
    serde_json::to_writer_pretty(&mut writer, output)?;
    // Dropping a BufWriter discards write errors, so flush explicitly.
    writer.flush()
}

fn insert_into_tree(root: &mut DirectoryResult, relative_path: &Path, file_name: String) {
    let mut node = root;
    for component in relative_path.parent().unwrap_or(Path::new("")).components() {
        let dir_name = component.as_os_str().to_string_lossy().into_owned();
        node = node.subdirectories.entry(dir_name).or_default();
    }
    node.matching_files.push(file_name);
}

fn sort_all_files(node: &mut DirectoryResult) {
    node.matching_files.sort_by_key(|name| name.to_lowercase());
    for child in node.subdirectories.values_mut() {
        sort_all_files(child);
    }
}

fn timestamp() -> String {
    ZonedDateTime::now().strftime(TIMESTAMP_FORMAT).to_string()
}

fn timestamp_utc() -> String {
    Timestamp::now().strftime(TIMESTAMP_UTC_FORMAT).to_string()
}

fn format_duration(duration: Duration) -> String {
    format!(
        "{} seconds, {} milliseconds",
        duration.as_secs(),
        duration.subsec_millis()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    fn tree(files: &[&str]) -> TempDir {
        let dir = tempfile::tempdir().unwrap();
        for file in files {
            let path = dir.path().join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "x").unwrap();
        }
        dir
    }

    fn request(
        root: &Path,
        types: &[&str],
        excludes: &[&str],
    ) -> Result<SearchRequest, SearchError> {
        let owned = |values: &[&str]| values.iter().map(|v| v.to_string()).collect();
        SearchRequest::new(
            root.to_string_lossy().into_owned(),
            owned(types),
            owned(excludes),
        )
    }

    fn search(root: &Path, types: &[&str], excludes: &[&str]) -> OutputData {
        let request = request(root, types, excludes).unwrap();
        run(request, &AtomicBool::new(false), |_| {}).unwrap()
    }

    fn found(root: &Path, types: &[&str], excludes: &[&str]) -> usize {
        search(root, types, excludes).metadata.total_matching_files
    }

    #[test]
    fn exclusions_ignore_case() {
        let dir = tree(&["Temp/a.xml", "TEMP2/a.xml", "ÉTÉ/a.xml", "ok/a.xml"]);
        assert_eq!(found(dir.path(), &[".xml"], &["*temp*"]), 2);
        assert_eq!(found(dir.path(), &[".xml"], &["TEMP"]), 3);
        assert_eq!(found(dir.path(), &[".xml"], &["*TeMp*", "été"]), 1);
    }

    #[test]
    fn exclusions_apply_to_folder_names_only() {
        let dir = tree(&[
            "node_modules/a.xml",
            "cache_notes.xml",
            "a_cache/keep.xml",
            "Bone Temple (2026)/movie.xml",
            "Temple.xml",
        ]);
        // A plain pattern is a whole-name match, so it never catches a longer folder name.
        assert_eq!(found(dir.path(), &[".xml"], &["node_modules", "cache"]), 4);
        assert_eq!(found(dir.path(), &[".xml"], &["temp"]), 5);
        // A wildcard widens the match, but files are still never excluded by name.
        assert_eq!(found(dir.path(), &[".xml"], &["*cache*"]), 4);
        assert_eq!(found(dir.path(), &[".xml"], &["*temp*"]), 4);
        assert_eq!(found(dir.path(), &[".xml"], &["*.xml"]), 5);
    }

    #[test]
    fn temp_and_backup_folders_are_skipped_at_any_depth() {
        let dir = tree(&[
            "Temp/a.xml",
            "BACKUP/b.xml",
            "x/y/backup/c.xml",
            "Movies/Bone Temple (2026)/d.xml",
        ]);
        assert_eq!(found(dir.path(), &[".xml"], &["temp", "backup"]), 1);
    }

    #[test]
    fn exclusions_do_not_apply_to_the_chosen_folder() {
        let dir = tree(&["my_backup/a.xml", "my_backup/old_backup/b.xml"]);
        let root = dir.path().join("my_backup");
        assert_eq!(found(&root, &[".xml"], &["*backup*"]), 1);
    }

    #[test]
    fn invalid_exclusions_are_rejected() {
        let dir = tree(&[]);
        let error = request(dir.path(), &[".xml"], &["*ok*", "[abc"]).unwrap_err();
        assert_eq!(error.kind(), "invalidPattern");
        assert!(error.to_string().contains("\"[abc\""), "{error}");
    }

    #[test]
    fn extensions_match_with_or_without_dot_and_in_any_case() {
        let dir = tree(&["a.xml", "b.XML", "c.xmlx", "noext"]);
        for types in [["xml"], [".xml"], ["XML"]] {
            assert_eq!(found(dir.path(), &types, &[]), 2, "{types:?}");
        }
    }

    #[test]
    fn missing_or_non_folder_roots_are_rejected() {
        let dir = tree(&["a.xml"]);
        let missing = request(&dir.path().join("nope"), &[], &[]).unwrap_err();
        assert_eq!(missing.kind(), "invalidRoot");
        assert!(missing.to_string().starts_with("Path does not exist"));
        let file = request(&dir.path().join("a.xml"), &[], &[]).unwrap_err();
        assert_eq!(file.kind(), "invalidRoot");
        assert!(file.to_string().starts_with("Path is not a directory"));
    }

    #[test]
    fn relative_roots_are_rejected() {
        for relative in [".", "..", "some/folder"] {
            let error = request(Path::new(relative), &[], &[]).unwrap_err();
            assert_eq!(error.kind(), "invalidRoot");
            assert!(
                error.to_string().starts_with("Path is not absolute"),
                "{relative}: {error}"
            );
        }
    }

    #[test]
    fn cancelling_stops_the_scan() {
        let dir = tree(&["a.xml"]);
        let request = request(dir.path(), &[".xml"], &[]).unwrap();
        let error = run(request, &AtomicBool::new(true), |_| {}).unwrap_err();
        assert_eq!(error, SearchError::Cancelled);
    }

    #[test]
    fn json_keeps_the_existing_layout() {
        let dir = tree(&["sub/b.xml", "sub/A.xml", "c.xml"]);
        let json = serde_json::to_value(search(dir.path(), &[".xml"], &[])).unwrap();
        let expected = serde_json::json!({
            "matchingFiles": ["c.xml"],
            "subdirectories": { "sub": { "matchingFiles": ["A.xml", "b.xml"] } }
        });
        assert_eq!(json["results"], expected);
        assert_eq!(json["metadata"]["totalDirectoriesProcessed"], 2);
        let metadata = &json["metadata"];
        assert!(!metadata["startTime"].as_str().unwrap().ends_with('Z'));
        for key in ["startTimeUtc", "endTimeUtc"] {
            let value = metadata[key].as_str().unwrap();
            assert!(value.ends_with('Z'), "{key}: {value}");
            assert!(value.parse::<Timestamp>().is_ok(), "{key}: {value}");
        }
        assert!(json.get("skippedPaths").is_none());
    }

    #[test]
    fn skipped_paths_are_exported_with_reasons() {
        let dir = tree(&[]);
        let mut output = search(dir.path(), &[], &[]);
        output.skipped_paths.push(SkippedPath {
            path: "locked".into(),
            reason: "Access is denied".into(),
        });
        let json = serde_json::to_value(output).unwrap();
        let expected = serde_json::json!([{ "path": "locked", "reason": "Access is denied" }]);
        assert_eq!(json["skippedPaths"], expected);
    }

    #[cfg(unix)]
    #[test]
    fn links_to_folders_are_not_counted_as_scanned_folders_or_files() {
        let dir = tree(&["real/a.xml", "plain.xml"]);
        std::os::unix::fs::symlink(dir.path().join("real"), dir.path().join("link.xml")).unwrap();
        std::os::unix::fs::symlink(dir.path().join("plain.xml"), dir.path().join("alias.xml"))
            .unwrap();
        let output = search(dir.path(), &[".xml"], &[]);
        assert_eq!(output.metadata.total_directories_processed, 2);
        assert_eq!(output.metadata.total_matching_files, 3);
    }

    #[cfg(unix)]
    #[test]
    fn unreadable_folders_are_skipped_and_reported() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tree(&["locked/a.xml", "open/b.xml"]);
        let locked = dir.path().join("locked");
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
        // Root can read everything, so there is nothing to verify in that case.
        let enforced = fs::read_dir(&locked).is_err();
        let output = search(dir.path(), &[".xml"], &[]);
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();

        if enforced {
            assert_eq!(output.metadata.total_matching_files, 1);
            assert_eq!(output.skipped_paths.len(), 1);
            assert_eq!(output.skipped_paths[0].path, locked.to_string_lossy());
            assert!(output.skipped_paths[0].reason.contains("denied"));
        }
    }

    #[test]
    fn save_replaces_the_file_and_leaves_no_temporary_files() {
        let dir = tree(&["export.json"]);
        let path = dir.path().join("export.json");
        save(&path, &search(dir.path(), &[], &[])).unwrap();
        let json: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert!(json["metadata"].is_object());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn save_errors_name_the_destination_without_temporary_files() {
        let dir = tree(&[]);
        let path = dir.path().join("missing").join("export.json");
        let error = save(&path, &search(dir.path(), &[], &[])).unwrap_err();
        let expected = format!("Could not save to {}: ", path.display());
        let message = error.to_string();
        assert_eq!(error.kind(), "saveFailed");
        assert!(message.starts_with(&expected), "{message}");
        assert!(!message.contains(" at path"), "{message}");
        assert!(message.contains("(os error"), "{message}");
    }

    #[test]
    fn errors_serialize_as_kind_and_message() {
        let cases = [
            (
                SearchError::Cancelled,
                "cancelled",
                "Operation cancelled by user",
            ),
            (SearchError::Busy, "busy", "A search is already running"),
            (
                SearchError::NoDestination,
                "noDestination",
                "No save destination selected",
            ),
            (SearchError::InvalidRoot("x".into()), "invalidRoot", "x"),
            (
                SearchError::InvalidPattern("y".into()),
                "invalidPattern",
                "y",
            ),
            (SearchError::SaveFailed("z".into()), "saveFailed", "z"),
            (SearchError::RevealFailed("v".into()), "revealFailed", "v"),
            (SearchError::Internal("w".into()), "internal", "w"),
        ];
        for (error, kind, message) in cases {
            let json = serde_json::to_value(&error).unwrap();
            assert_eq!(
                json,
                serde_json::json!({ "kind": kind, "message": message })
            );
        }
    }

    #[test]
    fn progress_uses_camel_case_fields() {
        let json = serde_json::to_value(Progress {
            files_found: 3,
            dirs_scanned: 2,
        })
        .unwrap();
        assert_eq!(
            json,
            serde_json::json!({ "filesFound": 3, "dirsScanned": 2 })
        );
    }

    #[test]
    fn write_errors_are_reported() {
        struct FullDisk;
        impl Write for FullDisk {
            fn write(&mut self, _: &[u8]) -> io::Result<usize> {
                Err(io::Error::other("disk full"))
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let dir = tree(&[]);
        let error = write_json(FullDisk, &search(dir.path(), &[], &[])).unwrap_err();
        assert!(error.to_string().contains("disk full"));
    }
}
