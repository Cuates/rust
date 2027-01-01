mod search;

use search::{Metadata, OutputData, SearchError, SearchRequest, SEARCH_PROGRESS_EVENT};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use tauri::async_runtime::spawn_blocking;
use tauri::{AppHandle, Emitter, State, Window};
use tauri_plugin_dialog::DialogExt;

#[derive(Default)]
pub struct SearchState {
    /// Destination picked in the native save dialog. It is only ever set from Rust,
    /// so the webview cannot choose where `search_files` writes.
    save_path: Mutex<Option<PathBuf>>,
    /// Cancel flag of the running search. Each search gets its own.
    active: Mutex<Option<Arc<AtomicBool>>>,
    /// The last export written. Only this file can be revealed in the file manager, so the
    /// webview never passes a path to reveal.
    last_saved: Mutex<Option<PathBuf>>,
    /// Results of a finished scan whose export could not be written. Kept so the user can
    /// pick another destination without scanning again. Dropped when the next search starts.
    unsaved: Mutex<Option<OutputData>>,
}

/// Marks a search as running until it is dropped.
struct ActiveSearch<'a> {
    state: &'a SearchState,
    cancel: Arc<AtomicBool>,
}

const NO_SAVED_FILE: &str = "No file has been saved yet.";
const NOTHING_TO_SAVE: &str = "There are no scan results waiting to be saved.";
const SAVED_FILE_MISSING: &str = "The saved file or its folder no longer exists.";

impl SearchState {
    /// The last saved export, if it is still there to reveal.
    fn saved_file(&self) -> Result<PathBuf, SearchError> {
        let path = lock(&self.last_saved)
            .clone()
            .ok_or_else(|| SearchError::RevealFailed(NO_SAVED_FILE.into()))?;
        if !path.exists() {
            return Err(SearchError::RevealFailed(SAVED_FILE_MISSING.into()));
        }
        Ok(path)
    }

    /// Writes the export. On success remembers the file for "Open folder". On failure keeps the
    /// results so they can be saved elsewhere without scanning again.
    fn finish_export(
        &self,
        path: &Path,
        result: Result<(), SearchError>,
        output: OutputData,
    ) -> Result<SearchSummary, SearchError> {
        match result {
            Ok(()) => {
                *lock(&self.last_saved) = Some(path.to_path_buf());
                Ok(SearchSummary::of(&output))
            }
            Err(error) => {
                *lock(&self.unsaved) = Some(output);
                Err(error)
            }
        }
    }

    /// Fails while a search is running, so a second save dialog cannot be opened.
    fn ensure_idle(&self) -> Result<(), SearchError> {
        if lock(&self.active).is_some() {
            return Err(SearchError::Busy);
        }
        Ok(())
    }
}

impl<'a> ActiveSearch<'a> {
    fn begin(state: &'a SearchState) -> Result<Self, SearchError> {
        let mut active = lock(&state.active);
        if active.is_some() {
            return Err(SearchError::Busy);
        }
        let cancel = Arc::new(AtomicBool::new(false));
        *active = Some(cancel.clone());
        Ok(Self { state, cancel })
    }
}

impl Drop for ActiveSearch<'_> {
    fn drop(&mut self) {
        *lock(&self.state.active) = None;
    }
}

/// The export's metadata plus what the UI needs, without the full result tree.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SearchSummary {
    #[serde(flatten)]
    metadata: Metadata,
    skipped_count: usize,
}

/// A retried export: where it was written and the same summary a normal search returns.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SavedExport {
    path: String,
    summary: SearchSummary,
}

impl SearchSummary {
    fn of(output: &OutputData) -> Self {
        Self {
            metadata: output.metadata.clone(),
            skipped_count: output.skipped_paths.len(),
        }
    }
}

/// Opens the native save dialog and returns the chosen path, or `None` if dismissed.
async fn pick_save_path(
    app: &AppHandle,
    window: &Window,
    default_name: String,
) -> Result<Option<PathBuf>, SearchError> {
    let dialog = app
        .dialog()
        .file()
        .set_parent(window)
        .set_title("Select Save Destination")
        .add_filter("JSON", &["json"])
        .set_file_name(default_name);
    spawn_blocking(move || dialog.blocking_save_file())
        .await
        .map_err(|e| SearchError::Internal(e.to_string()))?
        .map(|path| {
            path.into_path()
                .map_err(|e| SearchError::Internal(e.to_string()))
        })
        .transpose()
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[tauri::command]
fn cancel_search(state: State<'_, SearchState>) {
    if let Some(cancel) = lock(&state.active).as_ref() {
        cancel.store(true, Ordering::SeqCst);
    }
}

/// Validates the input, then opens the native save dialog and remembers the chosen
/// path for the next search. Returns the path for display, or `None` if dismissed.
#[tauri::command]
async fn choose_save_path(
    app: AppHandle,
    window: Window,
    state: State<'_, SearchState>,
    root_dir: String,
    file_types: Vec<String>,
    exclude_patterns: Vec<String>,
    default_name: String,
) -> Result<Option<String>, SearchError> {
    state.ensure_idle()?;
    SearchRequest::new(root_dir, file_types, exclude_patterns)?;

    let chosen = pick_save_path(&app, &window, default_name).await?;
    let display = chosen.as_ref().map(|p| p.to_string_lossy().into_owned());
    *lock(&state.save_path) = chosen;
    Ok(display)
}

#[tauri::command]
async fn search_files(
    window: Window,
    state: State<'_, SearchState>,
    root_dir: String,
    file_types: Vec<String>,
    exclude_patterns: Vec<String>,
) -> Result<SearchSummary, SearchError> {
    let active = ActiveSearch::begin(&state)?;
    *lock(&state.unsaved) = None;
    let save_path = lock(&state.save_path)
        .take()
        .ok_or(SearchError::NoDestination)?;
    let request = SearchRequest::new(root_dir, file_types, exclude_patterns)?;
    let cancel = active.cancel.clone();

    // Walking the disk blocks, so keep it off the async runtime's threads.
    let output = spawn_blocking(move || {
        let output = search::run(request, &cancel, |progress| {
            let _ = window.emit(SEARCH_PROGRESS_EVENT, progress);
        })?;
        // Stop pressed after the scan finished still has to win over writing the file.
        if cancel.load(Ordering::SeqCst) {
            return Err(SearchError::Cancelled);
        }
        Ok(output)
    })
    .await
    .map_err(|e| SearchError::Internal(e.to_string()))??;

    let (result, output) = write_export(save_path.clone(), output).await?;
    state.finish_export(&save_path, result, output)
}

/// Writes the export on a worker thread and hands the results back, so a failed write can
/// keep them.
async fn write_export(
    path: PathBuf,
    output: OutputData,
) -> Result<(Result<(), SearchError>, OutputData), SearchError> {
    spawn_blocking(move || (search::save(&path, &output), output))
        .await
        .map_err(|e| SearchError::Internal(e.to_string()))
}

/// Saves the results of the last scan after its first save failed, to a destination the user
/// picks in the native dialog. Returns the chosen path and summary, or `None` if dismissed.
/// On failure the results stay available for another attempt.
#[tauri::command]
async fn save_unsaved_results(
    app: AppHandle,
    window: Window,
    state: State<'_, SearchState>,
    default_name: String,
) -> Result<Option<SavedExport>, SearchError> {
    let _active = ActiveSearch::begin(&state)?;
    if lock(&state.unsaved).is_none() {
        return Err(SearchError::SaveFailed(NOTHING_TO_SAVE.into()));
    }
    let Some(path) = pick_save_path(&app, &window, default_name).await? else {
        return Ok(None);
    };
    let Some(output) = lock(&state.unsaved).take() else {
        return Err(SearchError::SaveFailed(NOTHING_TO_SAVE.into()));
    };

    let (result, output) = write_export(path.clone(), output).await?;
    let summary = state.finish_export(&path, result, output)?;
    Ok(Some(SavedExport {
        path: path.to_string_lossy().into_owned(),
        summary,
    }))
}

/// Shows the last saved export in the system file manager.
#[tauri::command]
fn reveal_saved_file(state: State<'_, SearchState>) -> Result<(), SearchError> {
    let path = state.saved_file()?;
    tauri_plugin_opener::reveal_item_in_dir(&path)
        .map_err(|e| SearchError::RevealFailed(format!("Could not open the folder: {e}")))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(SearchState::default())
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            choose_save_path,
            search_files,
            cancel_search,
            reveal_saved_file,
            save_unsaved_results
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_state_allows_a_save_dialog() {
        assert!(SearchState::default().ensure_idle().is_ok());
    }

    #[test]
    fn only_an_existing_saved_file_can_be_revealed() {
        let state = SearchState::default();
        let none = state.saved_file().unwrap_err();
        assert_eq!(none, SearchError::RevealFailed(NO_SAVED_FILE.into()));

        let dir = std::env::temp_dir().join(format!("ff-reveal-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("export.json");
        std::fs::write(&file, "{}").unwrap();
        *lock(&state.last_saved) = Some(file.clone());
        assert_eq!(state.saved_file().unwrap(), file);

        std::fs::remove_dir_all(&dir).unwrap();
        let gone = state.saved_file().unwrap_err();
        assert_eq!(gone, SearchError::RevealFailed(SAVED_FILE_MISSING.into()));
    }

    #[test]
    fn a_failed_save_keeps_the_results_and_a_later_one_clears_the_path_state() {
        let state = SearchState::default();
        let path = Path::new("export.json");
        let failed = SearchError::SaveFailed("Access is denied.".into());
        let error = state
            .finish_export(path, Err(failed.clone()), OutputData::default())
            .err();
        assert_eq!(error, Some(failed));
        assert!(lock(&state.unsaved).is_some());
        assert!(lock(&state.last_saved).is_none());

        let output = lock(&state.unsaved).take().unwrap();
        let summary = state.finish_export(path, Ok(()), output).unwrap();
        assert_eq!(summary.skipped_count, 0);
        assert_eq!(*lock(&state.last_saved), Some(path.to_path_buf()));
        assert!(lock(&state.unsaved).is_none());
    }

    #[test]
    fn a_running_search_blocks_the_save_dialog_and_a_second_search() {
        let state = SearchState::default();
        let active = ActiveSearch::begin(&state).unwrap();
        assert_eq!(state.ensure_idle().unwrap_err(), SearchError::Busy);
        assert_eq!(ActiveSearch::begin(&state).err(), Some(SearchError::Busy));
        drop(active);
        assert!(state.ensure_idle().is_ok());
    }
}
