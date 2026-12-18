//! `undo` and `redo` tools over the server-side history of MCP edits.

use serde_json::Value;

use super::reply::reply_validated;
use super::FlexUmlServer;
use crate::mcp::history::Step;

impl FlexUmlServer {
    pub(super) async fn history_step_impl(
        &self,
        step: Step,
        include_document: Option<bool>,
    ) -> Result<Value, String> {
        let result = self.manager.history_step(step).await?;
        let mut extra = serde_json::Map::new();
        let key = match step {
            Step::Undo => "undone",
            Step::Redo => "redone",
        };
        extra.insert(key.to_owned(), Value::String(result.label));
        extra.insert("undoDepth".to_owned(), result.undo_depth.into());
        extra.insert("redoDepth".to_owned(), result.redo_depth.into());
        reply_validated(&result.document, &result.sync, include_document, extra)
    }
}
