//! Outcome of mirroring a committed document to the live editor.

use serde_json::{Map, Value};

/// Whether the live canvas received an edit, reported in every mutating tool
/// result as `synced` (plus `syncReason` when it is false).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncOutcome {
    /// True when the editor confirmed the update.
    pub synced: bool,
    /// Why the canvas was not updated (absent when `synced`).
    pub reason: Option<String>,
    /// An attached editor did not answer in time (it may show a stale diagram).
    pub unconfirmed: bool,
}

impl SyncOutcome {
    /// The editor confirmed the update.
    pub fn confirmed() -> Self {
        Self {
            synced: true,
            reason: None,
            unconfirmed: false,
        }
    }

    /// Mirroring was not requested (`sync: false`, or a scratch `diagram`).
    pub fn skipped() -> Self {
        Self::not_synced(
            "sync was disabled: only the server copy was updated, the live canvas was not",
        )
    }

    /// Mirroring was requested but no editor is attached.
    pub fn detached() -> Self {
        Self::not_synced("no editor is attached: only the server copy was updated")
    }

    /// An attached editor did not confirm in time.
    pub fn unconfirmed(reason: &str) -> Self {
        Self {
            unconfirmed: true,
            ..Self::not_synced(reason)
        }
    }

    fn not_synced(reason: &str) -> Self {
        Self {
            synced: false,
            reason: Some(reason.to_owned()),
            unconfirmed: false,
        }
    }

    /// Result fields: `synced`, `syncReason` and, when an attached editor did
    /// not confirm, the legacy `editorSynced: false` and `syncWarning`.
    pub fn fields(&self) -> Map<String, Value> {
        let mut fields = Map::new();
        fields.insert("synced".to_owned(), Value::Bool(self.synced));
        if let Some(reason) = &self.reason {
            fields.insert("syncReason".to_owned(), Value::String(reason.clone()));
            if self.unconfirmed {
                fields.insert("editorSynced".to_owned(), Value::Bool(false));
                fields.insert("syncWarning".to_owned(), Value::String(reason.clone()));
            }
        }
        fields
    }
}
