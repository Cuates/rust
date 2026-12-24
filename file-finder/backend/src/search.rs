//! File search and JSON export. Nothing here depends on Tauri, so it can be tested directly.

use glob::{Pattern, PatternError};
use jiff::ZonedDateTime;
use serde::Serialize;
use std::collections::BTreeMap;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use walkdir::WalkDir;

pub const CANCELLED: &str = "Operation cancelled by user";
const PROGRESS_INTERVAL: usize = 100;
const TIMESTAMP_FORMAT: &str = "%Y-%m-%dT%H:%M:%S%.6f";

#[derive(Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DirectoryResult {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub matching_files: Vec<String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub subdirectories: BTreeMap<String, DirectoryResult>,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Metadata {
    pub start_time: String,
    pub end_time: String,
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

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OutputData {
    pub metadata: Metadata,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub skipped_paths: Vec<SkippedPath>,
    pub results: DirectoryResult,
}

#[derive(Debug, Clone, Copy, Serialize)]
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
    ) -> Result<Self, String> {
        let root = PathBuf::from(&root_dir);
        if !root.exists() {
            return Err(format!("Path does not exist: {root_dir}"));
        }
        if !root.is_dir() {
            return Err(format!("Path is not a directory: {root_dir}"));
        }
        let excludes = exclude_patterns
            .iter()
            .map(|p| {
                compile_exclude(p).map_err(|e| format!("Invalid exclusion pattern \"{p}\": {e}"))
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
) -> Result<OutputData, String> {
    let started = Instant::now();
    let start_time = timestamp();

    let mut progress = Progress {
        files_found: 0,
        dirs_scanned: 0,
    };
    let mut processed = 0;
    let mut results = DirectoryResult::default();
    let mut skipped_paths = Vec::new();

    // Depth 0 is the folder the user picked, so exclusions never apply to it.
    let entries = WalkDir::new(&request.root)
        .into_iter()
        .filter_entry(|e| e.depth() == 0 || !request.is_excluded(&e.file_name().to_string_lossy()));

    for entry in entries {
        if cancel.load(Ordering::SeqCst) {
            return Err(CANCELLED.into());
        }

        match entry {
            Ok(entry) if entry.path().is_dir() => progress.dirs_scanned += 1,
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
                    return Err(format!("Cannot read {}: {reason}", request.root_text));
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
pub fn save(path: &Path, output: &OutputData) -> Result<(), String> {
    let folder = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    let mut builder = tempfile::Builder::new();
    // tempfile defaults to owner-only access; use the normal umask-based mode instead.
    #[cfg(unix)]
    builder.permissions(std::os::unix::fs::PermissionsExt::from_mode(0o666));

    let mut file = builder
        .tempfile_in(folder)
        .map_err(|e| format!("File creation failed: {e}"))?;
    write_json(&mut file, output).map_err(|e| format!("Writing the JSON failed: {e}"))?;
    file.as_file()
        .sync_all()
        .map_err(|e| format!("Writing the JSON failed: {e}"))?;
    file.persist(path)
        .map_err(|e| format!("Saving the JSON failed: {}", e.error))?;
    Ok(())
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

fn format_duration(duration: Duration) -> String {
    format!(
        "{} seconds, {} milliseconds",
        duration.as_secs(),
        duration.subsec_millis()
    )
}
