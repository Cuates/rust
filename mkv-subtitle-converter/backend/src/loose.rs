//! Conversion of a loose `.srt` file to a same-named `.ass`, with guarded source deletion.
//!
//! Pure filesystem logic with no Tauri types, so it is testable on every platform.

use std::path::{Path, PathBuf};

use tokio_util::sync::CancellationToken;

use crate::subtitle::{ConversionReport, TMP_DIR_NAME, new_part_path, write_ass_atomic_with_part};
use crate::work::{CollisionResolver, Resolution};

/// What happened to the source `.srt` after a conversion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceFate {
    /// Deletion was not requested.
    Kept,
    /// Deletion was requested but a safety check failed, so the source was kept.
    KeptUnsafe(&'static str),
    /// The source was permanently deleted.
    Deleted,
    /// Deletion was requested and allowed, but the OS refused. The conversion still succeeded.
    DeleteFailed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LooseOutcome {
    Converted {
        output: PathBuf,
        language: String,
        report: ConversionReport,
        source: SourceFate,
        /// The output replaced a file that existed before this conversion (Overwrite policy).
        replaced_existing: bool,
    },
    /// The output already exists and the Skip policy left it alone.
    ExistingSkipped,
    /// The file contained no usable cue. Nothing was written and the source is untouched.
    NoCues { report: ConversionReport },
}

/// Language tag of `movie.en.srt` (`en`). Only a trailing 2 or 3 letter tag after another
/// name part counts; anything else is `und`.
pub fn language_from_filename(path: &Path) -> String {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    if let Some((_, tag)) = stem.rsplit_once('.')
        && (2..=3).contains(&tag.len())
        && tag.chars().all(|c| c.is_ascii_alphabetic())
    {
        return tag.to_ascii_lowercase();
    }
    "und".to_string()
}

/// The output path for a loose SRT: the same name with an `.ass` extension.
pub fn output_path_for(src: &Path) -> PathBuf {
    src.with_extension("ass")
}

/// True when `path` is an ASS file whose Dialogue lines match the expected cue count.
fn output_is_verified(path: &Path, expected_cues: usize) -> bool {
    match std::fs::read_to_string(path) {
        Ok(text) => {
            expected_cues > 0
                && text.lines().filter(|l| l.starts_with("Dialogue:")).count() == expected_cues
        }
        Err(_) => false,
    }
}

/// True when the file is marked read-only; the user protected it, so it is never deleted.
fn is_read_only(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.permissions().readonly())
}

/// Converts one loose SRT.
///
/// The source is permanently deleted only when `delete_source` is set and all of these hold:
/// the `.ass` was written and renamed, it was read back with exactly the expected number of
/// cues, no cue was dropped, the encoding was not guessed, and the run was not cancelled.
///
/// `on_part` is called with the temporary file path before anything is written, so the caller can
/// track it for cleanup on cancellation.
pub fn convert_loose_srt(
    src: &Path,
    resolver: &CollisionResolver,
    delete_source: bool,
    cancel: &CancellationToken,
    on_part: &dyn Fn(&Path),
) -> std::io::Result<LooseOutcome> {
    if cancel.is_cancelled() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::Interrupted,
            "conversion cancelled",
        ));
    }

    let desired = output_path_for(src);
    let output = match resolver.resolve(&desired) {
        Resolution::Skip => return Ok(LooseOutcome::ExistingSkipped),
        Resolution::Write(p) => p,
    };

    let replaced_existing = output.exists();
    let folder = src.parent().unwrap_or_else(|| Path::new("."));
    let part = new_part_path(&folder.join(TMP_DIR_NAME), &output);
    on_part(&part);

    let report = write_ass_atomic_with_part(src, &output, &part, Some(cancel))?;
    if report.cue_count == 0 {
        return Ok(LooseOutcome::NoCues { report });
    }

    let source = if !delete_source {
        SourceFate::Kept
    } else if report.encoding_guessed {
        SourceFate::KeptUnsafe("encoding was guessed")
    } else if report.dropped_cues > 0 {
        SourceFate::KeptUnsafe("some cues could not be converted")
    } else if report.lossy_cues > 0 {
        SourceFate::KeptUnsafe("some formatting could not be carried over")
    } else if is_read_only(src) {
        SourceFate::KeptUnsafe("source file is read-only")
    } else if cancel.is_cancelled() {
        SourceFate::KeptUnsafe("run was cancelled")
    } else if !output_is_verified(&output, report.cue_count) {
        SourceFate::KeptUnsafe("output could not be verified")
    } else {
        match std::fs::remove_file(src) {
            Ok(()) => SourceFate::Deleted,
            Err(e) => SourceFate::DeleteFailed(e.to_string()),
        }
    };

    Ok(LooseOutcome::Converted {
        language: language_from_filename(src),
        output,
        report,
        source,
        replaced_existing,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::CollisionPolicy;

    const GOOD: &str =
        "1\n00:00:01,000 --> 00:00:02,000\nHello\n\n2\n00:00:03,000 --> 00:00:04,000\nWorld\n";

    fn run(src: &Path, policy: CollisionPolicy, delete: bool) -> std::io::Result<LooseOutcome> {
        convert_loose_srt(
            src,
            &CollisionResolver::new(policy),
            delete,
            &CancellationToken::new(),
            &|_| {},
        )
    }

    fn write(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
        let p = dir.join(name);
        std::fs::write(&p, bytes).unwrap();
        p
    }

    #[test]
    fn language_tags() {
        let l = |n: &str| language_from_filename(Path::new(n));
        assert_eq!(l("movie.en.srt"), "en");
        assert_eq!(l("movie.SPA.srt"), "spa");
        assert_eq!(l("movie.srt"), "und");
        assert_eq!(l("movie.2020.srt"), "und");
        assert_eq!(l("movie.forced.srt"), "und");
        assert_eq!(l("en.srt"), "und");
    }

    #[test]
    fn converts_and_keeps_source_by_default() {
        let dir = tempfile::tempdir().unwrap();
        let src = write(dir.path(), "movie.en.srt", GOOD.as_bytes());
        let out = run(&src, CollisionPolicy::Skip, false).unwrap();
        match out {
            LooseOutcome::Converted {
                output,
                language,
                source,
                report,
                replaced_existing,
            } => {
                assert!(!replaced_existing);
                assert_eq!(output, dir.path().join("movie.en.ass"));
                assert_eq!(language, "en");
                assert_eq!(source, SourceFate::Kept);
                assert_eq!(report.cue_count, 2);
            }
            other => panic!("unexpected {other:?}"),
        }
        assert!(src.exists());
        assert!(dir.path().join("movie.en.ass").exists());
    }

    #[test]
    fn deletes_source_only_after_a_verified_lossless_conversion() {
        let dir = tempfile::tempdir().unwrap();
        let src = write(dir.path(), "movie.srt", GOOD.as_bytes());
        let out = run(&src, CollisionPolicy::Skip, true).unwrap();
        assert!(matches!(
            out,
            LooseOutcome::Converted {
                source: SourceFate::Deleted,
                ..
            }
        ));
        assert!(!src.exists());
        let ass = std::fs::read_to_string(dir.path().join("movie.ass")).unwrap();
        assert_eq!(ass.matches("Dialogue:").count(), 2);
    }

    #[test]
    fn keeps_source_when_encoding_was_guessed() {
        let dir = tempfile::tempdir().unwrap();
        let mut bytes = b"1\n00:00:01,000 --> 00:00:02,000\ncaf".to_vec();
        bytes.push(0xE9);
        let src = write(dir.path(), "a.srt", &bytes);
        let out = run(&src, CollisionPolicy::Skip, true).unwrap();
        assert!(matches!(
            out,
            LooseOutcome::Converted {
                source: SourceFate::KeptUnsafe(_),
                ..
            }
        ));
        assert!(src.exists());
        assert!(dir.path().join("a.ass").exists());
    }

    #[test]
    fn keeps_source_when_a_cue_was_dropped() {
        let dir = tempfile::tempdir().unwrap();
        let srt = format!("{GOOD}\n3\n99:99:99,000 --> 00:00:06,000\nBroken\n");
        let src = write(dir.path(), "a.srt", srt.as_bytes());
        let out = run(&src, CollisionPolicy::Skip, true).unwrap();
        assert!(matches!(
            out,
            LooseOutcome::Converted {
                source: SourceFate::KeptUnsafe(_),
                ..
            }
        ));
        assert!(src.exists());
    }

    #[test]
    fn keeps_source_when_formatting_would_be_lost() {
        let cases = [
            "1\n00:00:01,000 --> 00:00:02,000\n<font color=\"red\">Hi</font>\n",
            "1\n00:00:01,000 --> 00:00:02,000 X1:0 X2:9\nHi\n",
            "1\n00:00:01,000 --> 00:00:02,000\nPath C:\\New\\Notes\n",
        ];
        for (i, text) in cases.iter().enumerate() {
            let dir = tempfile::tempdir().unwrap();
            let src = write(dir.path(), &format!("c{i}.srt"), text.as_bytes());
            let out = run(&src, CollisionPolicy::Skip, true).unwrap();
            assert!(
                matches!(
                    out,
                    LooseOutcome::Converted {
                        source: SourceFate::KeptUnsafe(_),
                        ..
                    }
                ),
                "case {i}: {out:?}"
            );
            assert!(src.exists(), "case {i}");
        }
    }

    #[test]
    fn keeps_a_read_only_source() {
        let dir = tempfile::tempdir().unwrap();
        let src = write(dir.path(), "ro.srt", GOOD.as_bytes());
        let mut perms = std::fs::metadata(&src).unwrap().permissions();
        perms.set_readonly(true);
        std::fs::set_permissions(&src, perms.clone()).unwrap();
        let out = run(&src, CollisionPolicy::Skip, true).unwrap();
        assert!(matches!(
            out,
            LooseOutcome::Converted {
                source: SourceFate::KeptUnsafe(_),
                ..
            }
        ));
        assert!(src.exists());
        #[allow(clippy::permissions_set_readonly_false)]
        perms.set_readonly(false);
        std::fs::set_permissions(&src, perms).unwrap();
    }

    #[test]
    fn zero_cues_writes_nothing_and_keeps_source() {
        let dir = tempfile::tempdir().unwrap();
        let src = write(dir.path(), "a.srt", b"hello, not a subtitle");
        let out = run(&src, CollisionPolicy::Skip, true).unwrap();
        assert!(matches!(out, LooseOutcome::NoCues { .. }));
        assert!(src.exists());
        assert!(!dir.path().join("a.ass").exists());
    }

    #[test]
    fn skip_policy_leaves_existing_output_and_source_alone() {
        let dir = tempfile::tempdir().unwrap();
        let src = write(dir.path(), "a.srt", GOOD.as_bytes());
        let existing = write(dir.path(), "a.ass", b"mine");
        let out = run(&src, CollisionPolicy::Skip, true).unwrap();
        assert_eq!(out, LooseOutcome::ExistingSkipped);
        assert!(src.exists());
        assert_eq!(std::fs::read(&existing).unwrap(), b"mine");
    }

    #[test]
    fn overwrite_policy_replaces_existing_output() {
        let dir = tempfile::tempdir().unwrap();
        let src = write(dir.path(), "a.srt", GOOD.as_bytes());
        write(dir.path(), "a.ass", b"old");
        let out = run(&src, CollisionPolicy::Overwrite, false).unwrap();
        assert!(matches!(
            out,
            LooseOutcome::Converted {
                replaced_existing: true,
                ..
            }
        ));
        assert!(
            std::fs::read_to_string(dir.path().join("a.ass"))
                .unwrap()
                .contains("Hello")
        );
    }

    #[test]
    fn keep_both_policy_writes_a_suffixed_name_and_deletes_the_source() {
        let dir = tempfile::tempdir().unwrap();
        let src = write(dir.path(), "a.srt", GOOD.as_bytes());
        write(dir.path(), "a.ass", b"old");
        let out = run(&src, CollisionPolicy::KeepBoth, true).unwrap();
        match out {
            LooseOutcome::Converted {
                output,
                source,
                replaced_existing,
                ..
            } => {
                assert!(!replaced_existing);
                assert_eq!(output, dir.path().join("a (2).ass"));
                assert_eq!(source, SourceFate::Deleted);
            }
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(std::fs::read(dir.path().join("a.ass")).unwrap(), b"old");
        assert!(!src.exists());
    }

    #[test]
    fn cancelled_run_touches_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let src = write(dir.path(), "a.srt", GOOD.as_bytes());
        let token = CancellationToken::new();
        token.cancel();
        let err = convert_loose_srt(
            &src,
            &CollisionResolver::new(CollisionPolicy::Skip),
            true,
            &token,
            &|_| {},
        )
        .unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::Interrupted);
        assert!(src.exists());
        assert!(!dir.path().join("a.ass").exists());
    }

    #[test]
    fn part_path_is_reported_inside_the_tmp_dir_and_removed() {
        let dir = tempfile::tempdir().unwrap();
        let src = write(dir.path(), "a.srt", GOOD.as_bytes());
        let seen = std::sync::Mutex::new(Vec::new());
        convert_loose_srt(
            &src,
            &CollisionResolver::new(CollisionPolicy::Skip),
            false,
            &CancellationToken::new(),
            &|p| seen.lock().unwrap().push(p.to_path_buf()),
        )
        .unwrap();
        let seen = seen.into_inner().unwrap();
        assert_eq!(seen.len(), 1);
        assert!(seen[0].starts_with(dir.path().join(TMP_DIR_NAME)));
        assert!(!seen[0].exists());
    }
}
