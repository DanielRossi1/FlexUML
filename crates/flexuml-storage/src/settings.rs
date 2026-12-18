//! Persisted user settings (`settings.json` in the application config folder).
//!
//! Loading never fails: a missing, unreadable or corrupt file yields defaults,
//! and a field of the wrong type only resets that field. Saving is atomic.

use std::collections::BTreeMap;
use std::path::PathBuf;

use flexuml_application::{AppError, DocumentStore};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::FileDocumentStore;

pub const SETTINGS_VERSION: u32 = 1;
const MAX_RECENTS: usize = 6;

/// Title block defaults, used when a diagram leaves a field empty.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub author: String,
    pub organization: String,
    pub project: String,
}

/// Last export choices (decoration switches follow each diagram's front matter).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ExportPrefs {
    pub format: String,
    pub scale: f64,
    pub folder: String,
}

impl Default for ExportPrefs {
    fn default() -> Self {
        Self {
            format: "svg".to_owned(),
            scale: 2.0,
            folder: String::new(),
        }
    }
}

/// Last window geometry, restored at start-up.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct WindowState {
    pub width: u32,
    pub height: u32,
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub maximized: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AppSettings {
    pub version: u32,
    pub profile: Profile,
    pub export: ExportPrefs,
    /// Preferred colour palette id (empty: none).
    pub palette: String,
    /// `light`, `dark` or empty (follow the system).
    pub theme: String,
    /// Default auto-layout direction id (empty: left-to-right).
    pub layout_direction: String,
    pub smart_layout: bool,
    pub count_crossings_as_errors: bool,
    pub window: WindowState,
    /// Open side panels, by name.
    pub panels: BTreeMap<String, bool>,
    /// Recent documents, newest first (objects with a `path`).
    pub recents: Vec<Value>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            profile: Profile::default(),
            export: ExportPrefs::default(),
            palette: String::new(),
            theme: String::new(),
            layout_direction: String::new(),
            smart_layout: true,
            count_crossings_as_errors: false,
            window: WindowState::default(),
            panels: BTreeMap::new(),
            recents: Vec::new(),
        }
    }
}

fn field<T: DeserializeOwned + Default>(object: &serde_json::Map<String, Value>, key: &str) -> T {
    object
        .get(key)
        .and_then(|value| serde_json::from_value(value.clone()).ok())
        .unwrap_or_default()
}

fn field_or<T: DeserializeOwned>(
    object: &serde_json::Map<String, Value>,
    key: &str,
    fallback: T,
) -> T {
    object
        .get(key)
        .and_then(|value| serde_json::from_value(value.clone()).ok())
        .unwrap_or(fallback)
}

impl AppSettings {
    /// Parses settings leniently: bad input never errors, it falls back to
    /// defaults field by field.
    pub fn from_json(text: &str) -> Self {
        let Ok(Value::Object(object)) = serde_json::from_str::<Value>(text) else {
            return Self::default();
        };
        let defaults = Self::default();
        let export: ExportPrefs = field(&object, "export");
        let settings = Self {
            version: SETTINGS_VERSION,
            profile: field(&object, "profile"),
            export: ExportPrefs {
                format: if export.format.is_empty() {
                    defaults.export.format
                } else {
                    export.format
                },
                scale: if export.scale.is_finite() && export.scale > 0.0 {
                    export.scale
                } else {
                    2.0
                },
                ..export
            },
            palette: field(&object, "palette"),
            theme: field(&object, "theme"),
            layout_direction: field(&object, "layoutDirection"),
            smart_layout: field_or(&object, "smartLayout", true),
            count_crossings_as_errors: field(&object, "countCrossingsAsErrors"),
            window: field(&object, "window"),
            panels: field(&object, "panels"),
            recents: field(&object, "recents"),
        };
        settings.sanitized()
    }

    /// Clamps values to what the application accepts.
    pub fn sanitized(mut self) -> Self {
        self.export.scale = self.export.scale.clamp(0.5, 8.0);
        if !matches!(self.theme.as_str(), "light" | "dark") {
            self.theme.clear();
        }
        self.recents.retain(|item| {
            item.get("path")
                .and_then(Value::as_str)
                .is_some_and(|path| !path.is_empty())
        });
        self.recents.truncate(MAX_RECENTS);
        self
    }
}

/// Reads and writes the settings file.
#[derive(Debug, Clone)]
pub struct SettingsStore {
    path: PathBuf,
}

impl SettingsStore {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// Loads the settings. A file that is not a JSON object is moved aside to
    /// `<name>.corrupt` first, so the next save cannot silently discard it.
    pub fn load(&self) -> AppSettings {
        let text = match std::fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(error) => {
                if error.kind() == std::io::ErrorKind::InvalidData {
                    self.quarantine(&error.to_string());
                }
                return AppSettings::default();
            }
        };
        if !matches!(serde_json::from_str::<Value>(&text), Ok(Value::Object(_))) {
            self.quarantine("not a JSON object");
            return AppSettings::default();
        }
        AppSettings::from_json(&text)
    }

    fn quarantine(&self, reason: &str) {
        let mut name = self.path.file_name().unwrap_or_default().to_os_string();
        name.push(".corrupt");
        let target = self.path.with_file_name(name);
        let _ = std::fs::remove_file(&target);
        match std::fs::rename(&self.path, &target) {
            Ok(()) => eprintln!(
                "FlexUML settings `{}` are corrupt ({reason}); moved to `{}` and using defaults",
                self.path.display(),
                target.display()
            ),
            Err(error) => eprintln!(
                "FlexUML settings `{}` are corrupt ({reason}) and cannot be moved aside: {error}",
                self.path.display()
            ),
        }
    }

    pub fn save(&self, settings: &AppSettings) -> Result<(), AppError> {
        let text = serde_json::to_string_pretty(settings)
            .map_err(|error| AppError::Storage(format!("cannot encode settings: {error}")))?;
        FileDocumentStore::new().write(&self.path.to_string_lossy(), &format!("{text}\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("flexuml-settings-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("settings.json")
    }

    #[test]
    fn save_then_load_roundtrips() {
        let path = temp_path("roundtrip");
        let store = SettingsStore::new(path.clone());
        let mut settings = AppSettings::default();
        settings.profile.author = "A. Writer".into();
        settings.theme = "dark".into();
        settings.export.scale = 3.0;
        settings.window = WindowState {
            width: 900,
            height: 700,
            x: Some(10),
            y: Some(20),
            maximized: false,
        };
        settings
            .recents
            .push(serde_json::json!({"path": "/tmp/a.md", "title": "A"}));
        store.save(&settings).unwrap();
        assert_eq!(store.load(), settings);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn missing_file_gives_defaults() {
        let store = SettingsStore::new(temp_path("missing"));
        assert_eq!(store.load(), AppSettings::default());
    }

    #[test]
    fn corrupt_file_gives_defaults() {
        let path = temp_path("corrupt");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        for text in ["", "{ not json", "[1,2]", "null", "\u{0}\u{1}"] {
            std::fs::write(&path, text).unwrap();
            assert_eq!(
                SettingsStore::new(path.clone()).load(),
                AppSettings::default(),
                "{text:?}"
            );
        }
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn corrupt_file_is_moved_aside_before_the_next_save() {
        let path = temp_path("quarantine");
        let dir = path.parent().unwrap().to_path_buf();
        std::fs::create_dir_all(&dir).unwrap();
        let corrupt = dir.join("settings.json.corrupt");
        std::fs::write(&corrupt, "older junk").unwrap();
        std::fs::write(&path, "{ not json").unwrap();
        let store = SettingsStore::new(path.clone());
        assert_eq!(store.load(), AppSettings::default());
        assert!(!path.exists());
        assert_eq!(std::fs::read_to_string(&corrupt).unwrap(), "{ not json");
        let settings = AppSettings {
            theme: "dark".into(),
            ..AppSettings::default()
        };
        store.save(&settings).unwrap();
        assert_eq!(store.load(), settings);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn bad_field_resets_only_that_field() {
        let settings = AppSettings::from_json(
            r#"{"profile":{"author":"A. Writer"},"export":"oops","theme":"purple",
                "smartLayout":"yes","window":{"width":"wide"},
                "recents":[{"path":"/a.md"},{"nope":1},"x"],"unknown":1}"#,
        );
        assert_eq!(settings.profile.author, "A. Writer");
        assert_eq!(settings.export, ExportPrefs::default());
        assert_eq!(settings.theme, "");
        assert!(settings.smart_layout);
        assert_eq!(settings.window, WindowState::default());
        assert_eq!(settings.recents.len(), 1);
    }

    #[test]
    fn values_are_clamped() {
        let settings = AppSettings::from_json(r#"{"export":{"scale":500}}"#);
        assert_eq!(settings.export.scale, 8.0);
    }
}
