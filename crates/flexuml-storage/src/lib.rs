//! Driven adapter: local filesystem implementation of [`DocumentStore`].
//!
//! The application only sees opaque `location` strings; this adapter is the
//! only place that knows about paths and `std::fs`.

use std::fs;
use std::path::Path;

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
            .map_err(|error| AppError::Storage(format!("impossibile leggere `{location}`: {error}")))
    }

    fn write(&self, location: &str, contents: &str) -> Result<(), AppError> {
        let path = Path::new(location);
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() && !parent.exists() {
                fs::create_dir_all(parent).map_err(|error| {
                    AppError::Storage(format!(
                        "impossibile creare la cartella `{}`: {error}",
                        parent.display()
                    ))
                })?;
            }
        }
        fs::write(path, contents)
            .map_err(|error| AppError::Storage(format!("impossibile scrivere `{location}`: {error}")))
    }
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
        store.write(&location, "contenuto").unwrap();
        assert_eq!(store.read(&location).unwrap(), "contenuto");
        let _ = fs::remove_dir_all(&dir);
    }
}
