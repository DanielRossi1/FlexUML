//! Shared, persisted user settings (`settings.json` next to `mcp.json`).

use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use flexuml_application::{ExportOptions, ProfileDefaults};
use flexuml_export::{export_options, DecorSwitches};
use flexuml_storage::{AppSettings, SettingsStore, WindowState};

#[derive(Default)]
pub struct SettingsState {
    store: Mutex<Option<SettingsStore>>,
    current: Mutex<AppSettings>,
}

impl SettingsState {
    /// Loads the file (defaults when missing or corrupt) and remembers its path.
    pub fn configure(&self, path: PathBuf) {
        let store = SettingsStore::new(path);
        *self.current.lock().unwrap_or_else(PoisonError::into_inner) = store.load();
        *self.store.lock().unwrap_or_else(PoisonError::into_inner) = Some(store);
    }

    pub fn get(&self) -> AppSettings {
        self.current
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Replaces the settings with what the UI sent; the window geometry is
    /// owned by the shell and is kept.
    pub fn save_from_ui(&self, incoming: AppSettings) -> Result<AppSettings, String> {
        self.update(|current| {
            AppSettings {
                window: current.window.clone(),
                ..incoming
            }
            .sanitized()
        })
    }

    pub fn save_window(&self, window: WindowState) -> Result<(), String> {
        self.update(|current| AppSettings {
            window,
            ..current.clone()
        })
        .map(|_| ())
    }

    /// Computes the new settings from the current ones and stores them. The
    /// current-settings lock is held across the whole read-modify-persist, so
    /// concurrent updates cannot overwrite each other.
    fn update(
        &self,
        change: impl FnOnce(&AppSettings) -> AppSettings,
    ) -> Result<AppSettings, String> {
        let mut current = self.current.lock().unwrap_or_else(PoisonError::into_inner);
        let settings = change(&current);
        *current = settings.clone();
        let store = self.store.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(store) = store.as_ref() {
            store.save(&settings).map_err(|error| error.to_string())?;
        }
        Ok(settings)
    }

    pub fn profile_defaults(&self) -> ProfileDefaults {
        let profile = self.get().profile;
        ProfileDefaults {
            author: profile.author,
            organization: profile.organization,
            project: profile.project,
        }
    }

    /// Export options with the saved profile as fallback for empty fields.
    pub fn export_options(
        &self,
        source_path: Option<&str>,
        switches: DecorSwitches,
    ) -> ExportOptions {
        export_options(source_path, self.profile_defaults(), switches)
    }
}

/// Writes a file of own blocks to the path chosen in the save dialog. Only a
/// block file with the `.json` extension is written.
#[tauri::command]
pub fn save_blocks_file(path: String, contents: String) -> Result<(), String> {
    let path = PathBuf::from(path);
    let is_json = path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("json"));
    let format = serde_json::from_str::<serde_json::Value>(&contents)
        .ok()
        .and_then(|value| value.get("format")?.as_str().map(str::to_owned));
    if !is_json || format.as_deref() != Some("flexuml-blocks") {
        return Err("only a block file with the .json extension can be written".into());
    }
    std::fs::write(path, contents).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_blocks_survive_a_reload() {
        let dir =
            std::env::temp_dir().join(format!("flexuml-desktop-blocks-{}", std::process::id()));
        let state = SettingsState::default();
        state.configure(dir.join("settings.json"));
        let incoming = AppSettings::from_json(r#"{"blocks":[{"label":"Mine"},7]}"#);
        state.save_from_ui(incoming).unwrap();
        let again = SettingsState::default();
        again.configure(dir.join("settings.json"));
        assert_eq!(again.get().blocks.len(), 1);
        assert_eq!(again.get().blocks[0]["label"], "Mine");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn only_block_files_are_written() {
        let dir =
            std::env::temp_dir().join(format!("flexuml-desktop-export-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = |name: &str| dir.join(name).to_string_lossy().into_owned();
        let good = r#"{"format":"flexuml-blocks","blocks":[]}"#.to_owned();
        assert!(save_blocks_file(path("a.json"), good.clone()).is_ok());
        assert!(save_blocks_file(path("a.txt"), good).is_err());
        assert!(save_blocks_file(path("b.json"), "{}".into()).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn profile_feeds_export_options_without_touching_the_diagram() {
        let dir =
            std::env::temp_dir().join(format!("flexuml-desktop-settings-{}", std::process::id()));
        let state = SettingsState::default();
        state.configure(dir.join("settings.json"));
        let mut settings = state.get();
        settings.profile.author = "A. Writer".into();
        state.save_from_ui(settings).unwrap();
        let options = state.export_options(None, DecorSwitches::default());
        assert_eq!(options.defaults.author, "A. Writer");
        // A fresh state reads the same file back.
        let again = SettingsState::default();
        again.configure(dir.join("settings.json"));
        assert_eq!(again.get().profile.author, "A. Writer");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn corrupt_file_does_not_panic() {
        let dir =
            std::env::temp_dir().join(format!("flexuml-desktop-corrupt-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("settings.json"), "{{{").unwrap();
        let state = SettingsState::default();
        state.configure(dir.join("settings.json"));
        assert_eq!(state.get(), AppSettings::default());
        let _ = std::fs::remove_dir_all(dir);
    }
}
