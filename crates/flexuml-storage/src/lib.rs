//! Driven adapter: local filesystem implementation of [`DocumentStore`].
//!
//! The application only sees opaque `location` strings; this adapter is the
//! only place that knows about paths and `std::fs`.

mod settings;

pub use settings::{
    AppSettings, ExportPrefs, Profile, SettingsStore, WindowState, SETTINGS_VERSION,
};

use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use flexuml_application::{AppError, DocumentStore};

#[derive(Debug, Default, Clone, Copy)]
pub struct FileDocumentStore;

impl FileDocumentStore {
    pub fn new() -> Self {
        Self
    }
}

impl DocumentStore for FileDocumentStore {
    fn read(&self, location: &str) -> Result<String, AppError> {
        fs::read_to_string(location)
            .map_err(|error| AppError::Storage(format!("cannot read `{location}`: {error}")))
    }

    fn write(&self, location: &str, contents: &str) -> Result<(), AppError> {
        self.write_bytes(location, contents.as_bytes())
    }

    fn write_bytes(&self, location: &str, contents: &[u8]) -> Result<(), AppError> {
        let path = Path::new(location);
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() && !parent.exists() {
                fs::create_dir_all(parent).map_err(|error| {
                    AppError::Storage(format!(
                        "cannot create directory `{}`: {error}",
                        parent.display()
                    ))
                })?;
            }
        }
        // Write to a temporary sibling and rename it into place so that an
        // interrupted write never leaves a truncated document behind.
        let file_name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "document".to_owned());
        // The counter keeps concurrent saves of the same path in this process
        // from sharing one temporary file.
        static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);
        let unique = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let temp = path.with_file_name(format!(".{file_name}.{}.{unique}.tmp", std::process::id()));
        let result = fs::write(&temp, contents).and_then(|()| {
            // The temporary file starts with default permissions; carry over
            // the mode of the file being replaced.
            if let Ok(metadata) = fs::metadata(path) {
                fs::set_permissions(&temp, metadata.permissions())?;
            }
            replace_file(&temp, path)
        });
        if let Err(error) = result {
            let _ = fs::remove_file(&temp);
            return Err(AppError::Storage(format!(
                "cannot write `{location}`: {error}"
            )));
        }
        Ok(())
    }
}

/// Moves `from` over `to`. On Windows a virus scanner or another save can hold
/// one of the files for a moment, so access errors are tried again for a while.
fn replace_file(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut attempts = if cfg!(windows) { 50 } else { 1 };
    loop {
        match fs::rename(from, to) {
            Err(error) if attempts > 1 && is_busy(&error) => {
                attempts -= 1;
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            result => return result,
        }
    }
}

/// Access denied (5) and sharing violation (32) in Windows error codes.
fn is_busy(error: &std::io::Error) -> bool {
    matches!(error.raw_os_error(), Some(5 | 32))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_and_reads_files() {
        let dir = std::env::temp_dir().join(format!("flexuml-storage-test-{}", std::process::id()));
        let path = dir.join("nested").join("doc.md");
        let location = path.to_string_lossy().to_string();
        let store = FileDocumentStore::new();
        store.write(&location, "contents").unwrap();
        assert_eq!(store.read(&location).unwrap(), "contents");
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn overwrite_preserves_file_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let dir =
            std::env::temp_dir().join(format!("flexuml-storage-mode-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("doc.md");
        let location = path.to_string_lossy().to_string();
        let store = FileDocumentStore::new();
        store.write(&location, "first").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
        store.write(&location, "second").unwrap();
        let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o640);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn overwrite_replaces_contents_without_temp_leftovers() {
        let dir = std::env::temp_dir().join(format!(
            "flexuml-storage-atomic-test-{}",
            std::process::id()
        ));
        let path = dir.join("doc.md");
        let location = path.to_string_lossy().to_string();
        let store = FileDocumentStore::new();
        store.write(&location, "first version").unwrap();
        store.write(&location, "second").unwrap();
        assert_eq!(store.read(&location).unwrap(), "second");
        let leftovers: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .filter_map(Result::ok)
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name != "doc.md")
            .collect();
        assert!(leftovers.is_empty(), "unexpected files: {leftovers:?}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn concurrent_saves_of_one_path_leave_one_complete_version() {
        let dir = std::env::temp_dir().join(format!(
            "flexuml-storage-concurrent-test-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("doc.md");
        let location = path.to_string_lossy().to_string();
        let versions: Vec<String> = (0..8)
            .map(|thread| char::from(b'a' + thread).to_string().repeat(64 * 1024))
            .collect();
        std::thread::scope(|scope| {
            for contents in &versions {
                let location = location.clone();
                scope.spawn(move || {
                    let store = FileDocumentStore::new();
                    for _ in 0..40 {
                        store
                            .write(&location, contents)
                            .expect("concurrent save should succeed");
                    }
                });
            }
        });
        let stored = fs::read_to_string(&path).unwrap();
        assert!(
            versions.contains(&stored),
            "file is not one complete version"
        );
        let leftovers: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .filter_map(Result::ok)
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name != "doc.md")
            .collect();
        assert!(leftovers.is_empty(), "unexpected files: {leftovers:?}");
        let _ = fs::remove_dir_all(&dir);
    }
}
