use crate::error::AppError;
use rusqlite::Connection;
use tauri::Manager;

/// Initialize (or open) the SQLite history database stored in the app data directory.
/// Creates the `processed_files` table if it does not exist.
pub fn init_db<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
) -> std::result::Result<Connection, AppError> {
    let app_dir = app.path().app_data_dir().map_err(|e| AppError::Process {
        message: format!("Failed to resolve app data directory: {}", e),
    })?;

    if !app_dir.exists() {
        std::fs::create_dir_all(&app_dir).map_err(AppError::Io)?;
    }

    open_history_db(&app_dir.join("history.db"))
}

/// Opens the history database at `db_path`, creating or migrating it as needed.
fn open_history_db(db_path: &std::path::Path) -> std::result::Result<Connection, AppError> {
    try_open_history_db(db_path).map_err(|e| AppError::Process {
        message: format!("Failed to open history database: {}", e),
    })
}

/// True when SQLite reports that the file is not a database or is corrupt. Any other failure
/// (locked, I/O error, permissions) says nothing about the file and must not set it aside.
fn is_damaged(error: &rusqlite::Error) -> bool {
    matches!(
        error.sqlite_error_code(),
        Some(rusqlite::ErrorCode::NotADatabase | rusqlite::ErrorCode::DatabaseCorrupt)
    )
}

fn try_open_history_db(db_path: &std::path::Path) -> rusqlite::Result<Connection> {
    let conn = Connection::open(db_path)?;

    // Enable WAL mode for better concurrent read performance.
    conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;")?;

    // Schema migration: version 0 → 1.
    let version: u32 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap_or(0);

    if version < 1 {
        conn.execute(
            "CREATE TABLE IF NOT EXISTS processed_files (
                file_path          TEXT PRIMARY KEY,
                original_size      INTEGER NOT NULL,
                modified_timestamp INTEGER NOT NULL
            )",
            [],
        )?;

        conn.execute_batch("PRAGMA user_version = 1;")?;
    }

    Ok(conn)
}

/// Opens the history database. A database that cannot be opened (damaged or not a database) is
/// renamed to `history.db.damaged-<unix time>` together with its `-wal` and `-shm` files and a
/// fresh one is created. Returns the connection and a message for the user when that happened.
pub fn init_db_recovering<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
) -> std::result::Result<(Connection, Option<String>), AppError> {
    let app_dir = app.path().app_data_dir().map_err(|e| AppError::Process {
        message: format!("Failed to resolve app data directory: {}", e),
    })?;
    std::fs::create_dir_all(&app_dir).map_err(AppError::Io)?;
    open_or_recover(&app_dir.join("history.db"))
}

fn open_or_recover(
    db_path: &std::path::Path,
) -> std::result::Result<(Connection, Option<String>), AppError> {
    let first_error = match try_open_history_db(db_path) {
        Ok(conn) => return Ok((conn, None)),
        Err(e) if is_damaged(&e) => e,
        Err(e) => {
            return Err(AppError::Process {
                message: format!("Failed to open history database: {e}"),
            });
        }
    };

    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let name = db_path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "history.db".to_string());
    let backup_name = format!("{name}.damaged-{stamp}");
    for suffix in ["", "-wal", "-shm"] {
        let from = db_path.with_file_name(format!("{name}{suffix}"));
        if from.exists() {
            let to = db_path.with_file_name(format!("{backup_name}{suffix}"));
            std::fs::rename(&from, &to).map_err(AppError::Io)?;
        }
    }

    let conn = open_history_db(db_path).map_err(|e| AppError::Process {
        message: format!("{first_error}; a new history database could not be created: {e}"),
    })?;
    Ok((
        conn,
        Some(format!(
            "The processing history was damaged and has been reset. The old file was kept as {backup_name}."
        )),
    ))
}

/// Returns `true` if the file at `path` with the given `size` and `modified` timestamp
/// has been previously recorded as successfully processed.
pub fn is_file_processed(
    db: &Connection,
    path: &str,
    size: u64,
    modified: u64,
) -> std::result::Result<bool, AppError> {
    let mut stmt = db
        .prepare(
            "SELECT original_size, modified_timestamp FROM processed_files WHERE file_path = ?1",
        )
        .map_err(|e| AppError::Process {
            message: format!("DB prepare error: {}", e),
        })?;

    let mut rows = stmt.query([path]).map_err(|e| AppError::Process {
        message: format!("DB query error: {}", e),
    })?;

    if let Some(row) = rows.next().map_err(|e| AppError::Process {
        message: format!("DB row error: {}", e),
    })? {
        let saved_size = row.get::<_, i64>(0).unwrap_or(0) as u64;
        let saved_modified = row.get::<_, i64>(1).unwrap_or(0) as u64;
        if saved_size == size && saved_modified == modified {
            return Ok(true);
        }
    }

    Ok(false)
}

/// Records a file as successfully processed so it can be skipped on future runs.
pub fn mark_file_processed(
    db: &Connection,
    path: &str,
    size: u64,
    modified: u64,
) -> std::result::Result<(), AppError> {
    db.execute(
        "INSERT OR REPLACE INTO processed_files \
         (file_path, original_size, modified_timestamp) VALUES (?1, ?2, ?3)",
        rusqlite::params![path, size as i64, modified as i64],
    )
    .map_err(|e| AppError::Process {
        message: format!("DB insert error: {}", e),
    })?;
    Ok(())
}

/// Loads all history records into an in-memory HashSet for fast lookups.
pub fn load_cache(
    db: &Connection,
) -> std::result::Result<std::collections::HashSet<(String, u64, u64)>, AppError> {
    let mut stmt = db
        .prepare("SELECT file_path, original_size, modified_timestamp FROM processed_files")
        .map_err(|e| AppError::Process {
            message: format!("DB prepare error: {}", e),
        })?;

    let mut rows = stmt.query([]).map_err(|e| AppError::Process {
        message: format!("DB query error: {}", e),
    })?;

    let mut cache = std::collections::HashSet::new();
    while let Some(row) = rows.next().map_err(|e| AppError::Process {
        message: format!("DB row error: {}", e),
    })? {
        let path: String = row.get(0).unwrap_or_default();
        let size = row.get::<_, i64>(1).unwrap_or(0) as u64;
        let modified = row.get::<_, i64>(2).unwrap_or(0) as u64;
        cache.insert((path, size, modified));
    }

    Ok(cache)
}

/// Inserts a batch of new records into the history database.
pub fn flush_cache(
    db: &mut Connection,
    new_records: &std::collections::HashSet<(String, u64, u64)>,
) -> std::result::Result<(), AppError> {
    let tx = db.transaction().map_err(|e| AppError::Process {
        message: format!("DB transaction error: {}", e),
    })?;
    {
        let mut stmt = tx
            .prepare("INSERT OR REPLACE INTO processed_files (file_path, original_size, modified_timestamp) VALUES (?1, ?2, ?3)")
            .map_err(|e| AppError::Process { message: format!("DB prepare error: {}", e) })?;
        for (path, size, modified) in new_records {
            stmt.execute(rusqlite::params![path, *size as i64, *modified as i64])
                .map_err(|e| AppError::Process {
                    message: format!("DB insert error: {}", e),
                })?;
        }
    }
    tx.commit().map_err(|e| AppError::Process {
        message: format!("DB commit error: {}", e),
    })?;
    Ok(())
}

/// Returns the total number of processed file records in the database.
pub fn get_history_count(db: &Connection) -> std::result::Result<usize, AppError> {
    let count: i64 = db
        .query_row("SELECT COUNT(*) FROM processed_files", [], |row| row.get(0))
        .unwrap_or(0);
    Ok(count as usize)
}

/// Removes all history entries, forcing every file to be re-processed on the next run.
pub fn clear_history(db: &Connection) -> std::result::Result<(), AppError> {
    db.execute("DELETE FROM processed_files", [])
        .map_err(|e| AppError::Process {
            message: format!("DB clear error: {}", e),
        })?;
    Ok(())
}

// -----------------------------------------------------------------------------
// Tests
// -----------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn setup_in_memory_db() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute(
            "CREATE TABLE IF NOT EXISTS processed_files (
                file_path TEXT PRIMARY KEY,
                original_size INTEGER NOT NULL,
                modified_timestamp INTEGER NOT NULL
            )",
            [],
        )
        .unwrap();
        conn
    }

    #[test]
    fn damaged_database_is_set_aside_and_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("history.db");
        std::fs::write(&db_path, vec![7u8; 200]).unwrap();

        let (conn, notice) = open_or_recover(&db_path).unwrap();
        assert!(notice.unwrap().contains("history.db.damaged-"));
        assert_eq!(get_history_count(&conn).unwrap(), 0);
        drop(conn);

        let kept = std::fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().contains(".damaged-"))
            .count();
        assert_eq!(kept, 1);
    }

    #[test]
    fn unopenable_database_is_not_treated_as_damaged() {
        let dir = tempfile::tempdir().unwrap();
        // A folder where the file should be: SQLite cannot open it, but it is not a damaged database.
        let db_path = dir.path().join("history.db");
        std::fs::create_dir(&db_path).unwrap();

        assert!(open_or_recover(&db_path).is_err());
        assert!(db_path.is_dir());
        let kept = std::fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().contains(".damaged-"))
            .count();
        assert_eq!(kept, 0);
    }

    #[test]
    fn healthy_database_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("history.db");
        drop(open_history_db(&db_path).unwrap());
        let (_conn, notice) = open_or_recover(&db_path).unwrap();
        assert!(notice.is_none());
    }

    #[test]
    fn test_mark_and_check_processed() {
        let db = setup_in_memory_db();
        let path = "/test/video.mkv";
        let size = 1024_u64;
        let modified = 123_456_789_u64;

        assert!(!is_file_processed(&db, path, size, modified).unwrap());
        mark_file_processed(&db, path, size, modified).unwrap();
        assert!(is_file_processed(&db, path, size, modified).unwrap());
    }

    #[test]
    fn test_size_mismatch_not_processed() {
        let db = setup_in_memory_db();
        mark_file_processed(&db, "/test/video.mkv", 1024, 100).unwrap();
        // Different size → file has changed → not considered processed.
        assert!(!is_file_processed(&db, "/test/video.mkv", 2048, 100).unwrap());
    }

    #[test]
    fn test_clear_history() {
        let db = setup_in_memory_db();
        mark_file_processed(&db, "/test/video.mkv", 1024, 100).unwrap();
        assert!(is_file_processed(&db, "/test/video.mkv", 1024, 100).unwrap());

        clear_history(&db).unwrap();
        assert!(!is_file_processed(&db, "/test/video.mkv", 1024, 100).unwrap());
    }
}
