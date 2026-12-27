mod search;

use search::{Metadata, SearchError, SearchRequest, SEARCH_PROGRESS_EVENT};
use serde::Serialize;
use std::path::PathBuf;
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
}

/// Marks a search as running until it is dropped.
struct ActiveSearch<'a> {
    state: &'a SearchState,
    cancel: Arc<AtomicBool>,
}

const NO_SAVED_FILE: &str = "No file has been saved yet.";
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

    let dialog = app
        .dialog()
        .file()
        .set_parent(&window)
        .set_title("Select Save Destination")
        .add_filter("JSON", &["json"])
        .set_file_name(default_name);
    let chosen = spawn_blocking(move || dialog.blocking_save_file())
        .await
        .map_err(|e| SearchError::Internal(e.to_string()))?
        .map(|path| {
            path.into_path()
                .map_err(|e| SearchError::Internal(e.to_string()))
        })
        .transpose()?;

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
    let save_path = lock(&state.save_path)
        .take()
        .ok_or(SearchError::NoDestination)?;
    let request = SearchRequest::new(root_dir, file_types, exclude_patterns)?;
    let cancel = active.cancel.clone();

    let saved_to = save_path.clone();

    // Walking the disk blocks, so keep it off the async runtime's threads.
    let summary = spawn_blocking(move || {
        let output = search::run(request, &cancel, |progress| {
            let _ = window.emit(SEARCH_PROGRESS_EVENT, progress);
        })?;
        // Stop pressed after the scan finished still has to win over writing the file.
        if cancel.load(Ordering::SeqCst) {
            return Err(SearchError::Cancelled);
        }
        search::save(&save_path, &output)?;
        Ok(SearchSummary {
            skipped_count: output.skipped_paths.len(),
            metadata: output.metadata,
        })
    })
    .await
    .map_err(|e| SearchError::Internal(e.to_string()))??;

    *lock(&state.last_saved) = Some(saved_to);
    Ok(summary)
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
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            choose_save_path,
            search_files,
            cancel_search,
            reveal_saved_file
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
    fn a_running_search_blocks_the_save_dialog_and_a_second_search() {
        let state = SearchState::default();
        let active = ActiveSearch::begin(&state).unwrap();
        assert_eq!(state.ensure_idle().unwrap_err(), SearchError::Busy);
        assert_eq!(ActiveSearch::begin(&state).err(), Some(SearchError::Busy));
        drop(active);
        assert!(state.ensure_idle().is_ok());
    }
}
