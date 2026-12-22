//! Server-side history of the documents committed by MCP editing tools.
//!
//! The history only knows about changes made through MCP tools. Edits made on
//! the editor canvas are not recorded; undoing restores the document exactly as
//! it was when the MCP tool loaded it. The stacks are bounded and in memory.

use std::collections::VecDeque;
use std::sync::PoisonError;

use serde_json::{json, Value};

use super::{LiveDocument, McpManager, SyncOutcome};

/// Maximum number of undo entries kept; the oldest is dropped first.
pub const HISTORY_LIMIT: usize = 50;

/// One recorded step: the label of the MCP tool and a full document snapshot.
#[derive(Debug, Clone)]
pub struct Snapshot {
    pub id: u64,
    pub label: String,
    pub document: LiveDocument,
}

impl Snapshot {
    pub fn describe(&self) -> Value {
        json!({"id": self.id, "label": self.label})
    }
}

/// Undo and redo stacks. An undo entry holds the document as it was before the
/// tool ran; a redo entry holds the document as it was after the tool ran.
#[derive(Debug, Default)]
pub struct History {
    undo: VecDeque<Snapshot>,
    redo: Vec<Snapshot>,
    next_id: u64,
}

impl History {
    fn snapshot(&mut self, label: &str, document: LiveDocument) -> Snapshot {
        self.next_id += 1;
        Snapshot {
            id: self.next_id,
            label: label.to_owned(),
            document,
        }
    }

    fn push_undo(&mut self, entry: Snapshot) {
        self.undo.push_back(entry);
        while self.undo.len() > HISTORY_LIMIT {
            self.undo.pop_front();
        }
    }

    /// Records a new mutation: the redo branch is dropped.
    pub fn record(&mut self, label: &str, before: LiveDocument) {
        self.redo.clear();
        let entry = self.snapshot(label, before);
        self.push_undo(entry);
    }

    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }

    pub fn depths(&self) -> (usize, usize) {
        (self.undo.len(), self.redo.len())
    }

    /// Looks a snapshot up by id in both stacks.
    pub fn find(&self, id: u64) -> Option<&Snapshot> {
        self.undo
            .iter()
            .chain(self.redo.iter())
            .find(|entry| entry.id == id)
    }

    /// Undo entries, newest first, as `{id, label}` objects.
    pub fn undo_entries(&self) -> Vec<Value> {
        self.undo.iter().rev().map(Snapshot::describe).collect()
    }
}

/// Direction of a history step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Undo,
    Redo,
}

/// Outcome of a successful undo or redo.
pub struct StepResult {
    pub document: LiveDocument,
    pub label: String,
    pub sync: SyncOutcome,
    pub undo_depth: usize,
    pub redo_depth: usize,
}

impl McpManager {
    fn history_guard(&self) -> std::sync::MutexGuard<'_, History> {
        self.history.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Forgets the history; used when the open document is replaced as a whole.
    pub fn reset_history(&self) {
        self.history_guard().clear();
    }

    #[cfg(test)]
    pub fn history_depths(&self) -> (usize, usize) {
        self.history_guard().depths()
    }

    pub fn history_entries(&self) -> Vec<Value> {
        self.history_guard().undo_entries()
    }

    pub fn history_snapshot(&self, id: u64) -> Option<Snapshot> {
        self.history_guard().find(id).cloned()
    }

    /// Commits an edit like [`McpManager::commit_document`] and records
    /// `before` for undo. Scratch edits (`sync == false`) and no-op edits are
    /// not recorded. Call with the edit lock held.
    pub async fn commit_edit(
        &self,
        label: &str,
        before: &LiveDocument,
        document: &mut LiveDocument,
        sync: bool,
        dirty: bool,
    ) -> Result<SyncOutcome, String> {
        let outcome = self.commit_document(document, sync, dirty).await?;
        if sync
            && serde_json::to_value(&before.diagram).ok()
                != serde_json::to_value(&document.diagram).ok()
        {
            self.history_guard().record(label, before.clone());
        }
        Ok(outcome)
    }

    /// Restores the previous (undo) or next (redo) document through the same
    /// commit path as every other edit, under the edit lock.
    pub async fn history_step(&self, step: Step) -> Result<StepResult, String> {
        let _edit = self.lock_edit().await;
        let current = self.load_document(None).await?;
        let entry = {
            let mut history = self.history_guard();
            match step {
                Step::Undo => history.undo.pop_back(),
                Step::Redo => history.redo.pop(),
            }
        }
        .ok_or_else(|| {
            match step {
                Step::Undo => "nothing to undo: no MCP edit is recorded",
                Step::Redo => "nothing to redo",
            }
            .to_owned()
        })?;
        if entry.document.diagram.id != current.diagram.id {
            self.reset_history();
            return Err(
                "the open document changed outside the recorded MCP edits. History was cleared"
                    .to_owned(),
            );
        }
        let mut restored = entry.document.clone();
        restored.path = current.path.clone();
        match self.commit_document(&mut restored, true, true).await {
            Ok(sync) => {
                let mut history = self.history_guard();
                let opposite = history.snapshot(&entry.label, current);
                match step {
                    Step::Undo => history.redo.push(opposite),
                    Step::Redo => history.push_undo(opposite),
                }
                let (undo_depth, redo_depth) = history.depths();
                Ok(StepResult {
                    document: restored,
                    label: entry.label,
                    sync,
                    undo_depth,
                    redo_depth,
                })
            }
            Err(error) => {
                let mut history = self.history_guard();
                match step {
                    Step::Undo => history.undo.push_back(entry),
                    Step::Redo => history.redo.push(entry),
                }
                Err(error)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dto::DiagramDto;
    use flexuml_domain::DiagramKind;

    fn document() -> LiveDocument {
        let diagram = flexuml_samples::sample_diagram(DiagramKind::Class);
        LiveDocument {
            path: None,
            markdown: String::new(),
            diagram: DiagramDto::from(&diagram),
        }
    }

    #[test]
    fn history_is_bounded_and_record_drops_redo() {
        let mut history = History::default();
        for index in 0..(HISTORY_LIMIT + 5) {
            history.record(&format!("edit-{index}"), document());
        }
        assert_eq!(history.depths(), (HISTORY_LIMIT, 0));
        let redo = history.snapshot("x", document());
        history.redo.push(redo);
        history.record("new", document());
        assert_eq!(history.depths().1, 0);
        assert_eq!(history.undo_entries()[0]["label"], json!("new"));
    }
}
