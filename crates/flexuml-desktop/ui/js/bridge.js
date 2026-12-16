// Bridge to the Tauri backend (driving adapter) with a browser mock fallback.

import { mockInvoke, mockOpenDialog, mockSaveDialog } from "./mock.js";

const tauri = typeof window !== "undefined" ? window.__TAURI__ : null;
const tauriInvoke = tauri && tauri.core && tauri.core.invoke ? tauri.core.invoke.bind(tauri.core) : null;
const tauriDialog = tauri && tauri.dialog ? tauri.dialog : null;

export const runtime = {
  isTauri: !!tauriInvoke,
  platform: tauriInvoke ? "desktop" : "browser-mock",
};

function normalizeError(error) {
  if (!error) return "Errore sconosciuto";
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

export const api = {
  getCatalog: () => invoke("get_catalog"),
  newDiagram: (kind, title = null) => invoke("new_diagram", { kind, title }),
  encodeMarkdown: (diagram) => invoke("encode_markdown", { diagram }),
  parseMarkdown: (markdown) => invoke("parse_markdown", { markdown }),
  openDocument: (path) => invoke("open_document", { path }),
  saveDocument: (path, diagram) => invoke("save_document", { path, diagram }),
  exportDiagram: (diagram, format) => invoke("export_diagram", { diagram, format }),
  saveExportFile: (path, diagram, format) => invoke("save_export_file", { path, diagram, format }),
  getExample: (kind) => invoke("get_example", { kind }),
};

export async function chooseOpenPath() {
  if (tauriDialog && tauriDialog.open) {
    const selected = await tauriDialog.open({
      multiple: false,
      title: "Apri diagramma FlexUML",
      filters: [{ name: "Markdown FlexUML", extensions: ["md", "markdown"] }],
    });
    if (!selected) return null;
    if (typeof selected === "string") return selected;
    if (Array.isArray(selected)) return selected[0] || null;
    return selected.path || String(selected);
  }
  return mockOpenDialog();
}

export async function chooseSavePath(defaultName, kind = "document") {
  const filters = kind === "mermaid"
    ? [{ name: "Mermaid", extensions: ["mmd", "mermaid", "md"] }]
    : kind === "plantuml"
      ? [{ name: "PlantUML", extensions: ["puml", "plantuml", "pu"] }]
      : [{ name: "Markdown FlexUML", extensions: ["md"] }];
  if (tauriDialog && tauriDialog.save) {
    const selected = await tauriDialog.save({
      title: kind === "document" ? "Salva diagramma FlexUML" : "Esporta diagramma",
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
