//! Work discovery and output-name collision handling.
//!
//! Pure filesystem logic with no Tauri types, so it is testable on every platform.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::models::{CollisionPolicy, ConversionMode, SourceKind};
use crate::subtitle::TMP_DIR_NAME;

/// One input file to convert: an MKV with embedded tracks or a loose SRT.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkItem {
    pub path: PathBuf,
    /// The queue folder the file was found under.
    pub root: String,
    pub kind: SourceKind,
}

fn has_extension(path: &Path, ext: &str) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case(ext))
}

/// True for the intermediate SRT files this app writes next to an MKV during extraction.
pub fn is_extraction_leftover(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.to_ascii_lowercase().ends_with("_extracted.srt"))
}

/// Walks `root` (without following links, skipping `.processing_tmp` directories) and
/// returns the files with the given extension (case-insensitive).
pub fn walk_by_extension(root: &str, recursive: bool, ext: &str) -> Vec<PathBuf> {
    let mut walker = walkdir::WalkDir::new(root).follow_links(false);
    if !recursive {
        walker = walker.max_depth(1);
    }

    walker
        .into_iter()
        .filter_entry(|e| !(e.file_type().is_dir() && e.file_name() == TMP_DIR_NAME))
        .flatten()
        .filter(|e| e.file_type().is_file() && has_extension(e.path(), ext))
        .map(|e| e.into_path())
        .collect()
}

/// Removes files a killed run left in `.processing_tmp` folders under the queue folders
/// (`*.part` and `*_extracted.srt` only), then each folder if it is empty. Returns the number of
/// files removed. Only the app's own intermediate names are touched, never a sweep by wildcard.
pub fn sweep_stale_tmp(paths: &[String], recursive: bool) -> usize {
    let mut removed = 0;
    for root in paths {
        let mut walker = walkdir::WalkDir::new(root).follow_links(false);
        if !recursive {
            walker = walker.max_depth(1);
        }
        let tmp_dirs: Vec<PathBuf> = walker
            .into_iter()
            .flatten()
            .filter(|e| e.file_type().is_dir() && e.file_name() == TMP_DIR_NAME)
            .map(|e| e.into_path())
            .collect();
        for dir in tmp_dirs {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                let is_ours = entry.file_type().is_ok_and(|t| t.is_file())
                    && (has_extension(&path, "part") || is_extraction_leftover(&path));
                if is_ours && std::fs::remove_file(&path).is_ok() {
                    removed += 1;
                }
            }
            let _ = std::fs::remove_dir(&dir);
        }
    }
    removed
}

pub fn discover_srt_files(paths: &[String], recursive: bool) -> Vec<(PathBuf, String)> {
    let mut results = Vec::new();
    for root in paths {
        for p in walk_by_extension(root, recursive, "srt") {
            if !is_extraction_leftover(&p) {
                results.push((p, root.clone()));
            }
        }
    }
    results
}

/// Finds everything a run has to convert for `mode`: MKVs first, then loose SRTs.
/// A file reachable through several queue folders is returned once (first folder wins).
pub fn discover_work(paths: &[String], recursive: bool, mode: ConversionMode) -> Vec<WorkItem> {
    let mut seen: HashSet<PathBuf> = HashSet::new();
    let mut items = Vec::new();

    let mut push = |p: PathBuf, root: String, kind: SourceKind| {
        let key = std::fs::canonicalize(&p).unwrap_or_else(|_| p.clone());
        if seen.insert(key) {
            items.push(WorkItem {
                path: p,
                root,
                kind,
            });
        }
    };

    if mode.includes_embedded() {
        for (p, root) in crate::process::discover_mkv_files(paths, recursive) {
            push(p, root, SourceKind::Embedded);
        }
    }
    if mode.includes_loose() {
        for (p, root) in discover_srt_files(paths, recursive) {
            push(p, root, SourceKind::Loose);
        }
    }
    items
}

// -----------------------------------------------------------------------------
// Collisions
// -----------------------------------------------------------------------------

/// The decision for one output file.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Resolution {
    /// Write to this path.
    Write(PathBuf),
    /// Do not write: the output already exists (Skip policy).
    Skip,
}

/// Decides output names for the whole run. Names are reserved under a lock, so
/// concurrent workers never pick the same path.
///
/// An output created by this same run is never replaced: under `Overwrite` only files that
/// existed before the run are replaced, and a second output with the same name gets a suffix.
/// This keeps `movie.en.srt` and an embedded English track of `movie.mkv` from destroying each other.
pub struct CollisionResolver {
    policy: CollisionPolicy,
    reserved: Mutex<HashSet<String>>,
}

fn key_of(p: &Path) -> String {
    let s = p.to_string_lossy().into_owned();
    if cfg!(any(windows, target_os = "macos")) {
        s.to_lowercase()
    } else {
        s
    }
}

impl CollisionResolver {
    pub fn new(policy: CollisionPolicy) -> Self {
        Self {
            policy,
            reserved: Mutex::new(HashSet::new()),
        }
    }

    pub fn policy(&self) -> CollisionPolicy {
        self.policy
    }

    /// Reserves and returns the path to write for `desired`, or `Skip`.
    pub fn resolve(&self, desired: &Path) -> Resolution {
        let mut reserved = self.reserved.lock().unwrap_or_else(|e| e.into_inner());
        let taken_in_run = reserved.contains(&key_of(desired));
        let on_disk = desired.exists();

        let direct = match self.policy {
            CollisionPolicy::Skip => !taken_in_run && !on_disk,
            CollisionPolicy::Overwrite => !taken_in_run,
            CollisionPolicy::KeepBoth => !taken_in_run && !on_disk,
        };
        if direct {
            reserved.insert(key_of(desired));
            return Resolution::Write(desired.to_path_buf());
        }
        if self.policy == CollisionPolicy::Skip {
            return Resolution::Skip;
        }

        // KeepBoth, or Overwrite where this run already produced the name.
        let stem = desired
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let ext = desired
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy()))
            .unwrap_or_default();
        for n in 2..10_000u32 {
            let candidate = desired.with_file_name(format!("{stem} ({n}){ext}"));
            if !reserved.contains(&key_of(&candidate)) && !candidate.exists() {
                reserved.insert(key_of(&candidate));
                return Resolution::Write(candidate);
            }
        }
        Resolution::Skip
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn touch(p: &Path) {
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(p, b"x").unwrap();
    }

    fn paths(dir: &Path) -> Vec<String> {
        vec![dir.to_string_lossy().into_owned()]
    }

    #[test]
    fn sweeps_only_our_stale_files_in_tmp_dirs() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let tmp = d.join(".processing_tmp");
        touch(&tmp.join("a.123-1.part"));
        touch(&tmp.join("m_track1_x_default0_forced0_extracted.srt"));
        touch(&tmp.join("keep.txt"));
        touch(&d.join("outside.part"));
        touch(&d.join("sub").join(".processing_tmp").join("b.1-2.part"));

        assert_eq!(sweep_stale_tmp(&paths(d), false), 2);
        assert!(tmp.join("keep.txt").exists());
        assert!(d.join("outside.part").exists());
        assert!(
            d.join("sub")
                .join(".processing_tmp")
                .join("b.1-2.part")
                .exists()
        );

        assert_eq!(sweep_stale_tmp(&paths(d), true), 1);
        assert!(!d.join("sub").join(".processing_tmp").exists());
    }

    #[test]
    fn finds_srt_case_insensitively_and_skips_leftovers_and_tmp_dirs() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        touch(&d.join("a.srt"));
        touch(&d.join("B.SRT"));
        touch(&d.join("c.txt"));
        touch(&d.join("movie_track2_en_default0_forced0_extracted.srt"));
        touch(&d.join(".processing_tmp").join("x.srt"));
        touch(&d.join("sub").join("deep.srt"));

        let flat = discover_srt_files(&paths(d), false);
        let mut names: Vec<_> = flat
            .iter()
            .map(|(p, _)| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(names, vec!["B.SRT", "a.srt"]);

        let deep = discover_srt_files(&paths(d), true);
        assert_eq!(deep.len(), 3);
        assert!(deep.iter().all(|(_, root)| root == &paths(d)[0]));
    }

    #[test]
    fn discover_work_respects_mode_and_order() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        touch(&d.join("a.mkv"));
        touch(&d.join("a.en.srt"));
        touch(&d.join("b.srt"));

        let count = |mode| {
            let items = discover_work(&paths(d), false, mode);
            (
                items
                    .iter()
                    .filter(|i| i.kind == SourceKind::Embedded)
                    .count(),
                items.iter().filter(|i| i.kind == SourceKind::Loose).count(),
            )
        };
        assert_eq!(count(ConversionMode::Embedded), (1, 0));
        assert_eq!(count(ConversionMode::Loose), (0, 2));
        assert_eq!(count(ConversionMode::Both), (1, 2));

        let both = discover_work(&paths(d), false, ConversionMode::Both);
        assert_eq!(both[0].kind, SourceKind::Embedded);
    }

    #[test]
    fn discover_work_deduplicates_overlapping_folders() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        touch(&d.join("sub").join("x.srt"));
        let both_roots = vec![
            d.to_string_lossy().into_owned(),
            d.join("sub").to_string_lossy().into_owned(),
        ];
        let items = discover_work(&both_roots, true, ConversionMode::Loose);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].root, both_roots[0]);
    }

    #[test]
    fn skip_policy_skips_existing_and_reserved_names() {
        let dir = tempfile::tempdir().unwrap();
        let existing = dir.path().join("a.ass");
        touch(&existing);
        let r = CollisionResolver::new(CollisionPolicy::Skip);
        assert_eq!(r.resolve(&existing), Resolution::Skip);

        let fresh = dir.path().join("b.ass");
        assert_eq!(r.resolve(&fresh), Resolution::Write(fresh.clone()));
        assert_eq!(r.resolve(&fresh), Resolution::Skip);
    }

    #[test]
    fn overwrite_policy_replaces_preexisting_but_not_this_runs_output() {
        let dir = tempfile::tempdir().unwrap();
        let existing = dir.path().join("a.ass");
        touch(&existing);
        let r = CollisionResolver::new(CollisionPolicy::Overwrite);
        assert_eq!(r.resolve(&existing), Resolution::Write(existing.clone()));
        // A second output with the same name in the same run must not destroy the first.
        assert_eq!(
            r.resolve(&existing),
            Resolution::Write(dir.path().join("a (2).ass"))
        );
    }

    #[test]
    fn keep_both_picks_the_next_free_suffix() {
        let dir = tempfile::tempdir().unwrap();
        let existing = dir.path().join("a.en.ass");
        touch(&existing);
        touch(&dir.path().join("a.en (2).ass"));
        let r = CollisionResolver::new(CollisionPolicy::KeepBoth);
        assert_eq!(
            r.resolve(&existing),
            Resolution::Write(dir.path().join("a.en (3).ass"))
        );
        let fresh = dir.path().join("z.ass");
        assert_eq!(r.resolve(&fresh), Resolution::Write(fresh.clone()));
    }

    #[test]
    fn concurrent_keep_both_never_hands_out_the_same_path() {
        let dir = tempfile::tempdir().unwrap();
        let existing = dir.path().join("a.ass");
        touch(&existing);
        let r = Arc::new(CollisionResolver::new(CollisionPolicy::KeepBoth));

        let handles: Vec<_> = (0..16)
            .map(|_| {
                let r = r.clone();
                let p = existing.clone();
                std::thread::spawn(move || r.resolve(&p))
            })
            .collect();
        let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
        let unique: HashSet<_> = results.iter().cloned().collect();
        assert_eq!(unique.len(), 16);
        assert!(!results.contains(&Resolution::Write(existing)));
    }
}
