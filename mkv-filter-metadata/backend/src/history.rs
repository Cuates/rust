use crate::error::AppError;
use rusqlite::Connection;
use tauri::Manager;

/// Result of opening the history database: the connection plus a message for the user
/// when the previous database was damaged and had to be replaced.
pub struct OpenedHistory {
    pub connection: Connection,
    pub notice: Option<String>,
}

/// File name a damaged history database is renamed to.
const CORRUPT_DB_FILE_NAME: &str = "history.db.corrupt";
const DB_FILE_NAME: &str = "history.db";

pub fn init_db<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
) -> std::result::Result<OpenedHistory, AppError> {
    let app_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| AppError::Process(format!("Failed to get app data dir: {}", e)))?;
    init_db_with_recovery(&app_dir)
}

/// Opens the history database. If it cannot be opened (for example the file is not a
/// database), the damaged file is kept as `history.db.corrupt` and a fresh one is created.
pub fn init_db_with_recovery(
    app_dir: &std::path::Path,
) -> std::result::Result<OpenedHistory, AppError> {
    match init_db_at_path(app_dir) {
        Ok(connection) => Ok(OpenedHistory {
            connection,
            notice: None,
        }),
        Err(first_error) => {
            let db_path = app_dir.join(DB_FILE_NAME);
            if !db_path.exists() {
                return Err(first_error);
            }
            let corrupt_path = app_dir.join(CORRUPT_DB_FILE_NAME);
            let _ = std::fs::remove_file(&corrupt_path);
            std::fs::rename(&db_path, &corrupt_path).map_err(|_| first_error)?;
            // Sidecar files of the old database must not be applied to the new one.
            for suffix in ["-wal", "-shm"] {
                let _ = std::fs::remove_file(app_dir.join(format!("{DB_FILE_NAME}{suffix}")));
            }
            let connection = init_db_at_path(app_dir)?;
            Ok(OpenedHistory {
                connection,
                notice: Some(format!(
                    "The processing history database could not be read. It was kept as {} and a new history was started.",
                    CORRUPT_DB_FILE_NAME
                )),
            })
        }
    }
}

pub fn init_db_at_path(app_dir: &std::path::Path) -> std::result::Result<Connection, AppError> {
    if !app_dir.exists() {
        std::fs::create_dir_all(app_dir).map_err(AppError::Io)?;
    }
    let db_path = app_dir.join(DB_FILE_NAME);

    let conn = Connection::open(&db_path)
        .map_err(|e| AppError::Process(format!("Failed to open database: {}", e)))?;

    conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;")
        .map_err(|e| AppError::Process(format!("Failed to configure WAL mode: {}", e)))?;

    let version: u32 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap_or(0);

    if version < 1 {
        conn.execute(
            "CREATE TABLE IF NOT EXISTS processed_files (
                file_path TEXT PRIMARY KEY,
                original_size INTEGER,
                modified_timestamp INTEGER
            )",
            [],
        )
        .map_err(|e| AppError::Process(format!("Failed to create table: {}", e)))?;

        conn.execute_batch("PRAGMA user_version = 1;")
            .map_err(|e| AppError::Process(format!("Failed to set user_version: {}", e)))?;
    }

    if version < 2 {
        add_output_path_column(&conn)?;
        conn.execute_batch("PRAGMA user_version = 2;")
            .map_err(|e| AppError::Process(format!("Failed to set user_version: {}", e)))?;
    }

    if version < 3 {
        add_options_key_column(&conn)?;
        conn.execute_batch("PRAGMA user_version = 3;")
            .map_err(|e| AppError::Process(format!("Failed to set user_version: {}", e)))?;
    }

    Ok(conn)
}

/// Adds the nullable `options_key` column if it is not there yet. Safe to run repeatedly.
/// Rows saved before the column existed have no key and are treated as matching.
pub fn add_options_key_column(conn: &Connection) -> std::result::Result<(), AppError> {
    let has_column = conn
        .prepare("SELECT options_key FROM processed_files LIMIT 0")
        .is_ok();
    if !has_column {
        conn.execute(
            "ALTER TABLE processed_files ADD COLUMN options_key TEXT",
            [],
        )
        .map_err(|e| AppError::Process(format!("Failed to add options_key column: {}", e)))?;
    }
    Ok(())
}

/// Adds the nullable `output_path` column if it is not there yet. Safe to run repeatedly.
pub fn add_output_path_column(conn: &Connection) -> std::result::Result<(), AppError> {
    let has_column = conn
        .prepare("SELECT output_path FROM processed_files LIMIT 0")
        .is_ok();
    if !has_column {
        conn.execute(
            "ALTER TABLE processed_files ADD COLUMN output_path TEXT",
            [],
        )
        .map_err(|e| AppError::Process(format!("Failed to add output_path column: {}", e)))?;
    }
    Ok(())
}

/// Returns the source file that recorded `output_path` as its output, if any.
pub fn find_source_for_output(
    db: &Connection,
    output_path: &str,
) -> std::result::Result<Option<String>, AppError> {
    let mut stmt = db
        .prepare("SELECT file_path FROM processed_files WHERE output_path = ?1")
        .map_err(|e| AppError::Process(format!("DB prep error: {}", e)))?;
    let mut rows = stmt
        .query([output_path])
        .map_err(|e| AppError::Process(format!("DB query error: {}", e)))?;
    match rows
        .next()
        .map_err(|e| AppError::Process(format!("DB row error: {}", e)))?
    {
        Some(row) => Ok(row.get(0).ok()),
        None => Ok(None),
    }
}

/// A file counts as processed when its size and modified time are unchanged, it was
/// processed with the same settings (`options_key`) and its recorded output still exists.
/// Rows without a recorded key or output path (older history) are accepted as before.
pub fn is_file_processed(
    db: &Connection,
    path: &str,
    size: u64,
    modified: u64,
    options_key: &str,
) -> std::result::Result<bool, AppError> {
    let mut stmt = db
        .prepare(
            "SELECT original_size, modified_timestamp, options_key, output_path FROM processed_files WHERE file_path = ?1",
        )
        .map_err(|e| AppError::Process(format!("DB prep error: {}", e)))?;

    let mut rows = stmt
        .query([path])
        .map_err(|e| AppError::Process(format!("DB query error: {}", e)))?;

    if let Some(row) = rows
        .next()
        .map_err(|e| AppError::Process(format!("DB row error: {}", e)))?
    {
        let saved_size: u64 = row.get(0).unwrap_or(0);
        let saved_modified: u64 = row.get(1).unwrap_or(0);
        let saved_key: Option<String> = row.get(2).unwrap_or(None);
        let saved_output: Option<String> = row.get(3).unwrap_or(None);

        let same_file = saved_size == size && saved_modified == modified;
        let same_options = saved_key.as_deref().is_none_or(|key| key == options_key);
        let output_present = saved_output
            .as_deref()
            .is_none_or(|out| std::path::Path::new(out).exists());

        return Ok(same_file && same_options && output_present);
    }

    Ok(false)
}

pub fn mark_file_processed(
    db: &Connection,
    path: &str,
    size: u64,
    modified: u64,
    output_path: Option<&str>,
    options_key: &str,
) -> std::result::Result<(), AppError> {
    db.execute(
        "INSERT OR REPLACE INTO processed_files (file_path, original_size, modified_timestamp, output_path, options_key) VALUES (?1, ?2, ?3, ?4, ?5)",
        rusqlite::params![path, size, modified, output_path, options_key],
    ).map_err(|e| AppError::Process(format!("DB insert error: {}", e)))?;
    Ok(())
}

pub fn clear_history(db: &Connection) -> std::result::Result<(), AppError> {
    db.execute("DELETE FROM processed_files", [])
        .map_err(|e| AppError::Process(format!("DB clear error: {}", e)))?;
    Ok(())
}

pub fn get_history_count(db: &Connection) -> std::result::Result<i64, AppError> {
    let count: i64 = db
        .query_row("SELECT COUNT(*) FROM processed_files", [], |row| row.get(0))
        .map_err(|e| AppError::Process(format!("DB count error: {}", e)))?;
    Ok(count)
}

#[cfg(test)]
mod tests {
    const KEY: &str = "remux|eng|mkv";
    use super::*;

    fn setup_in_memory_db() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute(
            "CREATE TABLE IF NOT EXISTS processed_files (
                file_path TEXT PRIMARY KEY,
                original_size INTEGER,
                modified_timestamp INTEGER
            )",
            [],
        )
        .unwrap();
        add_output_path_column(&conn).unwrap();
        add_options_key_column(&conn).unwrap();
        conn
    }

    #[test]
    fn test_mark_and_check_file_processed() {
        let db = setup_in_memory_db();
        let path = "/test/video.mkv";
        let size = 1024;
        let modified = 123456789;

        // Verify not processed initially
        let processed = is_file_processed(&db, path, size, modified, KEY).unwrap();
        assert!(!processed);

        // Mark as processed
        mark_file_processed(&db, path, size, modified, None, KEY).unwrap();

        // Verify processed
        let processed = is_file_processed(&db, path, size, modified, KEY).unwrap();
        assert!(processed);

        // Verify different size or modified time returns false
        assert!(!is_file_processed(&db, path, size + 1, modified, KEY).unwrap());
        assert!(!is_file_processed(&db, path, size, modified + 1, KEY).unwrap());
    }

    #[test]
    fn changed_options_or_missing_output_are_not_skipped() {
        let db = setup_in_memory_db();
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path().join("a.mkv");
        std::fs::write(&output, b"x").unwrap();
        let out = output.to_string_lossy().into_owned();

        mark_file_processed(&db, "/in/a.mkv", 1, 2, Some(&out), KEY).unwrap();
        assert!(is_file_processed(&db, "/in/a.mkv", 1, 2, KEY).unwrap());

        // Different subtitle languages (or any other option) mean the file must be redone.
        assert!(!is_file_processed(&db, "/in/a.mkv", 1, 2, "remux|fre|mkv").unwrap());

        // A deleted output means the file must be redone.
        std::fs::remove_file(&output).unwrap();
        assert!(!is_file_processed(&db, "/in/a.mkv", 1, 2, KEY).unwrap());
    }

    #[test]
    fn rows_without_a_key_still_match() {
        let db = setup_in_memory_db();
        db.execute(
            "INSERT INTO processed_files (file_path, original_size, modified_timestamp) VALUES ('/old.mkv', 5, 6)",
            [],
        )
        .unwrap();
        assert!(
            is_file_processed(&db, "/old.mkv", 5, 6, "reencode|eng|mkv|libx265|faster|23").unwrap()
        );
    }

    #[test]
    fn test_clear_history() {
        let db = setup_in_memory_db();
        let path = "/test/video.mkv";
        let size = 1024;
        let modified = 123456789;

        mark_file_processed(&db, path, size, modified, None, KEY).unwrap();
        assert!(is_file_processed(&db, path, size, modified, KEY).unwrap());

        clear_history(&db).unwrap();

        // Verify history is cleared
        assert!(!is_file_processed(&db, path, size, modified, KEY).unwrap());
    }

    #[test]
    fn test_get_history_count() {
        let db = setup_in_memory_db();

        assert_eq!(get_history_count(&db).unwrap(), 0);

        mark_file_processed(&db, "/test/video1.mkv", 1024, 123456789, None, KEY).unwrap();
        assert_eq!(get_history_count(&db).unwrap(), 1);

        mark_file_processed(&db, "/test/video2.mkv", 2048, 123456789, None, KEY).unwrap();
        assert_eq!(get_history_count(&db).unwrap(), 2);

        clear_history(&db).unwrap();
        assert_eq!(get_history_count(&db).unwrap(), 0);
    }

    #[test]
    fn damaged_database_is_replaced_and_kept() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("history.db"), vec![7u8; 4096]).unwrap();

        let opened = init_db_with_recovery(dir.path()).expect("recovery should succeed");

        assert!(opened.notice.is_some());
        assert!(dir.path().join("history.db.corrupt").exists());
        assert_eq!(get_history_count(&opened.connection).unwrap(), 0);
        mark_file_processed(&opened.connection, "/a.mkv", 1, 2, None, "remux|eng|mkv").unwrap();
        assert_eq!(get_history_count(&opened.connection).unwrap(), 1);
    }

    #[test]
    fn healthy_database_opens_without_notice() {
        let dir = tempfile::tempdir().unwrap();
        let opened = init_db_with_recovery(dir.path()).unwrap();
        assert!(opened.notice.is_none());
        assert!(!dir.path().join("history.db.corrupt").exists());
    }

    #[test]
    fn test_init_db_at_path() {
        let temp_dir = std::env::temp_dir().join(format!(
            "mkv_test_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::SystemTime::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let conn = init_db_at_path(&temp_dir).expect("Failed to initialize db at temp path");

        let version: u32 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap_or(0);
        assert_eq!(version, 3);

        // Clean up
        let _ = std::fs::remove_dir_all(temp_dir);
    }

    #[test]
    fn test_output_path_lookup() {
        let db = setup_in_memory_db();
        mark_file_processed(
            &db,
            "/in/a.mp4",
            1,
            1,
            Some("/in/processed_files/a.mkv"),
            KEY,
        )
        .unwrap();
        assert_eq!(
            find_source_for_output(&db, "/in/processed_files/a.mkv").unwrap(),
            Some("/in/a.mp4".to_string())
        );
        assert_eq!(find_source_for_output(&db, "/other.mkv").unwrap(), None);
    }

    #[test]
    fn test_add_output_path_column_is_idempotent_and_keeps_old_rows() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute(
            "CREATE TABLE processed_files (file_path TEXT PRIMARY KEY, original_size INTEGER, modified_timestamp INTEGER)",
            [],
        )
        .unwrap();
        conn.execute("INSERT INTO processed_files VALUES ('/old.mkv', 5, 6)", [])
            .unwrap();
        add_output_path_column(&conn).unwrap();
        add_options_key_column(&conn).unwrap();
        add_output_path_column(&conn).unwrap();
        add_options_key_column(&conn).unwrap();
        assert!(is_file_processed(&conn, "/old.mkv", 5, 6, KEY).unwrap());
        assert_eq!(find_source_for_output(&conn, "/x.mkv").unwrap(), None);
    }
}
