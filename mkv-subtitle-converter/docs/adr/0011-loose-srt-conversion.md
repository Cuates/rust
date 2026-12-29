# 11. Loose SRT Conversion, Conversion Modes and Safe Source Deletion

Date: 2026-12-24

## Status

Accepted

## Context

The app only converted subtitle tracks embedded in `.mkv` files. Many libraries also keep subtitles as separate `.srt` files next to the video, and users wanted those converted to the same `.ass` style. Doing this safely raised four design questions: how the user picks what to convert, what happens when the output already exists, how files are written so a crash or cancel never leaves a half-written subtitle, and when (if ever) the source `.srt` may be removed.

## Decision

### Modes

A run has a **conversion mode**: `embedded` (MKV tracks only, the previous behaviour and the default), `loose` (`.srt` files only) or `both`. The mode, the collision policy and the delete-source flag are sent to `process_mkv_directory` and persisted in the app config. Discovery (`work::discover_work`) returns a typed `WorkItem { path, root, kind }` list. MKVs come first, then loose SRTs, de-duplicated by canonical path, ignoring `.processing_tmp` folders and the app's own `*_extracted.srt` leftovers. A loose-only run never looks up or calls the FFmpeg sidecars.

### One shared engine

Both sources use `subtitle.rs`:

- Input is decoded as UTF-8 (with or without BOM) or UTF-16 (by BOM). Anything else is read as Windows-1252 and **flagged as a guess**.
- Cues are parsed from blank-line separated blocks. Blocks that look like content but cannot be converted (bad timestamps, no text, no timing line) are counted as **dropped**.
- Valid ASS override blocks in the text (`{\an8}`, `{\pos(x,y)}`) are kept so positioning still works; any other brace is escaped. `<i>`, `<b>`, `<u>` and `<br>` become ASS tags or line breaks, other HTML tags are dropped, and a lone `<` is plain text. HTML entities (`&amp;`, `&lt;`, `&nbsp;`, `&#233;`) are decoded once. Zero-width and byte-order-mark characters and control characters are removed, tabs become spaces, and right-to-left marks and joiners are kept.
- Cancellation is checked every 64 cues.
- The result is a `ConversionReport { cue_count, dropped_cues, encoding_guessed }`.

### Atomic writes

`write_ass_atomic` writes `<folder>/.processing_tmp/<stem>.<id>.part`, flushes and syncs it, then renames it onto the final name. A final file is only created from a complete write with at least one cue. The embedded path extracts into the same folder and uses the same writer, so both sources share the guarantee. The temporary path is tracked in `session_output_files` so that a cancel removes it. Finished outputs are never tracked: stopping a run keeps every `.ass` it already wrote. Empty `.processing_tmp` folders are removed at the end of every run, and only when empty. There is no wildcard sweep.

### Collision policy

`CollisionResolver` decides every output name under a lock, so concurrent workers can never choose the same path:

- **Skip** (default): an existing output is left alone and the file is counted as "already exists".
- **Overwrite**: pre-existing outputs are replaced, and the MKV processing history is ignored so previously converted MKVs run again. An output created earlier in the same run is never replaced; the second one gets a numbered name, so `movie.en.srt` and an English track of `movie.mkv` cannot destroy each other.
- **Keep both**: the new file gets the next free numbered name: `a (2).ass`, `a (3).ass` and so on.

### Source deletion

Deleting the source `.srt` is permanent (`fs::remove_file`, no recycle bin). It happens only when the user enabled it, the mode includes loose files, and **all** of these hold:

1. the `.ass` was written and renamed;
2. it was read back and contains exactly the expected number of `Dialogue:` lines (at least one);
3. no cue was dropped;
4. the encoding was not guessed;
5. the run was not cancelled.

Otherwise the source is kept and the reason is logged. A delete failure is a warning and does not fail the conversion. Because finished outputs are kept on cancel, cancelling can never delete both copies. The Start button, the options panel and the log all say when deletion will happen.

### Typed results and counters

`process_mkv_directory` returns a typed `RunSummary` with per-source `SourceCounts`. Every discovered file ends in exactly one bucket, so for each source `found = succeeded + failed + skipped + skipped_existing + no_tracks + not_started`. Per-track progress events carry no folder; only the final event of a file does, so each file is counted once per folder.

## Consequences

### Positive

- Loose SRTs are converted with the same style, safety and cleanup rules as embedded tracks.
- A crash, cancel or full disk can no longer leave a truncated `.ass`.
- Deleting a source is hard to trigger by accident and impossible after a lossy conversion.
- The engine, discovery, collision and deletion logic are pure and tested on every platform.

### Negative

- Deleting a source is permanent by design. Users who want a safety net should keep the toggle off.
- A literal `\N`, `\n` or `\h` in SRT text is still read by ASS as a line break or non-breaking space. SRT has no standard escape for these, and files converted from ASS usually mean them, so they are left alone.
- Windows-1252 is the only fallback encoding. Files in other legacy encodings are converted but their source is never deleted.
