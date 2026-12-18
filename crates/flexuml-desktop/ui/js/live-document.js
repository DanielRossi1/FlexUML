// DOM-free rules for applying a document pushed by the MCP server to the editor.

// File path the editor must hold after an `apply_document` payload. A document
// that was just opened or created (`open: true`) never inherits the previous
// path: it has the path of the payload, or none at all. Plain edits keep the
// current path.
export function livePathFor(currentPath, payload) {
  if (payload && payload.open === true) return payload.path ?? null;
  return currentPath ?? null;
}
