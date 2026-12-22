// Bridge to the Tauri backend (driving adapter) with a browser mock fallback.

import { usedImages } from "./images.js";
import { mockInvoke, mockOpenDialog, mockSaveDialog } from "./mock.js";

const tauri = typeof window !== "undefined" ? window.__TAURI__ : null;
const tauriInvoke = tauri && tauri.core && tauri.core.invoke ? tauri.core.invoke.bind(tauri.core) : null;
const tauriDialog = tauri && tauri.dialog ? tauri.dialog : null;
const tauriEvent = tauri && tauri.event ? tauri.event : null;

export const runtime = {
  isTauri: !!tauriInvoke,
  platform: tauriInvoke ? "desktop" : "browser-mock",
};

/** Application version from the Tauri app metadata, or null outside Tauri. */
export async function appVersion() {
  if (!tauri || !tauri.app || !tauri.app.getVersion) return null;
  try {
    return await tauri.app.getVersion();
  } catch {
    return null;
  }
}

function normalizeError(error) {
  if (!error) return "Unknown error";
  if (typeof error === "string") return error;
  if (error.message) return error.message;
  try { return JSON.stringify(error); } catch { return String(error); }
}

export async function invoke(command, args = {}) {
  if (tauriInvoke) {
    try {
      return await tauriInvoke(command, args);
    } catch (error) {
      throw normalizeError(error);
    }
  }
  try {
    return await mockInvoke(command, args);
  } catch (error) {
    throw normalizeError(error);
  }
}

// A 1x1 picture that stands in for the real ones in layout and analysis calls,
// which only need to know that an id has a picture.
const STUB = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGNgAAIAAAUAAXpeqz8AAAAASUVORK5CYII=";
const hasPictures = (diagram) => diagram?.images && Object.keys(diagram.images).length > 0;
const stubbed = (diagram) => (hasPictures(diagram)
  ? { ...diagram, images: Object.fromEntries(Object.keys(diagram.images).map((id) => [id, STUB])) }
  : diagram);

// Runs a layout call without the pictures and puts them back in its diagram.
async function withoutPictures(diagram, call) {
  const result = await call(stubbed(diagram));
  const target = result?.diagram ?? result;
  if (hasPictures(diagram) && target?.elements) target.images = diagram.images;
  return result;
}

// Only the pictures some element uses are written.
const pruned = (diagram) => (hasPictures(diagram) ? { ...diagram, images: usedImages(diagram) } : diagram);

export const api = {
  getCatalog: () => invoke("get_catalog"),
  newDiagram: (kind, title = null) => invoke("new_diagram", { kind, title }),
  encodeMarkdown: (diagram) => invoke("encode_markdown", { diagram: pruned(diagram) }),
  // The editor text leaves the picture data out.
  encodeMarkdownForEditor: (diagram) => invoke("encode_markdown", { diagram: hasPictures(diagram) ? { ...diagram, images: {} } : diagram }),
  parseMarkdown: (markdown) => invoke("parse_markdown", { markdown }),
  openDocument: (path) => invoke("open_document", { path }),
  importMermaid: (source, markdown) => invoke("import_mermaid", { source, markdown }),
  importMermaidFile: (path) => invoke("import_mermaid_file", { path }),
  saveDocument: (path, diagram) => invoke("save_document", { path, diagram: pruned(diagram) }),
  // `options`: { frame, showTitle, titleBlock, sourcePath, scale } (all optional).
  exportDiagram: (diagram, format, options = null) => invoke("export_diagram", { diagram: pruned(diagram), format, options }),
  exportDiagramBytes: (diagram, format, options = null) =>
    invoke("export_diagram_bytes", { diagram: pruned(diagram), format, options }),
  saveExportFile: (path, diagram, format, options = null) =>
    invoke("save_export_file", { path, diagram: pruned(diagram), format, options }),
  settingsGet: () => invoke("settings_get"),
  settingsSave: (settings) => invoke("settings_save", { settings }),
  saveBlocksFile: (path, contents) => invoke("save_blocks_file", { path, contents }),
  getExample: (kind) => invoke("get_example", { kind }),
  layoutDiagram: (diagram, direction = "left-to-right", options = null) =>
    withoutPictures(diagram, (d) => invoke("layout_diagram", { diagram: d, direction, options })),
  applyPalette: (diagram, palette, overwrite = false) =>
    withoutPictures(diagram, (d) => invoke("apply_palette_command", { diagram: d, palette, overwrite })),
  // Layout services (all computed by the Rust domain; see layout_commands.rs).
  analyzeLayout: (diagram, options = null) => invoke("analyze_layout", { diagram: stubbed(diagram), options }),
  // `previous` is the diagram before the move: locked routes follow their elements.
  settleMove: (diagram, ids, reroute, options = null, previous = null) =>
    withoutPictures(diagram, (d) => invoke("settle_move", { diagram: d, ids, reroute, previous: stubbed(previous), options })),
  fitContainer: (diagram, id, options = null) =>
    withoutPictures(diagram, (d) => invoke("fit_container_command", { diagram: d, id, options })),
  routeRelationship: (diagram, relationshipId, hint = null, options = null) =>
    invoke("route_relationship_command", { diagram: stubbed(diagram), relationshipId, hint, options }),
  findFreePosition: (diagram, kind, width, height, x, y, options = null) =>
    invoke("find_free_position_command", { diagram: stubbed(diagram), kind, width, height, x, y, options }),
  pollDocument: (path, sinceMs = null) => invoke("poll_document", { path, sinceMs }),
  mcpStatus: () => invoke("mcp_status"),
  mcpAttach: () => invoke("mcp_attach"),
  mcpDetach: () => invoke("mcp_detach"),
  mcpSetEnabled: (enabled) => invoke("mcp_set_enabled", { enabled }),
  mcpSetPort: (port) => invoke("mcp_set_port", { port }),
  mcpRegenerateToken: () => invoke("mcp_regenerate_token"),
  mcpGuide: () => invoke("mcp_guide"),
  mcpRespond: (id, ok, result = null, error = null) =>
    invoke("mcp_respond", { id, ok, result, error }),
};

// Subscribes to bridge requests emitted by the embedded MCP server. Returns an
// unsubscribe function (or a promise resolving to one in Tauri).
export async function onMcpRequest(handler) {
  if (tauriEvent && tauriEvent.listen) {
    const unlisten = await tauriEvent.listen("flexuml-mcp-request", (event) => {
      try {
        handler(event.payload);
      } catch { /* ignore handler failures */ }
    });
    return unlisten;
  }
  if (typeof window !== "undefined") {
    const listener = (event) => {
      try { handler(event.detail); } catch { /* ignore */ }
    };
    window.addEventListener("flexuml-mcp-request", listener);
    return () => window.removeEventListener("flexuml-mcp-request", listener);
  }
  return () => {};
}

export async function chooseOpenPath() {
  if (tauriDialog && tauriDialog.open) {
    const selected = await tauriDialog.open({
      multiple: false,
      title: "Open FlexUML diagram",
      filters: [{ name: "FlexUML Markdown", extensions: ["md", "markdown"] }],
    });
    if (!selected) return null;
    if (typeof selected === "string") return selected;
    if (Array.isArray(selected)) return selected[0] || null;
    return selected.path || String(selected);
  }
  return mockOpenDialog();
}

export async function chooseImportPath() {
  if (tauriDialog && tauriDialog.open) {
    const selected = await tauriDialog.open({
      multiple: false,
      title: "Import Mermaid file",
      filters: [{ name: "Mermaid", extensions: ["mmd", "mermaid", "md", "markdown"] }],
    });
    if (!selected) return null;
    if (typeof selected === "string") return selected;
    if (Array.isArray(selected)) return selected[0] || null;
    return selected.path || String(selected);
  }
  throw new Error("File import is available in the desktop app; paste the Mermaid source instead.");
}

export async function chooseSavePath(defaultName, kind = "document") {
  let filters;
  if (kind === "mermaid") filters = [{ name: "Mermaid", extensions: ["mmd", "mermaid", "md"] }];
  else if (kind === "plantuml") filters = [{ name: "PlantUML", extensions: ["puml", "plantuml", "pu"] }];
  else if (kind === "svg") filters = [{ name: "SVG image", extensions: ["svg"] }];
  else if (kind === "png") filters = [{ name: "PNG image", extensions: ["png"] }];
  else if (kind === "pdf") filters = [{ name: "PDF document", extensions: ["pdf"] }];
  else if (kind === "blocks") filters = [{ name: "FlexUML blocks", extensions: ["json"] }];
  else filters = [{ name: "FlexUML Markdown", extensions: ["md"] }];
  if (tauriDialog && tauriDialog.save) {
    const selected = await tauriDialog.save({
      title: kind === "document" ? "Save FlexUML diagram" : kind === "blocks" ? "Export blocks" : "Export diagram",
      defaultPath: defaultName,
      filters,
    });
    if (!selected) return null;
    if (typeof selected === "string") return selected;
    return selected.path || String(selected);
  }
  const picked = mockSaveDialog(defaultName);
  if (!picked) return null;
  if (picked.startsWith("/")) return picked;
  return `/mock/${picked}`;
}

export async function copyToClipboard(text) {
  try {
    if (navigator.clipboard && navigator.clipboard.writeText) {
      await navigator.clipboard.writeText(text);
      return true;
    }
  } catch { /* fall through to legacy path */ }
  try {
    const area = document.createElement("textarea");
    area.value = text;
    area.style.position = "fixed";
    area.style.opacity = "0";
    document.body.appendChild(area);
    area.select();
    const ok = document.execCommand("copy");
    area.remove();
    return ok;
  } catch {
    return false;
  }
}

export function fileNameOf(path) {
  if (!path) return "";
  const parts = String(path).split(/[\\/]/);
  return parts[parts.length - 1] || path;
}

export function baseNameOf(path) {
  const name = fileNameOf(path);
  return name.replace(/\.(md|markdown)$/i, "");
}
