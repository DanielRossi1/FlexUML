// FlexUML — frontend application (driving adapter UI).
// Owns view state, interactions and panels; all domain operations are
// delegated to the backend through the bridge (Tauri commands or mock).

import { applyIcons, icon, escapeHtml as esc } from "./icons.js";
import { livePathFor } from "./live-document.js";
import { welcomeThumb } from "./thumbs.js";
import {
  BACK_LAYER_KINDS, isLifeline, isMessage, elementById, selectionRect,
  anchorPoint, diagramBounds, elementFrontMarkup, elementBackMarkup,
  relationshipMarkup, relationshipLabelMarkup, sequenceLayout, paletteGlyph,
  effectiveElementColor, effectiveRelationshipColor, effectiveLineWeight,
  relationshipGlyph, lifelineHeaderHeight, relationshipPolyline, noteLines,
} from "./shapes.js";
import {
  api, runtime, chooseOpenPath, chooseImportPath, chooseSavePath, copyToClipboard, fileNameOf,
  baseNameOf, onMcpRequest, appVersion,
} from "./bridge.js";

// ---------------------------------------------------------------------------
// DOM references & state
// ---------------------------------------------------------------------------

const $ = (sel) => document.querySelector(sel);

const els = {
  welcome: $("#welcome"),
  editor: $("#editor"),
  welcomeGrid: $("#diagram-grid"),
  recentSection: $("#recent-section"),
  recentList: $("#recent-list"),
  welcomeOpen: $("#welcome-open"),
  welcomeTheme: $("#welcome-theme"),
  welcomeProfile: $("#welcome-profile"),
  settingsProfile: $("#settings-profile"),
  btnHome: $("#btn-home"),
  btnNew: $("#btn-new"),
  btnOpen: $("#btn-open"),
  btnImport: $("#btn-import"),
  btnSave: $("#btn-save"),
  btnExport: $("#btn-export"),
  btnUndo: $("#btn-undo"),
  btnRedo: $("#btn-redo"),
  btnTheme: $("#btn-theme"),
  btnLayout: $("#btn-layout"),
  layoutDirection: $("#layout-direction"),
  btnLock: $("#btn-lock"),
  btnWarnings: $("#btn-warnings"),
  warningCount: $("#warning-count"),
  layoutWarnings: $("#layout-warnings"),
  warnCount: $("#warn-count"),
  warnClose: $("#warn-close"),
  warnList: $("#warn-list"),
  statKinds: $("#stat-kinds"),
  statElements: $("#stat-elements"),
  statRelationships: $("#stat-relationships"),
  docTitle: $("#doc-title"),
  docTypeBadge: $("#doc-type-badge"),
  dirtyDot: $("#dirty-dot"),
  paletteElements: $("#palette-elements"),
  paletteRelations: $("#palette-relations"),
  elementCountBadge: $("#element-count-badge"),
  canvasWrap: $("#canvas-wrap"),
  canvas: $("#canvas"),
  emptyHint: $("#empty-hint"),
  connectBanner: $("#connect-banner"),
  zoomLabel: $("#zoom-label"),
  zoomIn: $("#zoom-in"),
  zoomOut: $("#zoom-out"),
  zoomFit: $("#zoom-fit"),
  propsPanel: $("#tab-props"),
  markdownPanel: $("#tab-markdown"),
  mdEditor: $("#md-editor"),
  mdApply: $("#md-apply"),
  mdRefresh: $("#md-refresh"),
  mdCopy: $("#md-copy"),
  mdError: $("#md-error"),
  statusKind: $("#status-kind"),
  statusStats: $("#status-stats"),
  statusHint: $("#status-hint"),
  statusPath: $("#status-path"),
  modalRoot: $("#modal-root"),
  toastRoot: $("#toast-root"),
  tabs: Array.from(document.querySelectorAll(".tab")),
  reloadBanner: $("#reload-banner"),
  reloadText: $("#reload-text"),
  reloadNow: $("#reload-now"),
  reloadDismiss: $("#reload-dismiss"),
  btnSettings: $("#btn-settings"),
  settingsPanel: $("#settings-panel"),
  settingsClose: $("#settings-close"),
  settingSmart: $("#setting-smart-layout"),
  settingCrossings: $("#setting-count-crossings"),
  btnMcp: $("#btn-mcp"),
  mcpPanel: $("#mcp-panel"),
  mcpClose: $("#mcp-close"),
  mcpStatus: $("#mcp-status"),
  mcpStatusText: $("#mcp-status-text"),
  mcpAttached: $("#mcp-attached"),
  mcpEnabled: $("#mcp-enabled"),
  mcpPort: $("#mcp-port"),
  mcpEndpoint: $("#mcp-endpoint"),
  mcpCopyEndpoint: $("#mcp-copy-endpoint"),
  mcpToken: $("#mcp-token"),
  mcpTokenCopy: $("#mcp-token-copy"),
  mcpTokenRegen: $("#mcp-token-regen"),
  mcpToolsCount: $("#mcp-tools-count"),
  mcpResourcesCount: $("#mcp-resources-count"),
  mcpTools: $("#mcp-tools"),
  mcpResources: $("#mcp-resources"),
  mcpError: $("#mcp-error"),
  mcpConfig: $("#mcp-config"),
  mcpCopyConfig: $("#mcp-copy-config"),
  mcpCopyGuide: $("#mcp-copy-guide"),
  mcpGuide: $("#mcp-guide"),
};

const S = {
  catalog: null,
  kindMap: {},
  elementSpecs: {},
  relSpecs: {},
  screen: "welcome",
  diagram: null,
  selection: { type: "diagram", id: null },
  filePath: null,
  dirty: false,
  undo: [],
  redo: [],
  view: { x: -400, y: -300, zoom: 1 },
  activeTab: "props",
  mdDirty: false,
  lastMarkdown: "",
  connectMode: null,
  connectPointer: null,
  hoverTargetId: null,
  activeRelKind: null,
  draggingPaletteKind: null,
  interaction: null,
  lastPointerWorld: null,
  warnings: { items: [], elements: new Set(), relationships: new Set(), blocking: 0 },
  // Relationship label anchors chosen by the backend (id -> point), refreshed with the warnings.
  labelAnchors: new Map(),
  // View of the persisted editor settings (see `S.store`), loaded at boot.
  settings: { smartLayout: true, countCrossingsAsErrors: false },
  store: null,
};

const WARNING_LABELS = {
  overlap: "Overlap",
  margin: "Too close",
  crossing: "Crossing",
  "missing-link": "Missing link",
  isolated: "Isolated",
  invalid: "Invalid",
};

const SETTINGS_KEY = "flexuml.settings";
const THEME_KEY = "flexuml.theme";
const RECENT_KEY = "flexuml.recent";
const MAX_RECENTS = 6;

// Everything that must survive a restart lives in `settings.json` in the app
// config folder (Tauri) and is mirrored here; the browser mock keeps it in localStorage.
function defaultStore() {
  return {
    profile: { author: "", organization: "", project: "" },
    export: { format: "svg", scale: 2, folder: "" },
    palette: "", theme: "", layoutDirection: "",
    smartLayout: true, countCrossingsAsErrors: false,
    panels: {}, recents: [],
  };
}

function mergeStore(remote) {
  const base = defaultStore();
  const r = remote && typeof remote === "object" ? remote : {};
  const text = (value) => (typeof value === "string" ? value : "");
  return {
    ...base,
    profile: {
      author: text(r.profile?.author), organization: text(r.profile?.organization), project: text(r.profile?.project),
    },
    export: {
      format: ["mermaid", "plantuml", "svg", "png"].includes(r.export?.format) ? r.export.format : base.export.format,
      scale: Number.isFinite(r.export?.scale) && r.export.scale > 0 ? r.export.scale : base.export.scale,
      folder: text(r.export?.folder),
    },
    palette: text(r.palette),
    theme: r.theme === "dark" || r.theme === "light" ? r.theme : "",
    layoutDirection: r.layoutDirection === "TB" || r.layoutDirection === "LR" ? r.layoutDirection : "",
    smartLayout: r.smartLayout !== false,
    countCrossingsAsErrors: r.countCrossingsAsErrors === true,
    panels: r.panels && typeof r.panels === "object" ? { ...r.panels } : {},
    recents: Array.isArray(r.recents) ? r.recents.filter((item) => item && item.path).slice(0, MAX_RECENTS) : [],
  };
}

let storeTimer = null;
// False until settings.json has been read: defaults must never overwrite a file that failed to load.
let storeLoaded = false;

function persistStore() {
  if (!storeLoaded) return;
  clearTimeout(storeTimer);
  storeTimer = setTimeout(flushStore, 250);
}

function flushStore() {
  clearTimeout(storeTimer);
  storeTimer = null;
  if (!storeLoaded) return Promise.resolve(false);
  return api.settingsSave(S.store).then(() => true, () => false);
}

function readLocal(key) {
  try { return JSON.parse(localStorage.getItem(key) || "null"); } catch { return null; }
}

// One-time move of the old per-device localStorage values into the settings file.
function migrateLocalStorage(store, remote) {
  let moved = false;
  const oldRecents = readLocal(RECENT_KEY);
  if (!store.recents.length && Array.isArray(oldRecents)) {
    store.recents = oldRecents.filter((item) => item && item.path).slice(0, MAX_RECENTS);
    moved = true;
  }
  // Only a settings file that never had a theme key takes the legacy value: an explicit "" means "follow system".
  const oldTheme = localStorage.getItem(THEME_KEY);
  if (!("theme" in remote) && !store.theme && (oldTheme === "dark" || oldTheme === "light")) {
    store.theme = oldTheme;
    moved = true;
  }
  const oldSettings = readLocal(SETTINGS_KEY);
  if (oldSettings && typeof oldSettings === "object") {
    store.smartLayout = oldSettings.smartLayout !== false;
    store.countCrossingsAsErrors = oldSettings.countCrossingsAsErrors === true;
    moved = true;
  }
  if (moved) {
    flushStore().then((saved) => {
      if (!saved) return;
      for (const key of [RECENT_KEY, SETTINGS_KEY]) localStorage.removeItem(key);
    });
  }
}

async function loadStore() {
  let remote = {};
  try {
    remote = await api.settingsGet();
    storeLoaded = true;
  } catch {
    remote = {};
    storeLoaded = false;
  }
  if (remote === null || typeof remote !== "object") remote = {};
  S.store = mergeStore(remote);
  migrateLocalStorage(S.store, remote);
  S.settings = { smartLayout: S.store.smartLayout, countCrossingsAsErrors: S.store.countCrossingsAsErrors };
}

const PRESET_COLORS = ["#4f46e5", "#0ea5e9", "#10b981", "#f59e0b", "#ec4899", "#ef4444", "#64748b"];

const modalStack = [];
let mdRefreshTimer = null;
let mdToken = 0;
let renderQueued = false;
let spacePressed = false;
let activeTextSnapshot = null;
let activeTextSnapshotTarget = null;
let titleSnapshot = null;
let watchTimer = null;
let watchBusy = false;
let knownModifiedMs = null;
let editSeq = 0;
let pendingModifiedMs = null;
let mcpTimer = null;
let mcpGuideLoaded = false;
let mcpStatusSnapshot = null;

// ---------------------------------------------------------------------------
// Generic helpers
// ---------------------------------------------------------------------------

function currentSpec() {
  return S.diagram ? S.kindMap[S.diagram.kind] : null;
}

const META_TEXT_FIELDS = [
  ["subtitle", "Subtitle"], ["project", "Project"], ["author", "Author"], ["organization", "Organization"],
  ["version", "Version"], ["status", "Status"], ["date", "Date"],
];

// Front matter metadata and export decoration switches (frame, title, title block).
function normalizeMeta(meta) {
  const m = meta && typeof meta === "object" ? meta : {};
  const out = { frame: m.frame !== false, showTitle: m.showTitle !== false, titleBlock: m.titleBlock !== false };
  for (const [key] of META_TEXT_FIELDS) out[key] = String(m[key] ?? "");
  return out;
}

function normalizeDiagram(d) {
  const out = d && typeof d === "object" ? d : {};
  return {
    id: String(out.id || ""),
    title: String(out.title ?? ""),
    kind: String(out.kind || ""),
    description: String(out.description ?? ""),
    meta: normalizeMeta(out.meta),
    elements: Array.isArray(out.elements)
      ? out.elements.map((el) => ({
          id: String(el.id),
          kind: String(el.kind),
          name: String(el.name ?? ""),
          text: String(el.text ?? ""),
          x: Number(el.x) || 0,
          y: Number(el.y) || 0,
          width: Number(el.width) || 10,
          height: Number(el.height) || 10,
          stereotype: el.stereotype != null && String(el.stereotype).trim() !== "" ? String(el.stereotype) : null,
          attributes: Array.isArray(el.attributes) ? el.attributes.map(String) : [],
          methods: Array.isArray(el.methods) ? el.methods.map(String) : [],
          color: el.color != null && String(el.color).trim() !== "" ? String(el.color) : null,
          parent: el.parent != null && String(el.parent).trim() !== "" ? String(el.parent) : null,
          locked: el.locked === true,
          isAbstract: el.isAbstract === true,
          props: el.props && typeof el.props === "object" ? { ...el.props } : {},
        }))
      : [],
    relationships: Array.isArray(out.relationships)
      ? out.relationships.map((rel) => ({
          id: String(rel.id),
          kind: String(rel.kind),
          from: String(rel.from),
          to: String(rel.to),
          label: rel.label != null && String(rel.label).trim() !== "" ? String(rel.label) : null,
          sourceMultiplicity: rel.sourceMultiplicity != null && String(rel.sourceMultiplicity).trim() !== "" ? String(rel.sourceMultiplicity) : null,
          targetMultiplicity: rel.targetMultiplicity != null && String(rel.targetMultiplicity).trim() !== "" ? String(rel.targetMultiplicity) : null,
          stereotype: rel.stereotype != null && String(rel.stereotype).trim() !== "" ? String(rel.stereotype) : null,
          order: rel.order === null || rel.order === undefined || Number.isNaN(Number(rel.order)) ? null : Number(rel.order),
          waypoints: Array.isArray(rel.waypoints)
            ? rel.waypoints
                .filter((p) => p && Number.isFinite(Number(p.x)) && Number.isFinite(Number(p.y)))
                .map((p) => ({ x: Number(p.x), y: Number(p.y) }))
            : [],
          color: rel.color != null && String(rel.color).trim() !== "" ? String(rel.color) : null,
          lineWeight: rel.lineWeight != null && String(rel.lineWeight).trim() !== "" ? String(rel.lineWeight) : null,
          props: rel.props && typeof rel.props === "object" ? { ...rel.props } : {},
        }))
      : [],
  };
}

// ---------------------------------------------------------------------------
// Layout guardrails, lock and warnings
// ---------------------------------------------------------------------------

function selectedElement() {
  if (!S.diagram || S.selection.type !== "element") return null;
  return elementById(S.diagram, S.selection.id);
}

function issueKey(issue) {
  return `${issue.kind}|${[...issue.elements].sort().join(",")}|${[...issue.relationships].sort().join(",")}`;
}

// Layout checks and routing run in the backend only. While a move is dragged
// the elements follow the pointer and the arrows are drawn from their stored
// route; when the move ends the backend re-routes the attached arrows and
// reports node spacing conflicts (see settleGeometryChange).

// Keys of the node spacing conflicts that already involve `ids` (baseline of a move).
async function conflictKeys(ids) {
  if (!S.diagram || !smartLayoutOn()) return new Set();
  try {
    const result = await api.settleMove(S.diagram, ids, false, layoutOptions());
    return new Set(result.conflicts.map(issueKey));
  } catch {
    return new Set();
  }
}

// Finishes a move, resize or nudge of `ids`. With smart routing on, the backend
// re-routes the attached arrows and reports node spacing conflicts; a move that
// introduces new conflicts is undone unless `bypass` (Alt) is set.
async function settleGeometryChange(ids, { baseline, snapshot, bypass }) {
  const diagram = S.diagram;
  if (!diagram) return;
  let settled = null;
  if (smartLayoutOn()) {
    try {
      settled = await api.settleMove(diagram, ids, true, layoutOptions());
    } catch (error) {
      toast(String(error), "error");
    }
  }
  const known = settled ? await baseline : new Set();
  if (S.diagram !== diagram) return; // replaced meanwhile (undo, open, MCP)
  if (settled) {
    const fresh = settled.conflicts.filter((issue) => !known.has(issueKey(issue)));
    if (fresh.length && !bypass) {
      S.diagram = normalizeDiagram(JSON.parse(snapshot));
      if (S.undo[S.undo.length - 1] === snapshot) S.undo.pop();
      updateUndoButtons();
      ensureValidSelection();
      renderInspector();
      renderCanvas();
      toast("Move blocked by the layout guardrails (hold Alt to bypass)", "error");
      return;
    }
    const routed = new Map(settled.diagram.relationships.map((rel) => [rel.id, rel.waypoints]));
    for (const rel of diagram.relationships) {
      const waypoints = routed.get(rel.id);
      if (waypoints) rel.waypoints = waypoints.map((p) => ({ x: p.x, y: p.y }));
    }
  }
  markDirty();
  scheduleMdRefresh();
  renderCanvas();
}

function childIdsOf(id) {
  return S.diagram.elements.filter((child) => child.parent === id).map((child) => child.id);
}

function issueDisplay(issue) {
  switch (issue.kind) {
    case "node_overlap":
    case "edge_overlap":
      return { dataKind: "overlap", label: "Overlap" };
    case "edge_through_node":
      return { dataKind: "overlap", label: "Through node" };
    case "edge_crossing":
      return { dataKind: "crossing", label: "Crossing" };
    case "label_overlap":
      return { dataKind: "overlap", label: "Label overlap" };
    case "label_over_node":
      return { dataKind: "overlap", label: "Label over node" };
    case "label_over_own_endpoint":
      return { dataKind: "overlap", label: "Label over endpoint" };
    case "label_over_title":
      return { dataKind: "overlap", label: "Label over title" };
    case "edge_over_text":
      return { dataKind: "overlap", label: "Line over text" };
    case "container_too_small":
      return { dataKind: "overlap", label: "Container too small" };
    case "container_too_loose":
      return { dataKind: "margin", label: "Container too large" };
    case "text_truncated":
      return { dataKind: "margin", label: "Truncated text" };
    case "isolated_element":
      return { dataKind: "isolated", label: "Isolated" };
    default:
      return { dataKind: "margin", label: "Too close" };
  }
}

// Warning items for the panel from a backend analysis (see `analyze_layout`).
function warningItems(analysis) {
  const items = [];
  for (const issue of analysis.issues) {
    const display = issueDisplay(issue);
    items.push({
      dataKind: display.dataKind,
      label: display.label,
      blocking: issue.blocking,
      message: issue.message,
      elements: issue.elements,
      relationships: issue.relationships,
    });
  }
  for (const error of analysis.errors) {
    items.push({
      dataKind: error.missingLink ? "missing-link" : "invalid",
      blocking: true,
      message: error.message,
      elements: error.elements,
      relationships: error.relationships,
    });
  }
  return items;
}

const WARNING_DEBOUNCE_MS = 120;
let warningTimer = null;
let warningToken = 0;
let lastAnalysisError = "";

function setWarnings(items, labelAnchors) {
  const elements = new Set();
  const relationships = new Set();
  for (const item of items) {
    // Isolated elements and informational crossings are listed but not highlighted.
    if (item.dataKind === "isolated" || (item.dataKind === "crossing" && !item.blocking)) continue;
    item.elements.forEach((id) => elements.add(id));
    item.relationships.forEach((id) => relationships.add(id));
  }
  const blocking = items.filter((item) => item.blocking).length;
  S.warnings = { items, elements, relationships, blocking };
  S.labelAnchors = labelAnchors;
  renderWarnings();
  requestRender();
}

// Recomputes the warnings and the label anchors in the backend after a short
// debounce, so a burst of edits costs one round trip.
function refreshWarnings() {
  clearTimeout(warningTimer);
  if (!S.diagram) {
    warningToken += 1;
    setWarnings([], new Map());
    return;
  }
  warningTimer = setTimeout(runAnalysis, WARNING_DEBOUNCE_MS);
}

async function runAnalysis() {
  const diagram = S.diagram;
  if (!diagram) return;
  const token = ++warningToken;
  let analysis;
  try {
    analysis = await api.analyzeLayout(diagram, layoutOptions());
  } catch (error) {
    // Report a failure once, not on every edit.
    if (token === warningToken && lastAnalysisError !== String(error)) toast(String(error), "error");
    lastAnalysisError = String(error);
    return;
  }
  lastAnalysisError = "";
  if (token !== warningToken || S.diagram !== diagram) return; // a newer analysis is on its way
  setWarnings(warningItems(analysis), new Map(Object.entries(analysis.labelAnchors)));
}

function renderWarnings() {
  const { items, blocking } = S.warnings;
  // The badge counts blocking issues only; informational crossings stay in the list.
  els.warningCount.textContent = String(blocking);
  els.warningCount.classList.toggle("hidden", blocking === 0);
  els.warnCount.textContent = String(items.length);
  els.warnList.innerHTML = items.map((item, index) => `
    <li class="warn-item" data-kind="${item.dataKind}" data-warn-index="${index}" tabindex="0" title="${esc(item.message)}">
      <span class="warn-kind">${esc(item.label || WARNING_LABELS[item.dataKind] || item.dataKind)}</span>
      <span class="warn-msg">${esc(item.message)}</span>
    </li>`).join("");
  let empty = els.layoutWarnings.querySelector(".warn-empty");
  if (items.length === 0 && !empty) {
    empty = document.createElement("p");
    empty.className = "warn-empty";
    empty.textContent = "No layout issues: every element respects the guardrails.";
    els.warnList.insertAdjacentElement("afterend", empty);
  } else if (items.length > 0 && empty) {
    empty.remove();
  }
}

function setWarningsOpen(open) {
  els.layoutWarnings.classList.toggle("hidden", !open);
  els.btnWarnings.setAttribute("aria-expanded", open ? "true" : "false");
}

function selectWarningTarget(item) {
  const elementId = item.elements.find((id) => elementById(S.diagram, id));
  if (elementId) { selectElement(elementId); return; }
  const relId = item.relationships.find((id) => S.diagram.relationships.some((rel) => rel.id === id));
  if (relId) selectRelationship(relId);
}

function updateLockButton() {
  const el = selectedElement();
  const locked = !!(el && el.locked);
  els.btnLock.disabled = !el;
  els.btnLock.setAttribute("aria-pressed", locked ? "true" : "false");
  els.btnLock.title = locked ? "Unlock the selected element" : "Lock the selected element";
  els.btnLock.innerHTML = icon(locked ? "lock" : "unlock", 18);
}

function toggleLockSelected() {
  const el = selectedElement();
  if (!el) {
    toast("Select an element to lock or unlock it", "info");
    return;
  }
  pushUndo();
  el.locked = !el.locked;
  markDirty();
  renderInspector();
  renderCanvas();
  scheduleMdRefresh();
}

async function runAutoLayout() {
  if (!S.diagram) return;
  const before = S.diagram;
  const direction = els.layoutDirection.value === "TB" ? "top-to-bottom" : "left-to-right";
  let result;
  try {
    result = await api.layoutDiagram(before, direction, null);
  } catch (error) {
    toast(String(error), "error");
    return;
  }
  if (S.diagram !== before) {
    toast("The diagram changed during layout: run Auto layout again", "error");
    return;
  }
  const laid = normalizeDiagram(result.diagram);
  // Locked elements keep their geometry: the layout never moves them.
  const lockedBefore = new Map(before.elements.filter((el) => el.locked).map((el) => [el.id, el]));
  for (const el of laid.elements) {
    const original = lockedBefore.get(el.id);
    if (!original) continue;
    el.x = original.x;
    el.y = original.y;
    el.width = original.width;
    el.height = original.height;
    el.locked = true;
  }
  pushUndo();
  S.diagram = laid;
  ensureValidSelection();
  markDirty();
  renderPalette();
  renderInspector();
  renderCanvas();
  fitView();
  scheduleMdRefresh();
  const issues = result.report.issues.filter((issue) => issue.kind !== "isolated_element").length;
  if (!result.changed) {
    toast("The diagram was already laid out", "info");
  } else if (issues) {
    setWarningsOpen(true);
    toast(`Auto layout applied with ${issues} warning${issues === 1 ? "" : "s"}`, "info");
  } else {
    toast("Auto layout applied", "success");
  }
}

function elementLabel(kind) {
  return S.elementSpecs[kind]?.label || kind;
}
function relationLabel(kind) {
  return S.relSpecs[kind]?.label || kind;
}
function diagramKindLabel(kind) {
  return S.kindMap[kind]?.label || kind;
}

function uniqueId(prefix, existing) {
  let base = String(prefix || "id").replace(/[^a-zA-Z0-9_-]+/g, "-").replace(/^-+|-+$/g, "").toLowerCase() || "id";
  let n = 1;
  let candidate = `${base}-${n}`;
  while (existing.has(candidate)) { n += 1; candidate = `${base}-${n}`; }
  return candidate;
}

function slugify(text) {
  return String(text || "")
    .normalize("NFD").replace(/[\u0300-\u036f]/g, "")
    .toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "").slice(0, 48) || "diagram";
}

function clamp(value, min, max) {
  return Math.min(max, Math.max(min, value));
}

function isEditingTarget(target) {
  if (!target) return false;
  const tag = target.tagName;
  return tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || target.isContentEditable;
}

function linesFromText(value) {
  return String(value ?? "").split(/\r?\n/).map((line) => line.trim()).filter((line) => line.length > 0);
}

function validateDiagramForSave(diagram) {
  if (!diagram) return "No diagram open.";
  if (!String(diagram.title).trim()) return "Diagram title cannot be empty.";
  const spec = S.kindMap[diagram.kind];
  if (!spec) return `Unknown diagram type: ${diagram.kind}`;
  if (!String(diagram.id).trim()) return "Diagram id cannot be empty.";
  const allowedElements = new Set(spec.elements.map((e) => e.id));
  const allowedRelations = new Set(spec.relationships.map((r) => r.id));
  const elementIds = new Set();
  for (const el of diagram.elements) {
    if (!el.id.trim()) return "An element has no id.";
    if (elementIds.has(el.id)) return `Duplicate element id: ${el.id}`;
    elementIds.add(el.id);
    if (!allowedElements.has(el.kind)) return `Element «${el.kind}» is not valid in diagram «${spec.label}».`;
    const elSpec = S.elementSpecs[el.kind];
    if (elSpec && elSpec.defaultName && !String(el.name).trim()) return `Element «${elSpec.label}» (${el.id}) has no name.`;
    if (!Number.isFinite(el.x) || !Number.isFinite(el.y)) return `Invalid coordinates for element ${el.id}.`;
    if (!(el.width >= 8) || el.width > 20000 || !(el.height >= 8) || el.height > 20000) return `Invalid size for element ${el.id} (minimum 8).`;
    if (el.parent) {
      if (el.parent === el.id) return `Element ${el.id} cannot be its own child.`;
      if (!diagram.elements.some((c) => c.id === el.parent)) return `Container «${el.parent}» does not exist for element ${el.id}.`;
    }
  }
  const relIds = new Set();
  for (const rel of diagram.relationships) {
    if (!rel.id.trim()) return "A relationship has no id.";
    if (relIds.has(rel.id)) return `Duplicate relationship id: ${rel.id}`;
    relIds.add(rel.id);
    if (!allowedRelations.has(rel.kind)) return `Relationship «${rel.kind}» is not valid in diagram «${spec.label}».`;
    const relSpec = S.relSpecs[rel.kind];
    if (rel.from === rel.to && relSpec && !relSpec.allowSelf) return `Relationship «${relSpec.label}» cannot connect an element to itself.`;
    if (!elementIds.has(rel.from)) return `Source element «${rel.from}» does not exist (${rel.id}).`;
    if (!elementIds.has(rel.to)) return `Target element «${rel.to}» does not exist (${rel.id}).`;
  }
  return null;
}

function snapshotDiagram() {
  return JSON.stringify(S.diagram);
}

function pushUndo(snapshot = snapshotDiagram()) {
  S.undo.push(snapshot);
  if (S.undo.length > 90) S.undo.shift();
  S.redo = [];
  updateUndoButtons();
}

function markDirty() {
  S.dirty = true;
  editSeq += 1;
  updateDirtyUI();
  refreshWarnings();
}

function updateUndoButtons() {
  els.btnUndo.disabled = S.undo.length === 0;
  els.btnRedo.disabled = S.redo.length === 0;
}

function updateDirtyUI() {
  els.dirtyDot.classList.toggle("hidden", !(S.dirty && S.screen === "editor"));
  updateStatus();
}

function syncTopbar() {
  if (!S.diagram) return;
  els.docTitle.value = S.diagram.title;
  els.docTypeBadge.textContent = diagramKindLabel(S.diagram.kind);
}

function updateStatus() {
  if (!S.diagram) {
    els.statusKind.textContent = "";
    els.statusStats.textContent = "";
    els.statusPath.textContent = "";
    return;
  }
  els.statusKind.textContent = diagramKindLabel(S.diagram.kind);
  els.statusStats.textContent = `${S.diagram.elements.length} elements · ${S.diagram.relationships.length} relationships`;
  els.statusPath.textContent = S.filePath || "Not saved";
  const hint = S.connectMode
    ? "Connecting…"
    : S.selection.type === "element"
      ? "Drag to move · handles to resize · circles to connect"
      : S.selection.type === "relationship"
        ? "Relationship selected · drag the handles to bend it · Del to delete"
        : "Drag from the palette · wheel to scroll · Ctrl+wheel to zoom";
  els.statusHint.textContent = hint;
}

function showScreen(name) {
  S.screen = name;
  els.welcome.classList.toggle("hidden", name !== "welcome");
  els.editor.classList.toggle("hidden", name !== "editor");
  updateDirtyUI();
}

// ---------------------------------------------------------------------------
// Theme
// ---------------------------------------------------------------------------

function applyTheme(theme, persist = true) {
  const resolved = theme === "dark" ? "dark" : "light";
  document.documentElement.setAttribute("data-theme", resolved);
  if (!persist) return;
  localStorage.setItem(THEME_KEY, resolved); // paint cache only; settings.json is authoritative
  if (S.store && S.store.theme !== resolved) { S.store.theme = resolved; persistStore(); }
  for (const btn of [els.btnTheme, els.welcomeTheme]) {
    if (!btn) continue;
    btn.innerHTML = icon(resolved === "dark" ? "sun" : "moon", 18);
    btn.title = resolved === "dark" ? "Switch to light theme" : "Switch to dark theme";
  }
}

function toggleTheme() {
  const current = document.documentElement.getAttribute("data-theme");
  applyTheme(current === "dark" ? "light" : "dark");
}

// ---------------------------------------------------------------------------
// Settings (saved in settings.json in the app config folder)
// ---------------------------------------------------------------------------

function loadSettings() {
  syncSettingsControls();
}

function saveSettings() {
  S.store.smartLayout = !!S.settings.smartLayout;
  S.store.countCrossingsAsErrors = !!S.settings.countCrossingsAsErrors;
  persistStore();
}

function syncSettingsControls() {
  els.settingSmart.checked = S.settings.smartLayout;
  els.settingCrossings.checked = S.settings.countCrossingsAsErrors;
}

function smartLayoutOn() {
  return !!S.settings.smartLayout;
}

// Spacing margins use the backend defaults; only the crossing rule is a setting.
function layoutOptions() {
  return { countCrossingsAsErrors: !!S.settings.countCrossingsAsErrors };
}

function rememberPanel(name, open) {
  if (!S.store || !!S.store.panels[name] === open) return;
  S.store.panels = { ...S.store.panels, [name]: open };
  persistStore();
}

// Re-opens the side panel (settings or MCP) that was open at the last exit.
function restorePanels() {
  const panels = S.store.panels || {};
  if (panels.settings) setSettingsPanelOpen(true);
  else if (panels.mcp) setMcpPanelOpen(true);
}

function setSettingsPanelOpen(open) {
  rememberPanel("settings", open);
  if (open) setMcpPanelOpen(false);
  els.settingsPanel.classList.toggle("hidden", !open);
  els.btnSettings.setAttribute("aria-expanded", open ? "true" : "false");
  if (open) syncSettingsControls();
}

function onSettingChange(key, value) {
  S.settings = { ...S.settings, [key]: value };
  saveSettings();
  refreshWarnings();
}

// Asks the backend for the route of one relationship, optionally bent through
// a dropped point. Resolves to the waypoints, or null when no route was found
// (the caller then keeps the user's own points).
async function requestRoute(rel, hint = null) {
  if (!rel || !S.diagram) return null;
  try {
    const points = await api.routeRelationship(S.diagram, rel.id, hint, layoutOptions());
    return points ? points.map((p) => ({ x: p.x, y: p.y })) : null;
  } catch (error) {
    toast(String(error), "error");
    return null;
  }
}

// Routes a relationship in the background and applies the result unless the
// diagram was replaced (undo, open) or the relationship removed meanwhile.
async function routeInBackground(rel, hint = null) {
  const diagram = S.diagram;
  const points = await requestRoute(rel, hint);
  if (!points || S.diagram !== diagram || !diagram.relationships.includes(rel)) return;
  rel.waypoints = points;
  markDirty();
  renderInspector();
  renderCanvas();
  scheduleMdRefresh();
}

// ---------------------------------------------------------------------------
// Toasts & modals
// ---------------------------------------------------------------------------

function toast(message, type = "info") {
  const node = document.createElement("div");
  node.className = `toast ${type}`;
  const iconName = type === "success" ? "check" : type === "error" ? "alert" : "info";
  node.innerHTML = `<span class="t-icon">${icon(iconName, 17)}</span><span>${esc(message)}</span>`;
  els.toastRoot.appendChild(node);
  setTimeout(() => {
    node.classList.add("out");
    setTimeout(() => node.remove(), 220);
  }, type === "error" ? 4600 : 3000);
}

function openModal(innerHtml, { onClose } = {}) {
  const backdrop = document.createElement("div");
  backdrop.className = "modal-backdrop";
  backdrop.innerHTML = innerHtml;
  let closed = false;
  const entry = {
    backdrop,
    close(reason = "close") {
      if (closed) return;
      closed = true;
      backdrop.remove();
      const index = modalStack.indexOf(entry);
      if (index >= 0) modalStack.splice(index, 1);
      if (onClose) onClose(reason);
    },
  };
  backdrop.addEventListener("mousedown", (event) => {
    if (event.target === backdrop) entry.close("backdrop");
  });
  els.modalRoot.appendChild(backdrop);
  modalStack.push(entry);
  applyIcons(backdrop);
  return entry;
}

function closeTopModal(reason = "escape") {
  const top = modalStack[modalStack.length - 1];
  if (top) top.close(reason);
}

// ---------------------------------------------------------------------------
// Welcome screen & recent files
// ---------------------------------------------------------------------------

function welcomeCardIcon(kind) {
  const map = {
    class: "rows", object: "square", component: "hexagon", composite: "layers",
    package: "folder", deployment: "grid", profile: "sparkles", usecase: "circle",
    activity: "branch", state: "refresh", sequence: "arrow", communication: "chat",
    "interaction-overview": "diagram", timing: "waveform",
    "c4-context": "square", "c4-container": "square", "c4-component": "hexagon",
    "c4-code": "rows", dag: "branch", dfd: "arrow", graph: "grid",
  };
  return map[kind] || "diagram";
}

function renderWelcome() {
  const diagrams = S.catalog?.diagrams || [];
  els.welcomeGrid.innerHTML = diagrams.map((spec) => `
    <article class="dcard" data-kind="${spec.id}">
      <div class="dcard-thumb">${welcomeThumb(spec.id)}</div>
      <div class="dcard-head">
        <span class="dcard-title">${esc(spec.label)}</span>
        <span class="dcard-icon">${icon(welcomeCardIcon(spec.id), 15)}</span>
      </div>
      <p class="dcard-desc">${esc(spec.description)}</p>
      <div class="dcard-actions">
        <button class="btn btn-outline btn-small" data-new-kind="${spec.id}">New</button>
        <button class="btn btn-primary btn-small" data-example-kind="${spec.id}">Example</button>
      </div>
    </article>`).join("");
}

function readRecents() {
  return (S.store?.recents || []).filter((item) => item && item.path);
}

function writeRecents(list) {
  if (!S.store) return;
  S.store.recents = list.slice(0, MAX_RECENTS);
  persistStore();
}

function rememberRecent() {
  if (!S.filePath || !S.diagram) return;
  const list = readRecents().filter((item) => item.path !== S.filePath);
  list.unshift({
    path: S.filePath,
    title: S.diagram.title || fileNameOf(S.filePath),
    kind: S.diagram.kind,
    label: diagramKindLabel(S.diagram.kind),
  });
  writeRecents(list);
}

function renderRecent() {
  const list = readRecents();
  if (!list.length) {
    els.recentSection.classList.add("hidden");
    els.recentList.innerHTML = "";
    return;
  }
  els.recentSection.classList.remove("hidden");
  els.recentList.innerHTML = list.map((item) => `
    <button class="recent-chip" data-recent-path="${esc(item.path)}" title="${esc(item.path)}">
      <span class="dcard-icon">${icon("file", 15)}</span>
      <span class="recent-body">
        <span class="recent-title">${esc(item.title)}</span>
        <span class="recent-meta">
          <span class="recent-type">${esc(item.label || diagramKindLabel(item.kind))}</span>
          <span class="recent-path">${esc(fileNameOf(item.path))}</span>
        </span>
      </span>
    </button>`).join("");
}

async function openRecent(path) {
  try {
    const opened = await api.openDocument(path);
    loadIntoEditor({
      diagram: opened.diagram, markdown: opened.markdown, path: opened.path || path, dirty: false,
      modifiedMs: opened.modifiedMs ?? null,
    });
    rememberRecent();
  } catch (error) {
    writeRecents(readRecents().filter((item) => item.path !== path));
    renderRecent();
    toast(`Unable to open file: ${String(error)}`, "error");
  }
}

// ---------------------------------------------------------------------------
// Palette
// ---------------------------------------------------------------------------

function renderPalette() {
  const spec = currentSpec();
  if (!spec) {
    els.paletteElements.innerHTML = "";
    els.paletteRelations.innerHTML = "";
    return;
  }
  els.elementCountBadge.textContent = `${spec.elements.length} available`;
  els.paletteElements.innerHTML = spec.elements.map((entry) => {
    const es = S.elementSpecs[entry.id] || entry;
    if (!es || !es.id) return "";
    return `<button class="pal-item" draggable="true" data-add-kind="${es.id}" title="Drag onto the canvas or click to add: ${esc(es.label)}">
      <span class="pi-icon">${paletteGlyph(es.id)}</span>
      <span>${esc(es.label)}</span>
    </button>`;
  }).join("");
  renderRelationsPalette();
}

function renderRelationsPalette() {
  const spec = currentSpec();
  if (!spec) return;
  els.paletteRelations.innerHTML = spec.relationships.map((entry) => {
    const rs = S.relSpecs[entry.id] || entry;
    if (!rs || !rs.id) return "";
    const active = S.activeRelKind === entry.id;
    return `<button class="rel-item${active ? " active" : ""}" data-rel-kind="${rs.id}" title="${esc(rs.label)}: click, then connect two elements">
      ${relationshipGlyph(rs.id)}<span>${esc(rs.label)}</span>
    </button>`;
  }).join("");
}

function activateRelation(kind) {
  if (!S.relSpecs[kind]) return;
  if (S.connectMode && S.connectMode.kind === kind) {
    cancelConnect();
    renderRelationsPalette();
    return;
  }
  S.connectMode = null;
  S.activeRelKind = kind;
  S.connectMode = { kind, sourceId: null };
  updateConnectBanner();
  renderRelationsPalette();
  updateStatus();
  requestRender();
}

// ---------------------------------------------------------------------------
// File flows
// ---------------------------------------------------------------------------

function defaultDocumentName() {
  const base = S.filePath ? baseNameOf(S.filePath) : slugify(S.diagram?.title || "diagram");
  return `${base || "diagram"}.md`;
}

function hideMdError() {
  els.mdError.classList.add("hidden");
  els.mdError.textContent = "";
}

function showMdError(message) {
  els.mdError.textContent = String(message);
  els.mdError.classList.remove("hidden");
}

function loadIntoEditor({ diagram, markdown, path = null, dirty = false, modifiedMs = null }) {
  S.diagram = normalizeDiagram(diagram);
  S.labelAnchors = new Map();
  S.lastMarkdown = markdown || "";
  S.filePath = path;
  S.dirty = dirty;
  S.selection = { type: "diagram", id: null };
  S.undo = [];
  S.redo = [];
  S.mdDirty = false;
  S.connectMode = null;
  S.connectPointer = null;
  S.hoverTargetId = null;
  S.interaction = null;
  S.draggingPaletteKind = null;
  S.activeRelKind = currentSpec()?.defaultRelationship || null;
  S.activeTab = "props";
  hideMdError();
  els.mdEditor.value = S.lastMarkdown;
  els.mdEditor.scrollTop = 0;
  setActiveTab("props", { refresh: false });
  showScreen("editor");
  syncTopbar();
  renderPalette();
  renderInspector();
  updateConnectBanner();
  updateDirtyUI();
  updateUndoButtons();
  refreshWarnings();
  fitView();
  if (path) startWatch(path, modifiedMs);
  else stopWatch();
  api.mcpAttach().catch(() => {});
}

function confirmUnsaved() {
  return new Promise((resolve) => {
    let settled = false;
    const finish = (value) => {
      if (settled) return;
      settled = true;
      resolve(value);
    };
    const modal = openModal(`
      <div class="modal modal-sm" role="dialog" aria-modal="true" aria-labelledby="confirm-title">
        <div class="modal-head">
          <div>
            <h2 id="confirm-title">Unsaved changes</h2>
            <p>The current diagram has unsaved changes.</p>
          </div>
        </div>
        <div class="modal-body confirm-body">
          Do you want to save changes to <strong>${esc(S.diagram?.title || "this diagram")}</strong> before continuing?
        </div>
        <div class="modal-foot">
          <button class="btn btn-ghost" data-choice="cancel">Cancel</button>
          <span class="spacer"></span>
          <button class="btn btn-outline" data-choice="discard">Don't save</button>
          <button class="btn btn-primary" data-choice="save">Save</button>
        </div>
      </div>`, { onClose: () => finish("cancel") });
    modal.backdrop.querySelectorAll("[data-choice]").forEach((btn) => {
      btn.addEventListener("click", () => {
        const choice = btn.dataset.choice;
        finish(choice);
        modal.close("choice");
      });
    });
  });
}

async function openNew(kind, { example = false } = {}) {
  if (!S.kindMap[kind]) return;
  if (S.screen === "editor" && S.dirty) {
    const choice = await confirmUnsaved();
    if (choice === "cancel") return;
    if (choice === "save") {
      const ok = await saveFileFlow();
      if (!ok) return;
    }
  }
  try {
    let diagram, markdown = null, path = null;
    if (example) {
      const result = await api.getExample(kind);
      diagram = result.diagram;
      markdown = result.markdown;
    } else {
      diagram = await api.newDiagram(kind, null);
      markdown = await api.encodeMarkdown(diagram);
    }
    loadIntoEditor({ diagram, markdown, path, dirty: false });
    if (example) toast(`Example «${diagram.title}» loaded: customize it and save it as .md`, "info");
  } catch (error) {
    toast(String(error), "error");
  }
}

async function openPath(path) {
  try {
    const opened = await api.openDocument(path);
    loadIntoEditor({
      diagram: opened.diagram, markdown: opened.markdown, path: opened.path || path, dirty: false,
      modifiedMs: opened.modifiedMs ?? null,
    });
    rememberRecent();
    toast(`Opened ${fileNameOf(path)}`, "success");
  } catch (error) {
    toast(String(error), "error");
  }
}

async function openFileFlow() {
  if (S.screen === "editor" && S.dirty) {
    const choice = await confirmUnsaved();
    if (choice === "cancel") return;
    if (choice === "save") {
      const ok = await saveFileFlow();
      if (!ok) return;
    }
  }
  let path = null;
  try {
    path = await chooseOpenPath();
  } catch (error) {
    toast(String(error), "error");
    return;
  }
  if (path) await openPath(path);
}

// ---------------------------------------------------------------------------
// Mermaid import: pasted source or a .mmd/.md file, opened as an unsaved diagram
// ---------------------------------------------------------------------------

function openImportModal() {
  const modal = openModal(`
    <div class="modal modal-lg" role="dialog" aria-modal="true" aria-labelledby="import-title">
      <div class="modal-head">
        <div>
          <h2 id="import-title">Import Mermaid</h2>
          <p>Paste a Mermaid diagram (flowchart, sequence, class, state or C4) or a Markdown document with mermaid blocks. The result opens as a new unsaved diagram.</p>
        </div>
        <button class="icon-btn" data-modal-close title="Close">${icon("close", 18)}</button>
      </div>
      <div class="modal-body">
        <textarea id="import-source" class="import-source" spellcheck="false" aria-label="Mermaid source" placeholder="flowchart LR\n  A[Start] --> B{Ready?}"></textarea>
        <div class="import-results hidden" id="import-results"></div>
      </div>
      <div class="modal-foot">
        <button class="btn btn-ghost" id="import-file">${icon("folder", 15)}<span>Choose file…</span></button>
        <span class="spacer"></span>
        <button class="btn btn-ghost" data-modal-close>Cancel</button>
        <button class="btn btn-primary" id="import-run">${icon("code", 15)}<span>Import</span></button>
      </div>
    </div>`);
  const source = modal.backdrop.querySelector("#import-source");
  const results = modal.backdrop.querySelector("#import-results");

  const handleReport = async (report) => {
    results.innerHTML = "";
    results.classList.remove("hidden");
    const fatal = report.issues.filter((issue) => issue.fatal);
    const warnings = report.issues.filter((issue) => !issue.fatal);
    if (report.diagrams.length === 0) {
      toast(`Nothing imported (${fatal.length} error${fatal.length === 1 ? "" : "s"})`, "error");
    }
    if (report.diagrams.length === 1 && fatal.length === 0) {
      await openImported(modal, report.diagrams[0].diagram);
      return;
    }
    if (report.diagrams.length > 0) {
      const title = document.createElement("p");
      title.textContent = "Choose the diagram to open:";
      results.appendChild(title);
      report.diagrams.forEach((item) => {
        const button = document.createElement("button");
        button.className = "btn btn-outline import-choice";
        button.textContent = item.label;
        button.addEventListener("click", () => openImported(modal, item.diagram));
        results.appendChild(button);
      });
    }
    [...fatal, ...warnings].forEach((issue) => {
      const line = document.createElement("p");
      line.className = issue.fatal ? "import-error" : "import-warning";
      line.textContent = `${issue.fatal ? "Error" : "Warning"} in «${issue.block}», line ${issue.line}: ${issue.message}`;
      results.appendChild(line);
    });
  };

  modal.backdrop.querySelector("#import-run").addEventListener("click", async () => {
    const text = source.value.trim();
    if (!text) {
      toast("Paste a Mermaid diagram first", "error");
      return;
    }
    try {
      await handleReport(await api.importMermaid(text, text.includes("```")));
    } catch (error) {
      toast(String(error), "error");
    }
  });

  modal.backdrop.querySelector("#import-file").addEventListener("click", async () => {
    try {
      const path = await chooseImportPath();
      if (path) await handleReport(await api.importMermaidFile(path));
    } catch (error) {
      toast(String(error), "error");
    }
  });
  source.focus();
}

async function openImported(modal, diagram) {
  if (S.screen === "editor" && S.dirty) {
    const choice = await confirmUnsaved();
    if (choice === "cancel") return;
    if (choice === "save") {
      const ok = await saveFileFlow();
      if (!ok) return;
    }
  }
  try {
    const markdown = await api.encodeMarkdown(diagram);
    loadIntoEditor({ diagram, markdown, path: null, dirty: true });
    modal.close();
    toast(`Imported «${diagram.title}» (unsaved)`, "success");
  } catch (error) {
    toast(String(error), "error");
  }
}

async function saveFileFlow(forceDialog = false) {
  if (!S.diagram) return false;
  const error = validateDiagramForSave(S.diagram);
  if (error) {
    toast(error, "error");
    if (error.includes("title")) els.docTitle.focus();
    return false;
  }
  let path = forceDialog || !S.filePath ? null : S.filePath;
  if (!path) {
    try {
      path = await chooseSavePath(defaultDocumentName(), "document");
    } catch (dialogError) {
      toast(String(dialogError), "error");
      return false;
    }
    if (!path) return false;
  }
  const seqBeforeSave = editSeq;
  try {
    const saved = await api.saveDocument(path, S.diagram);
    S.filePath = saved.path;
    S.lastMarkdown = saved.markdown;
    if (editSeq === seqBeforeSave) S.dirty = false;
    if (S.activeTab === "markdown" && !S.mdDirty) els.mdEditor.value = saved.markdown;
    startWatch(saved.path, saved.modifiedMs ?? null);
    rememberRecent();
    updateDirtyUI();
    updateStatus();
    toast(`Saved to ${fileNameOf(saved.path)}`, "success");
    return true;
  } catch (saveError) {
    toast(String(saveError), "error");
    return false;
  }
}

async function goHome() {
  if (S.dirty) {
    const choice = await confirmUnsaved();
    if (choice === "cancel") return;
    if (choice === "save") {
      const ok = await saveFileFlow();
      if (!ok) return;
    }
  }
  stopWatch();
  api.mcpDetach().catch(() => {});
  setMcpPanelOpen(false);
  S.diagram = null;
  S.selection = { type: "diagram", id: null };
  S.filePath = null;
  S.dirty = false;
  S.undo = [];
  S.redo = [];
  S.connectMode = null;
  S.mdDirty = false;
  S.interaction = null;
  S.activeTab = "props";
  setActiveTab("props", { refresh: false });
  refreshWarnings();
  setWarningsOpen(false);
  renderRecent();
  showScreen("welcome");
  updateUndoButtons();
}

function openNewModal() {
  const cards = (S.catalog?.diagrams || []).map((spec) => `
    <button class="new-card" data-modal-kind="${spec.id}">
      <strong>${icon(welcomeCardIcon(spec.id), 15)}${esc(spec.label)}</strong>
      <span>${esc(spec.description)}</span>
    </button>`).join("");
  const modal = openModal(`
    <div class="modal" role="dialog" aria-modal="true" aria-labelledby="new-title">
      <div class="modal-head">
        <div>
          <h2 id="new-title">New diagram</h2>
          <p>Choose one of the 21 diagram types (UML 2.5, C4, DAG, DFD and graphs): you can add elements from the palette.</p>
        </div>
        <button class="icon-btn" data-modal-close title="Close">${icon("close", 18)}</button>
      </div>
      <div class="modal-body"><div class="new-grid">${cards}</div></div>
    </div>`);
  modal.backdrop.querySelector("[data-modal-close]")?.addEventListener("click", () => modal.close());
  modal.backdrop.querySelectorAll("[data-modal-kind]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const kind = btn.dataset.modalKind;
      modal.close("pick");
      openNew(kind, { example: false });
    });
  });
}

// ---------------------------------------------------------------------------
// Canvas rendering
// ---------------------------------------------------------------------------

const SVG_DEFS = `<defs>
  <filter id="el-shadow" x="-20%" y="-20%" width="140%" height="150%">
    <feDropShadow dx="0" dy="2" stdDeviation="2.1" flood-color="#0f172a" flood-opacity="0.13"/>
  </filter>
  <filter id="el-shadow-lift" x="-25%" y="-25%" width="150%" height="160%">
    <feDropShadow dx="0" dy="7" stdDeviation="5" flood-color="#0f172a" flood-opacity="0.22"/>
  </filter>
  <filter id="el-shadow-soft" x="-25%" y="-25%" width="150%" height="160%">
    <feDropShadow dx="0" dy="1" stdDeviation="1.3" flood-color="#0f172a" flood-opacity="0.1"/>
  </filter>
</defs>`;

function canvasSize() {
  const rect = els.canvasWrap.getBoundingClientRect();
  return { w: Math.max(1, rect.width), h: Math.max(1, rect.height) };
}

function screenToWorld(clientX, clientY) {
  const rect = els.canvasWrap.getBoundingClientRect();
  return {
    x: S.view.x + (clientX - rect.left) / S.view.zoom,
    y: S.view.y + (clientY - rect.top) / S.view.zoom,
  };
}

function requestRender() {
  if (renderQueued) return;
  renderQueued = true;
  requestAnimationFrame(() => {
    renderQueued = false;
    renderCanvas();
  });
}

function defaultLabelsMap() {
  const map = {};
  for (const [id, spec] of Object.entries(S.relSpecs)) {
    if (spec.defaultLabel) map[id] = spec.defaultLabel;
  }
  return map;
}

function updateZoomLabel() {
  els.zoomLabel.textContent = `${Math.round(S.view.zoom * 100)}%`;
}

function renderCanvas() {
  if (!els.canvas) return;
  const { w, h } = canvasSize();
  const zoom = S.view.zoom;
  els.canvas.setAttribute("viewBox", `${S.view.x} ${S.view.y} ${w / zoom} ${h / zoom}`);
  els.canvasWrap.style.backgroundSize = `${22 * zoom}px ${22 * zoom}px`;
  els.canvasWrap.style.backgroundPosition = `${-S.view.x * zoom}px ${-S.view.y * zoom}px`;
  updateZoomLabel();
  const diagram = S.diagram;
  if (!diagram) {
    els.canvas.innerHTML = SVG_DEFS;
    return;
  }
  const seqLayout = diagram.kind === "sequence" ? sequenceLayout(diagram) : null;
  const ctx = {
    selected: S.selection,
    defaultLabels: defaultLabelsMap(),
    sequenceLayout: seqLayout,
    diagram,
  };
  const back = diagram.elements
    .filter((el) => BACK_LAYER_KINDS.has(el.kind) || isLifeline(el))
    .sort((a, b) => (b.width * b.height) - (a.width * a.height));
  // Containers (elements holding children) sit under the edges, outer first,
  // so their opaque fill never hides routes drawn inside them.
  const parentIds = new Set(diagram.elements.map((el) => el.parent).filter(Boolean));
  const depthOf = (el) => {
    let depth = 0;
    let parent = el.parent;
    while (parent && depth <= diagram.elements.length) {
      depth += 1;
      parent = diagram.elements.find((other) => other.id === parent)?.parent;
    }
    return depth;
  };
  const front = diagram.elements.filter((el) => !BACK_LAYER_KINDS.has(el.kind));
  const containers = front.filter((el) => parentIds.has(el.id))
    .map((el, index) => ({ el, index, depth: depthOf(el) }))
    .sort((a, b) => a.depth - b.depth || a.index - b.index)
    .map((entry) => entry.el);
  const leaves = front.filter((el) => !parentIds.has(el.id));
  const labelAnchors = S.labelAnchors;
  const edgeCtx = { ...ctx, skipLabels: true, labelAnchors };
  let markup = SVG_DEFS;
  markup += `<g class="layer-back">${back.map((el) => decorateNodeMarkup(el, elementBackMarkup(el, ctx))).join("")}</g>`;
  markup += `<g class="layer-containers">${containers.map((el) => decorateNodeMarkup(el, elementFrontMarkup(el, ctx))).join("")}</g>`;
  markup += `<g class="layer-edges">${diagram.relationships.map((rel) => decorateEdgeMarkup(rel, relationshipMarkup(rel, diagram, edgeCtx))).join("")}</g>`;
  markup += `<g class="layer-nodes">${leaves.map((el) => decorateNodeMarkup(el, elementFrontMarkup(el, ctx))).join("")}</g>`;
  markup += `<g class="layer-labels">${diagram.relationships.map((rel) => relationshipLabelMarkup(rel, diagram, { ...ctx, labelAnchors })).join("")}</g>`;
  markup += `<g class="layer-marks">${lockBadgesMarkup()}</g>`;
  markup += selectionOverlayMarkup();
  els.canvas.innerHTML = markup;
  els.emptyHint.classList.toggle("hidden", diagram.elements.length > 0);
}

// Adds lock / warning state classes to the root node or edge group of a markup fragment.
function addRootClasses(markup, classes) {
  if (!classes.length) return markup;
  return markup.replace(/class="(uml-(?:node|edge))/, `class="$1 ${classes.join(" ")}`);
}

function decorateNodeMarkup(el, markup) {
  const classes = [];
  if (el.locked) classes.push("is-locked");
  if (S.warnings.elements.has(el.id)) classes.push("is-warning");
  return addRootClasses(markup, classes);
}

function decorateEdgeMarkup(rel, markup) {
  const classes = [];
  if (S.warnings.relationships.has(rel.id)) classes.push("is-warning");
  if (S.selection.type === "relationship" && S.selection.id === rel.id && canEditWaypoints(rel)) {
    classes.push("is-waypoint-edit");
  }
  return addRootClasses(markup, classes);
}

function lockBadgesMarkup() {
  let out = "";
  for (const el of S.diagram.elements) {
    if (!el.locked || BACK_LAYER_KINDS.has(el.kind)) continue;
    const r = selectionRect(el);
    const x = r.x + r.w - 9;
    const y = r.y - 9;
    out += `<g class="lock-badge" transform="translate(${x} ${y}) scale(0.6)" data-lock-id="${esc(el.id)}">`
      + `<rect x="0" y="0" width="24" height="24" rx="7"/>`
      + `<path d="M9 11V8a3 3 0 0 1 6 0v3"/><path d="M6 11h12v9H6z"/></g>`;
  }
  return out;
}

function selectionOverlayMarkup() {
  const zoom = S.view.zoom;
  let out = "";
  const sel = S.selection;
  if (sel.type === "element" && S.diagram) {
    const el = elementById(S.diagram, sel.id);
    if (el) {
      const r = selectionRect(el);
      const p = 4 / zoom;
      out += `<rect class="sel-outline" x="${r.x - p}" y="${r.y - p}" width="${r.w + 2 * p}" height="${r.h + 2 * p}" rx="8"/>`;
      if (!isLifeline(el) && !el.locked) {
        const hs = 4.2 / zoom;
        const handles = [
          [r.x, r.y, "nw"], [r.x + r.w / 2, r.y, "n"], [r.x + r.w, r.y, "ne"],
          [r.x + r.w, r.y + r.h / 2, "e"], [r.x + r.w, r.y + r.h, "se"],
          [r.x + r.w / 2, r.y + r.h, "s"], [r.x, r.y + r.h, "sw"], [r.x, r.y + r.h / 2, "w"],
        ];
        for (const [hx, hy, dir] of handles) {
          out += `<rect class="sel-handle" data-handle="${dir}" x="${hx - hs}" y="${hy - hs}" width="${hs * 2}" height="${hs * 2}" rx="${hs * 0.35}"/>`;
        }
      }
      const pr = 4.8 / zoom;
      const ports = [
        [r.x + r.w / 2, r.y, "n"], [r.x + r.w, r.y + r.h / 2, "e"],
        [r.x + r.w / 2, r.y + r.h, "s"], [r.x, r.y + r.h / 2, "w"],
      ];
      for (const [px, py, dir] of ports) {
        out += `<circle class="port-handle" data-port="${dir}" cx="${px}" cy="${py}" r="${pr}"><title>Drag to connect</title></circle>`;
      }
    }
  }
  if (sel.type === "relationship") out += waypointHandlesMarkup();
  if (S.connectMode) {
    const src = S.connectMode.sourceId ? elementById(S.diagram, S.connectMode.sourceId) : null;
    if (src) {
      const r = selectionRect(src);
      const p = 5 / zoom;
      out += `<rect class="connect-source-ring" x="${r.x - p}" y="${r.y - p}" width="${r.w + 2 * p}" height="${r.h + 2 * p}" rx="9"/>`;
    }
    const target = S.hoverTargetId ? elementById(S.diagram, S.hoverTargetId) : null;
    if (target && src && target.id !== src.id) {
      const r = selectionRect(target);
      const p = 5 / zoom;
      out += `<rect class="connect-target-hover" x="${r.x - p}" y="${r.y - p}" width="${r.w + 2 * p}" height="${r.h + 2 * p}" rx="9"/>`;
    }
    if (src && S.connectPointer) {
      const start = anchorPoint(src, S.connectPointer);
      let end = S.connectPointer;
      if (target && target.id !== src.id) end = anchorPoint(target, start);
      out += `<line class="edge-temp" x1="${start.x}" y1="${start.y}" x2="${end.x}" y2="${end.y}"/>`;
      out += `<circle cx="${end.x}" cy="${end.y}" r="${4 / zoom}" fill="var(--c-accent)"/>`;
    }
  }
  return out;
}

function updateConnectBanner() {
  const banner = els.connectBanner;
  if (!S.connectMode) {
    banner.classList.add("hidden");
    banner.innerHTML = "";
    els.canvasWrap.classList.remove("connecting");
    return;
  }
  banner.classList.remove("hidden");
  els.canvasWrap.classList.add("connecting");
  const label = relationLabel(S.connectMode.kind);
  let text;
  if (!S.connectMode.sourceId) text = `Create «${label}»: select the source element`;
  else if (S.connectMode.drag) text = `Create «${label}»: drop onto the target element`;
  else text = `Create «${label}»: select the target element`;
  banner.innerHTML = `<span class="cb-dot"></span><span>${esc(text)}</span><button class="btn btn-ghost btn-small" id="connect-cancel">Cancel</button>`;
}

function cancelConnect() {
  S.connectMode = null;
  S.connectPointer = null;
  S.hoverTargetId = null;
  updateConnectBanner();
  updateStatus();
  requestRender();
}

function hitTestElement(point, { excludeId = null } = {}) {
  if (!S.diagram) return null;
  const elements = S.diagram.elements;
  for (let i = elements.length - 1; i >= 0; i--) {
    const el = elements[i];
    if (BACK_LAYER_KINDS.has(el.kind)) continue;
    if (excludeId && el.id === excludeId) continue;
    const r = selectionRect(el);
    if (point.x >= r.x - 4 && point.x <= r.x + r.w + 4 && point.y >= r.y - 4 && point.y <= r.y + r.h + 4) return el;
  }
  return null;
}

function findTimingLaneAt(point) {
  if (!S.diagram) return null;
  return S.diagram.elements.find((el) => el.kind === "timing_lifeline"
    && point.x >= el.x && point.x <= el.x + el.width
    && point.y >= el.y && point.y <= el.y + el.height) || null;
}

function placeTimingStateInLane(state, lane, preferredX = state.x) {
  const minX = lane.x + 150;
  const maxX = Math.max(lane.x + 6, lane.x + lane.width - state.width - 6);
  state.parent = lane.id;
  state.x = Math.round(Math.min(Math.max(preferredX, Math.min(minX, maxX)), maxX));
  state.y = Math.round(lane.y + (lane.height - state.height) / 2);
}

// ---------------------------------------------------------------------------
// View: zoom, pan, fit
// ---------------------------------------------------------------------------

function fitView() {
  const { w, h } = canvasSize();
  if (!S.diagram || !S.diagram.elements.length) {
    S.view = { x: -w / 2, y: -h / 2, zoom: 1 };
    renderCanvas();
    return;
  }
  const bounds = diagramBounds(S.diagram);
  if (!bounds) {
    S.view = { x: -w / 2, y: -h / 2, zoom: 1 };
    renderCanvas();
    return;
  }
  const pad = 72;
  const zoom = clamp(
    Math.min((w - pad * 2) / Math.max(bounds.width, 1), (h - pad * 2) / Math.max(bounds.height, 1)),
    0.2, 1.35,
  );
  const cx = bounds.x + bounds.width / 2;
  const cy = bounds.y + bounds.height / 2;
  S.view = { zoom, x: cx - w / (2 * zoom), y: cy - h / (2 * zoom) };
  renderCanvas();
}

function zoomAt(clientX, clientY, factor) {
  const rect = els.canvasWrap.getBoundingClientRect();
  const before = screenToWorld(clientX, clientY);
  const zoom = clamp(S.view.zoom * factor, 0.2, 3.5);
  S.view.zoom = zoom;
  S.view.x = before.x - (clientX - rect.left) / zoom;
  S.view.y = before.y - (clientY - rect.top) / zoom;
  renderCanvas();
}

function zoomBy(factor) {
  const rect = els.canvasWrap.getBoundingClientRect();
  zoomAt(rect.left + rect.width / 2, rect.top + rect.height / 2, factor);
}

function zoomTo100() {
  const rect = els.canvasWrap.getBoundingClientRect();
  const cx = rect.left + rect.width / 2;
  const cy = rect.top + rect.height / 2;
  zoomAt(cx, cy, 1 / S.view.zoom);
}

// ---------------------------------------------------------------------------
// Selection & diagram mutations
// ---------------------------------------------------------------------------

function selectElement(id) {
  S.selection = { type: "element", id };
  renderInspector();
  updateStatus();
  renderCanvas();
}

function selectRelationship(id) {
  S.selection = { type: "relationship", id };
  renderInspector();
  updateStatus();
  renderCanvas();
}

function selectDiagram() {
  S.selection = { type: "diagram", id: null };
  renderInspector();
  updateStatus();
  renderCanvas();
}

function updateInspectorGeometry(el) {
  const set = (id, value) => {
    const input = document.getElementById(id);
    if (input && document.activeElement !== input) input.value = Math.round(value * 100) / 100;
  };
  set("f-x", el.x);
  set("f-y", el.y);
  set("f-w", el.width);
  set("f-h", el.height);
}

async function addElement(kind, drop = null, { bypassGuard = false } = {}) {
  if (!S.diagram) return null;
  const spec = currentSpec();
  const es = S.elementSpecs[kind];
  if (!spec || !es || !spec.elements.some((e) => e.id === kind)) return null;
  const { w, h } = canvasSize();
  const zoom = S.view.zoom;
  const cx = S.view.x + w / (2 * zoom);
  const cy = S.view.y + h / (2 * zoom);
  let x, y, parent = null;
  if (drop) {
    x = drop.x - es.width / 2;
    y = drop.y - es.height / 2;
  } else {
    const offset = (S.diagram.elements.length % 6) * 18;
    x = cx - es.width / 2 + offset;
    y = cy - es.height / 2 + offset;
  }
  if (S.diagram.kind === "sequence" && (kind === "lifeline" || kind.endsWith("_lifeline")) && kind !== "timing_lifeline") {
    const lifelines = S.diagram.elements.filter(isLifeline);
    if (lifelines.length) {
      const right = Math.max(...lifelines.map((el) => el.x + el.width));
      x = right + 36;
      y = lifelines[0].y;
    } else {
      y = 60;
    }
  }
  if (kind === "timing_state") {
    const lanes = S.diagram.elements.filter((el) => el.kind === "timing_lifeline");
    if (lanes.length) {
      let lane = drop ? findTimingLaneAt(drop) : null;
      if (!lane) lane = lanes[0];
      parent = lane.id;
      if (!drop) {
        const siblings = S.diagram.elements.filter((e) => e.kind === "timing_state" && e.parent === lane.id);
        const right = siblings.length ? Math.max(...siblings.map((e) => e.x + e.width + 14)) : lane.x + 170;
        x = right;
      }
      y = lane.y + (lane.height - es.height) / 2;
      if (x + es.width > lane.x + lane.width - 6) x = lane.x + lane.width - es.width - 6;
      if (x < lane.x + 150) x = lane.x + 150;
    }
  }
  if (kind === "timing_lifeline" && !drop) {
    const lanes = S.diagram.elements.filter((e) => e.kind === "timing_lifeline");
    if (lanes.length) {
      const bottom = Math.max(...lanes.map((e) => e.y + e.height));
      x = lanes[0].x;
      y = bottom + 34;
    }
  }
  // Free placement: new nodes never land on top of existing ones (Alt bypasses).
  // The backend keeps background layers and ports where they were dropped.
  const autoPlace = !bypassGuard && !parent
    && S.diagram.kind !== "sequence" && S.diagram.kind !== "timing";
  if (autoPlace) {
    try {
      const free = await api.findFreePosition(
        S.diagram, kind, es.width, es.height, Math.round(x), Math.round(y), layoutOptions(),
      );
      x = free.x;
      y = free.y;
    } catch (error) {
      toast(String(error), "error");
    }
    if (!S.diagram) return null;
  }
  pushUndo();
  const existing = new Set(S.diagram.elements.map((el) => el.id));
  const id = uniqueId(kind, existing);
  const el = {
    id, kind, name: es.defaultName || "",
    x: Math.round(x), y: Math.round(y),
    width: es.width, height: es.height,
    stereotype: null, attributes: [], methods: [], color: null, parent, locked: false, props: {},
  };
  S.diagram.elements.push(el);
  S.selection = { type: "element", id };
  markDirty();
  renderInspector();
  updateStatus();
  renderCanvas();
  scheduleMdRefresh();
  return el;
}

function createRelationship(kind, fromId, toId) {
  if (!S.diagram) return null;
  const relSpec = S.relSpecs[kind];
  const spec = currentSpec();
  if (!relSpec || !spec || !spec.relationships.some((r) => r.id === kind)) return null;
  if (fromId === toId && !relSpec.allowSelf) {
    toast(`«${relSpec.label}» does not allow self-connections`, "error");
    return null;
  }
  const from = elementById(S.diagram, fromId);
  const to = elementById(S.diagram, toId);
  if (!from || !to) return null;
  pushUndo();
  const existing = new Set(S.diagram.relationships.map((rel) => rel.id));
  const id = uniqueId(kind.startsWith("message_") ? "msg" : kind, existing);
  let order = null;
  if (kind.startsWith("message_")) {
    const maxOrder = S.diagram.relationships
      .filter((r) => r.kind.startsWith("message_"))
      .reduce((max, r) => Math.max(max, r.order ?? 0), 0);
    order = maxOrder + 1;
  }
  const rel = {
    id, kind, from: fromId, to: toId,
    label: null, sourceMultiplicity: null, targetMultiplicity: null,
    stereotype: null, order, waypoints: [], props: {},
  };
  S.diagram.relationships.push(rel);
  if (smartLayoutOn()) routeInBackground(rel);
  S.connectMode = null;
  S.connectPointer = null;
  S.hoverTargetId = null;
  S.selection = { type: "relationship", id };
  updateConnectBanner();
  markDirty();
  renderInspector();
  updateStatus();
  renderCanvas();
  scheduleMdRefresh();
  return rel;
}

function deleteSelected() {
  if (!S.diagram) return;
  const sel = S.selection;
  if (sel.type === "element") {
    const el = elementById(S.diagram, sel.id);
    if (!el) return;
    const removeIds = new Set([sel.id]);
    if (el.kind === "timing_lifeline") {
      for (const item of S.diagram.elements) {
        if (item.kind === "timing_state" && item.parent === sel.id) removeIds.add(item.id);
      }
    }
    pushUndo();
    S.diagram.elements = S.diagram.elements.filter((item) => !removeIds.has(item.id));
    S.diagram.relationships = S.diagram.relationships.filter((rel) => !removeIds.has(rel.from) && !removeIds.has(rel.to));
    for (const item of S.diagram.elements) if (removeIds.has(item.parent)) item.parent = null;
    S.selection = { type: "diagram", id: null };
  } else if (sel.type === "relationship") {
    const rel = S.diagram.relationships.find((item) => item.id === sel.id);
    if (!rel) return;
    pushUndo();
    S.diagram.relationships = S.diagram.relationships.filter((item) => item.id !== sel.id);
    S.selection = { type: "diagram", id: null };
  } else {
    return;
  }
  markDirty();
  renderInspector();
  updateStatus();
  renderCanvas();
  scheduleMdRefresh();
}

function duplicateSelected() {
  if (!S.diagram || S.selection.type !== "element") return;
  const el = elementById(S.diagram, S.selection.id);
  if (!el) return;
  pushUndo();
  const existing = new Set(S.diagram.elements.map((item) => item.id));
  const id = uniqueId(el.kind, existing);
  const clone = JSON.parse(JSON.stringify(el));
  clone.id = id;
  clone.locked = false;
  clone.x = Math.round(el.x + 26);
  clone.y = Math.round(el.y + 26);
  clone.parent = el.parent && el.parent !== el.id ? el.parent : null;
  if (clone.kind === "timing_state" && clone.parent) {
    const lane = S.diagram.elements.find((item) => item.id === clone.parent && item.kind === "timing_lifeline");
    if (lane) placeTimingStateInLane(clone, lane, clone.x);
  }
  S.diagram.elements.push(clone);
  S.selection = { type: "element", id };
  markDirty();
  renderInspector();
  updateStatus();
  renderCanvas();
  scheduleMdRefresh();
}

async function nudgeSelected(event) {
  if (!S.diagram || S.selection.type !== "element") return;
  const el = elementById(S.diagram, S.selection.id);
  if (!el) return;
  const step = event.shiftKey ? 10 : 1;
  let dx = 0, dy = 0;
  if (event.key === "ArrowLeft") dx = -step;
  else if (event.key === "ArrowRight") dx = step;
  else if (event.key === "ArrowUp") dy = -step;
  else if (event.key === "ArrowDown") dy = step;
  else return;
  event.preventDefault();
  if (el.locked) {
    toast("The element is locked: unlock it to move it", "info");
    return;
  }
  const ids = [el.id, ...childIdsOf(el.id).filter((childId) => !elementById(S.diagram, childId)?.locked)];
  const snapshot = snapshotDiagram();
  const baseline = conflictKeys(ids);
  const bypass = event.altKey;
  for (const id of ids) {
    const moved = elementById(S.diagram, id);
    if (moved) { moved.x += dx; moved.y += dy; }
  }
  pushUndo(snapshot);
  markDirty();
  renderCanvas();
  updateInspectorGeometry(el);
  scheduleMdRefresh();
  await settleGeometryChange(ids, { baseline, snapshot, bypass });
}

function undo() {
  if (!S.undo.length || !S.diagram) return;
  S.redo.push(snapshotDiagram());
  S.diagram = normalizeDiagram(JSON.parse(S.undo.pop()));
  ensureValidSelection();
  S.connectMode = null;
  updateConnectBanner();
  markDirty();
  updateUndoButtons();
  syncTopbar();
  renderRelationsPalette();
  renderInspector();
  renderCanvas();
  scheduleMdRefresh();
}

function redo() {
  if (!S.redo.length || !S.diagram) return;
  S.undo.push(snapshotDiagram());
  S.diagram = normalizeDiagram(JSON.parse(S.redo.pop()));
  ensureValidSelection();
  S.connectMode = null;
  updateConnectBanner();
  markDirty();
  updateUndoButtons();
  syncTopbar();
  renderRelationsPalette();
  renderInspector();
  renderCanvas();
  scheduleMdRefresh();
}

function ensureValidSelection() {
  const sel = S.selection;
  if (sel.type === "element" && !elementById(S.diagram, sel.id)) S.selection = { type: "diagram", id: null };
  if (sel.type === "relationship" && !S.diagram.relationships.some((r) => r.id === sel.id)) S.selection = { type: "diagram", id: null };
}

// ---------------------------------------------------------------------------
// Canvas pointer interactions
// ---------------------------------------------------------------------------

function clickConnect(targetId) {
  const mode = S.connectMode;
  if (!mode) return;
  if (!mode.sourceId) {
    if (!targetId) { cancelConnect(); return; }
    mode.sourceId = targetId;
    mode.drag = false;
    S.connectPointer = null;
    S.hoverTargetId = null;
    updateConnectBanner();
    renderRelationsPalette();
    updateStatus();
    renderCanvas();
    return;
  }
  if (!targetId) { cancelConnect(); return; }
  if (targetId === mode.sourceId && !S.relSpecs[mode.kind]?.allowSelf) {
    toast(`«${relationLabel(mode.kind)}» does not allow self-connections`, "error");
    return;
  }
  createRelationship(mode.kind, mode.sourceId, targetId);
  renderRelationsPalette();
  renderCanvas();
}

function startPan(event, fromEmpty) {
  S.interaction = {
    type: "pan",
    startClient: { x: event.clientX, y: event.clientY },
    viewStart: { ...S.view },
    moved: false,
    fromEmpty,
  };
}

// ---------------------------------------------------------------------------
// Relationship waypoints: editable bends of a selected connector
// ---------------------------------------------------------------------------

function selectedRelationship() {
  if (!S.diagram || S.selection.type !== "relationship") return null;
  return S.diagram.relationships.find((rel) => rel.id === S.selection.id) || null;
}

// Self-connections and sequence/timing messages use fixed renderers and do not accept waypoints.
function canEditWaypoints(rel) {
  if (!rel || !S.diagram) return false;
  if (S.diagram.kind === "sequence" || S.diagram.kind === "timing") return false;
  return rel.from !== rel.to;
}

// Handles: circle.wp-handle for existing bends, circle.wp-handle.wp-mid at segment midpoints.
function waypointHandlesMarkup() {
  const rel = selectedRelationship();
  if (!canEditWaypoints(rel)) return "";
  const points = relationshipPolyline(rel, S.diagram);
  if (points.length < 2) return "";
  const zoom = S.view.zoom;
  let out = "";
  for (let i = 0; i < points.length - 1; i++) {
    const a = points[i];
    const b = points[i + 1];
    const insertAt = rel.waypoints.length ? i : 0;
    out += `<circle class="wp-handle wp-mid" data-wp-insert="${insertAt}" cx="${(a.x + b.x) / 2}" cy="${(a.y + b.y) / 2}" r="${3.6 / zoom}"><title>Drag to add a bend</title></circle>`;
  }
  rel.waypoints.forEach((wp, index) => {
    out += `<circle class="wp-handle is-removable" data-wp-index="${index}" cx="${wp.x}" cy="${wp.y}" r="${4.8 / zoom}"><title>Drag to move · double-click to remove</title></circle>`;
  });
  return out;
}

// Smart routing recomputes the route; without it the bends are simply cleared.
async function resetRelationshipRoute(rel) {
  if (!rel || !canEditWaypoints(rel)) return;
  const diagram = S.diagram;
  const routed = smartLayoutOn() ? await requestRoute(rel) : null;
  if (S.diagram !== diagram || !diagram.relationships.includes(rel)) return;
  if (!routed && !rel.waypoints.length) return;
  pushUndo();
  rel.waypoints = routed || [];
  markDirty();
  renderInspector();
  renderCanvas();
  scheduleMdRefresh();
}

function removeWaypointAt(rel, index) {
  if (!rel || !rel.waypoints[index]) return;
  pushUndo();
  rel.waypoints.splice(index, 1);
  markDirty();
  renderInspector();
  renderCanvas();
  scheduleMdRefresh();
}

function onCanvasPointerDown(event) {
  if (!S.diagram || S.screen !== "editor" || modalStack.length) return;
  if (event.button === 1 || (event.button === 0 && spacePressed)) {
    event.preventDefault();
    startPan(event, false);
    return;
  }
  if (event.button !== 0) return;
  const world = screenToWorld(event.clientX, event.clientY);
  S.lastPointerWorld = world;
  const target = event.target;

  if (S.connectMode) {
    event.preventDefault();
    let clickedId = null;
    const node = target.closest && target.closest("[data-el-id]");
    if (node) clickedId = node.getAttribute("data-el-id");
    else if (target.closest && target.closest("[data-port]") && S.selection.type === "element") {
      const ownerId = S.selection.id;
      const isSource = ownerId === S.connectMode.sourceId;
      if (!isSource || S.relSpecs[S.connectMode.kind]?.allowSelf) clickedId = ownerId;
      else return;
    }
    clickConnect(clickedId);
    return;
  }

  const wpEl = target.closest && target.closest("[data-wp-index], [data-wp-insert]");
  const wpRel = wpEl ? selectedRelationship() : null;
  if (wpEl && canEditWaypoints(wpRel)) {
    event.preventDefault();
    const snapshot = snapshotDiagram();
    let inserted = false;
    let index;
    if (wpEl.hasAttribute("data-wp-insert")) {
      index = Number(wpEl.getAttribute("data-wp-insert"));
      wpRel.waypoints.splice(index, 0, { x: Math.round(world.x), y: Math.round(world.y) });
      inserted = true;
    } else {
      index = Number(wpEl.getAttribute("data-wp-index"));
    }
    S.interaction = {
      type: "waypoint", relId: wpRel.id, index, snapshot, inserted,
      startClient: { x: event.clientX, y: event.clientY }, moved: false,
    };
    renderCanvas();
    return;
  }

  const portEl = target.closest && target.closest("[data-port]");
  if (portEl && S.selection.type === "element") {
    event.preventDefault();
    const sourceId = S.selection.id;
    const kind = S.activeRelKind || currentSpec()?.defaultRelationship;
    if (!kind) return;
    S.connectMode = { kind, sourceId, drag: true };
    S.connectPointer = world;
    S.hoverTargetId = null;
    S.interaction = { type: "connect-drag", kind, sourceId };
    updateConnectBanner();
    updateStatus();
    renderCanvas();
    return;
  }

  const handleEl = target.closest && target.closest("[data-handle]");
  if (handleEl && S.selection.type === "element") {
    const el = elementById(S.diagram, S.selection.id);
    if (!el || el.locked) return;
    event.preventDefault();
    S.interaction = {
      type: "resize",
      handle: handleEl.getAttribute("data-handle"),
      id: el.id,
      startWorld: world,
      orig: { x: el.x, y: el.y, w: el.width, h: el.height },
      snapshot: snapshotDiagram(),
      baseline: null,
      bypass: false,
      changed: false,
    };
    return;
  }

  const node = target.closest && target.closest("[data-el-id]");
  if (node) {
    event.preventDefault();
    const id = node.getAttribute("data-el-id");
    const el = elementById(S.diagram, id);
    if (!el) return;
    selectElement(id);
    if (el.locked) return;
    const origins = new Map();
    origins.set(el.id, { x: el.x, y: el.y });
    for (const child of S.diagram.elements) {
      if (child.parent === el.id && !child.locked) origins.set(child.id, { x: child.x, y: child.y });
    }
    const ids = [...origins.keys()];
    S.interaction = {
      type: "drag", id, startWorld: world,
      snapshot: snapshotDiagram(), origins, changed: false,
      ids,
      baseline: null,
      bypass: false,
    };
    return;
  }

  const edge = target.closest && target.closest("[data-rel-id]");
  if (edge) {
    event.preventDefault();
    selectRelationship(edge.getAttribute("data-rel-id"));
    return;
  }

  startPan(event, true);
}

function onWindowPointerMove(event) {
  if (S.screen !== "editor" || !S.diagram) return;
  if (S.connectMode && !S.interaction) {
    const world = screenToWorld(event.clientX, event.clientY);
    S.connectPointer = world;
    const allowSelf = !!S.relSpecs[S.connectMode.kind]?.allowSelf;
    const hover = S.connectMode.sourceId
      ? hitTestElement(world, { excludeId: allowSelf ? null : S.connectMode.sourceId })
      : null;
    const nextHover = hover ? hover.id : null;
    if (nextHover !== S.hoverTargetId) S.hoverTargetId = nextHover;
    requestRender();
    return;
  }
  const it = S.interaction;
  if (!it) return;

  if (it.type === "pan") {
    const dxPx = event.clientX - it.startClient.x;
    const dyPx = event.clientY - it.startClient.y;
    if (!it.moved && Math.hypot(dxPx, dyPx) < 3) return;
    if (!it.moved) {
      it.moved = true;
      els.canvasWrap.classList.add("panning");
    }
    S.view.x = it.viewStart.x - dxPx / S.view.zoom;
    S.view.y = it.viewStart.y - dyPx / S.view.zoom;
    requestRender();
    return;
  }

  if (it.type === "drag") {
    const world = screenToWorld(event.clientX, event.clientY);
    const dx = world.x - it.startWorld.x;
    const dy = world.y - it.startWorld.y;
    if (!it.changed) {
      if (Math.hypot(dx, dy) * S.view.zoom < 2.5) return;
      it.baseline = conflictKeys(it.ids); // spacing conflicts before the first move
      pushUndo(it.snapshot);
      it.changed = true;
    }
    for (const [id, origin] of it.origins) {
      const el = elementById(S.diagram, id);
      if (!el) continue;
      el.x = Math.round(origin.x + dx);
      el.y = Math.round(origin.y + dy);
    }
    it.bypass = event.altKey;
    const primary = elementById(S.diagram, it.id);
    if (primary) updateInspectorGeometry(primary);
    requestRender();
    return;
  }

  if (it.type === "resize") {
    const world = screenToWorld(event.clientX, event.clientY);
    const dx = world.x - it.startWorld.x;
    const dy = world.y - it.startWorld.y;
    if (!it.changed) {
      if (Math.hypot(dx, dy) * S.view.zoom < 1.5) return;
      it.baseline = conflictKeys([it.id]);
      pushUndo(it.snapshot);
      it.changed = true;
    }
    const el = elementById(S.diagram, it.id);
    if (!el) return;
    const { orig, handle } = it;
    const minH = ["fork_node", "join_node", "fork_bar", "join_bar"].includes(el.kind) ? 8 : 24;
    let x = orig.x, y = orig.y, w = orig.w, h = orig.h;
    if (handle.includes("e")) w = Math.max(24, orig.w + dx);
    if (handle.includes("s")) h = Math.max(minH, orig.h + dy);
    if (handle.includes("w")) { const nw = Math.max(24, orig.w - dx); x = orig.x + (orig.w - nw); w = nw; }
    if (handle.includes("n")) { const nh = Math.max(minH, orig.h - dy); y = orig.y + (orig.h - nh); h = nh; }
    el.x = Math.round(x);
    el.y = Math.round(y);
    el.width = Math.max(8, Math.round(w));
    el.height = Math.max(8, Math.round(h));
    it.bypass = event.altKey;
    updateInspectorGeometry(el);
    requestRender();
    return;
  }

  if (it.type === "waypoint") {
    if (!it.moved && !it.inserted
      && Math.hypot(event.clientX - it.startClient.x, event.clientY - it.startClient.y) < 3) return;
    const rel = S.diagram.relationships.find((item) => item.id === it.relId);
    const wp = rel && rel.waypoints[it.index];
    if (!wp) return;
    const world = screenToWorld(event.clientX, event.clientY);
    wp.x = Math.round(world.x);
    wp.y = Math.round(world.y);
    it.moved = true;
    requestRender();
    return;
  }

  if (it.type === "connect-drag") {
    const world = screenToWorld(event.clientX, event.clientY);
    S.connectPointer = world;
    const allowSelf = !!S.relSpecs[it.kind]?.allowSelf;
    const hover = hitTestElement(world, { excludeId: allowSelf ? null : it.sourceId });
    const nextHover = hover ? hover.id : null;
    if (nextHover !== S.hoverTargetId) S.hoverTargetId = nextHover;
    requestRender();
  }
}

function onWindowPointerUp(event) {
  const it = S.interaction;
  if (!it) return;
  S.interaction = null;
  if (it.type === "pan") {
    els.canvasWrap.classList.remove("panning");
    if (it.fromEmpty && !it.moved) selectDiagram();
    return;
  }
  if (it.type === "drag" || it.type === "resize") {
    if (it.changed) {
      const ids = it.type === "drag" ? it.ids : [it.id];
      const bypass = !!(it.bypass || (event && event.altKey));
      settleGeometryChange(ids, { baseline: it.baseline, snapshot: it.snapshot, bypass })
        .catch((error) => toast(String(error), "error"));
    }
    return;
  }
  if (it.type === "waypoint") {
    if (it.moved || it.inserted) {
      const rel = S.diagram.relationships.find((item) => item.id === it.relId);
      const wp = rel && rel.waypoints[it.index];
      pushUndo(it.snapshot);
      markDirty();
      scheduleMdRefresh();
      // The backend bends the route through the dropped point.
      if (wp && smartLayoutOn()) routeInBackground(rel, { x: wp.x, y: wp.y });
    }
    renderCanvas();
    return;
  }
  if (it.type === "connect-drag") {
    const target = S.hoverTargetId;
    const rel = target ? createRelationship(it.kind, it.sourceId, target) : null;
    if (!rel) cancelConnect();
    renderRelationsPalette();
    renderCanvas();
  }
}

function onCanvasWheel(event) {
  if (S.screen !== "editor" || !S.diagram) return;
  event.preventDefault();
  if (event.ctrlKey || event.metaKey || event.altKey) {
    const factor = Math.exp(-event.deltaY * 0.0018);
    zoomAt(event.clientX, event.clientY, factor);
  } else {
    const horizontal = event.shiftKey && event.deltaX === 0;
    const dx = horizontal ? event.deltaY : event.deltaX;
    const dy = horizontal ? 0 : event.deltaY;
    S.view.x += dx / S.view.zoom;
    S.view.y += dy / S.view.zoom;
    requestRender();
  }
}

function onCanvasDragOver(event) {
  if (!S.diagram) return;
  const types = event.dataTransfer ? Array.from(event.dataTransfer.types || []) : [];
  if (S.draggingPaletteKind || types.includes("application/x-flexuml-element") || types.includes("text/plain")) {
    event.preventDefault();
    event.dataTransfer.dropEffect = "copy";
  }
}

function onCanvasDrop(event) {
  if (!S.diagram) return;
  event.preventDefault();
  let kind = S.draggingPaletteKind;
  try {
    kind = event.dataTransfer.getData("application/x-flexuml-element")
      || event.dataTransfer.getData("text/plain") || kind;
  } catch { /* ignore */ }
  S.draggingPaletteKind = null;
  if (!kind) return;
  const world = screenToWorld(event.clientX, event.clientY);
  addElement(kind, world, { bypassGuard: event.altKey });
}

function onCanvasDoubleClick(event) {
  if (!S.diagram) return;
  const bend = event.target.closest && event.target.closest("[data-wp-index]");
  if (bend) {
    removeWaypointAt(selectedRelationship(), Number(bend.getAttribute("data-wp-index")));
    return;
  }
  const node = event.target.closest && event.target.closest("[data-el-id]");
  if (node) {
    selectElement(node.getAttribute("data-el-id"));
    setActiveTab("props");
    requestAnimationFrame(() => {
      const input = document.getElementById("f-text") || document.getElementById("f-name");
      if (input) { input.focus(); input.select(); }
    });
    return;
  }
  const edge = event.target.closest && event.target.closest("[data-rel-id]");
  if (edge) {
    selectRelationship(edge.getAttribute("data-rel-id"));
    setActiveTab("props");
    requestAnimationFrame(() => {
      const input = document.getElementById("f-rel-label");
      if (input) { input.focus(); input.select(); }
    });
  }
}

// ---------------------------------------------------------------------------
// Keyboard shortcuts
// ---------------------------------------------------------------------------

function onKeyDown(event) {
  if (modalStack.length) {
    if (event.key === "Escape") {
      event.preventDefault();
      closeTopModal("escape");
    }
    return;
  }
  const mod = event.ctrlKey || event.metaKey;
  const key = event.key.toLowerCase();

  if (event.code === "Space" && S.screen === "editor" && !isEditingTarget(event.target)) {
    spacePressed = true;
    els.canvas.classList.add("pan-mode");
    event.preventDefault();
    return;
  }
  if (mod && key === "s") {
    event.preventDefault();
    if (S.screen === "editor") saveFileFlow(event.shiftKey);
    return;
  }
  if (mod && key === "o") {
    event.preventDefault();
    openFileFlow();
    return;
  }
  if (mod && key === "n") {
    event.preventDefault();
    if (S.screen === "editor") openNewModal();
    return;
  }
  if (S.screen !== "editor") return;
  if (mod && key === "e") {
    event.preventDefault();
    openExportModal();
    return;
  }
  if (isEditingTarget(event.target)) return;
  if (mod && key === "z") {
    event.preventDefault();
    if (event.shiftKey) redo(); else undo();
    return;
  }
  if (mod && key === "y") {
    event.preventDefault();
    redo();
    return;
  }
  if (mod && key === "d") {
    event.preventDefault();
    duplicateSelected();
    return;
  }
  if (mod && (event.key === "0" || event.code === "Digit0")) {
    event.preventDefault();
    fitView();
    return;
  }
  if (mod && (event.key === "=" || event.key === "+")) {
    event.preventDefault();
    zoomBy(1.15);
    return;
  }
  if (mod && event.key === "-") {
    event.preventDefault();
    zoomBy(1 / 1.15);
    return;
  }
  if (event.key === "Escape") {
    if (S.connectMode) cancelConnect();
    else if (S.selection.type !== "diagram") selectDiagram();
    return;
  }
  if (event.key === "Delete" || event.key === "Backspace") {
    if (S.selection.type !== "diagram") {
      event.preventDefault();
      deleteSelected();
    }
    return;
  }
  if (event.key.startsWith("Arrow")) {
    nudgeSelected(event);
  }
}

function onKeyUp(event) {
  if (event.code === "Space") {
    spacePressed = false;
    els.canvas.classList.remove("pan-mode");
  }
}

// ---------------------------------------------------------------------------
// Inspector (properties panel)
// ---------------------------------------------------------------------------

const PSEUDO_NO_TEXT = new Set([
  "initial_node", "final_node", "flow_final_node", "fork_node", "join_node",
  "fork_bar", "join_bar", "initial_pseudo", "final_state", "choice_pseudo",
  "history_pseudo",
]);
const FRAGMENT_OPERATORS = ["alt", "opt", "loop", "par", "critical", "neg", "ref", "break", "assert", "ignore", "consider"];
const REL_NO_MULTIPLICITY = /^(message_[a-z_]+|timing_transition|flow|control_flow|object_flow|transition|communication_path|deployment|manifest|include|extend|extension|generalization|realization|dependency|usage|import|access|merge)$/;

function elementIconName(kind) {
  if (/lifeline/.test(kind) || kind === "actor") return "arrow";
  if (kind === "note") return "file";
  if (/state|initial|final|history/.test(kind)) return "circle";
  if (/fork|join/.test(kind)) return "minus";
  if (/decision|merge|choice/.test(kind)) return "diamond";
  if (/interface/.test(kind) || kind === "use_case") return "circle";
  if (kind === "package" || kind === "profile") return "folder";
  if (kind === "component" || kind === "port") return "hexagon";
  if (kind === "node" || kind === "device" || kind === "execution_environment") return "grid";
  if (kind === "fragment" || kind === "partition" || kind === "system_boundary") return "frame";
  if (kind === "timing_state") return "waveform";
  return "square";
}

function pushUndoSnapshot(snap) {
  S.undo.push(snap);
  if (S.undo.length > 90) S.undo.shift();
  S.redo = [];
  updateUndoButtons();
}

function bindLive(input, apply, { event = "input", coalesce = true } = {}) {
  if (!input) return;
  let snap = snapshotDiagram();
  let pushed = false;
  if (coalesce) {
    input.addEventListener("focus", () => { snap = snapshotDiagram(); pushed = false; });
  }
  input.addEventListener(event, () => {
    try {
      apply(input);
    } catch (error) {
      toast(String(error), "error");
      return;
    }
    if (!pushed) {
      pushUndoSnapshot(snap);
      pushed = true;
      if (!coalesce) { snap = snapshotDiagram(); pushed = false; }
    }
    markDirty();
    renderCanvas();
    scheduleMdRefresh();
    updateStatus();
  });
}

function linesTextareaValue(arr) {
  return (arr || []).join("\n");
}

// Props are edited as one `key: value` pair per line.
function propsTextareaValue(props) {
  return Object.entries(props || {}).map(([key, value]) => `${key}: ${value}`).join("\n");
}

function propsFromText(value) {
  const out = {};
  for (const line of linesFromText(value)) {
    const index = line.indexOf(":");
    if (index <= 0) continue;
    const key = line.slice(0, index).trim();
    if (key) out[key] = line.slice(index + 1).trim();
  }
  return out;
}

function lockSwitchMarkup(locked) {
  return `<label class="switch-row" for="f-locked">
      <span><strong>Locked</strong><small>Prevents moving and resizing; auto layout keeps it in place</small></span>
      <input id="f-locked" class="switch" type="checkbox"${locked ? " checked" : ""} />
    </label>`;
}

function renderInspector() {
  const panel = els.propsPanel;
  updateLockButton();
  if (!S.diagram) {
    panel.innerHTML = "";
    return;
  }
  const sel = S.selection;
  if (sel.type === "element") {
    const el = elementById(S.diagram, sel.id);
    if (el) { renderElementInspector(panel, el); return; }
    S.selection = { type: "diagram", id: null };
  }
  if (sel.type === "relationship") {
    const rel = S.diagram.relationships.find((r) => r.id === sel.id);
    if (rel) { renderRelationshipInspector(panel, rel); return; }
    S.selection = { type: "diagram", id: null };
  }
  renderDiagramInspector(panel);
}

function renderDiagramInspector(panel) {
  const d = S.diagram;
  const spec = currentSpec();
  panel.innerHTML = `
    <div class="insp-head">
      <span class="ih-icon">${icon(welcomeCardIcon(d.kind), 17)}</span>
      <div>
        <div class="ih-title">${esc(spec?.label || d.kind)}</div>
        <div class="ih-sub">${esc(d.id)}</div>
      </div>
    </div>
    <div class="diagram-summary">
      <div class="summary-card">
        <div class="sc-label">Description</div>
        <div class="field" style="margin:8px 0 0">
          <textarea id="f-description" class="textarea" rows="3" placeholder="Add a Markdown description of the diagram…">${esc(d.description || "")}</textarea>
        </div>
      </div>
      ${documentInfoMarkup(d)}
      ${paletteSectionMarkup()}
      <div class="summary-stats">
        <div class="summary-stat"><strong>${d.elements.length}</strong><span>elements</span></div>
        <div class="summary-stat"><strong>${d.relationships.length}</strong><span>relationships</span></div>
      </div>
      <div class="summary-card">
        <div class="sc-label">Tips</div>
        <div class="sc-desc">${esc(spec?.description || "")}</div>
      </div>
      <div>
        <div class="insp-section-title">Shortcuts</div>
        <div class="shortcut-list">
          <div class="shortcut-row"><span>Pan canvas</span><span><span class="kbd">Space</span> + drag</span></div>
          <div class="shortcut-row"><span>Zoom</span><span class="kbd">Ctrl</span> + wheel</div>
          <div class="shortcut-row"><span>Fit to canvas</span><span class="kbd">Ctrl+0</span></div>
          <div class="shortcut-row"><span>Undo / Redo</span><span><span class="kbd">Ctrl+Z</span> <span class="kbd">Ctrl+Y</span></span></div>
          <div class="shortcut-row"><span>Duplicate element</span><span class="kbd">Ctrl+D</span></div>
          <div class="shortcut-row"><span>Delete selection</span><span class="kbd">Del</span></div>
          <div class="shortcut-row"><span>Bypass guardrails</span><span><span class="kbd">Alt</span> + drag</span></div>
          <div class="shortcut-row"><span>Save / Open / Export</span><span><span class="kbd">Ctrl+S</span> <span class="kbd">Ctrl+O</span> <span class="kbd">Ctrl+E</span></span></div>
        </div>
      </div>
      <div class="insp-actions">
        <button class="btn btn-outline btn-small" id="btn-export-insp">${icon("share", 15)}<span>Export…</span></button>
      </div>
    </div>`;
  const desc = panel.querySelector("#f-description");
  bindLive(desc, (input) => { d.description = input.value; });
  bindDocumentInfo(panel, d);
  panel.querySelector("#btn-apply-palette")?.addEventListener("click", () => {
    applyPaletteFromInspector(
      panel.querySelector("#f-palette").value,
      panel.querySelector("#f-palette-overwrite").checked,
    );
  });
  panel.querySelector("#btn-export-insp")?.addEventListener("click", () => openExportModal());
}

// Front matter metadata: shown in the title block of SVG/PNG exports.
function documentInfoMarkup(d) {
  const meta = d.meta || (d.meta = normalizeMeta(null));
  const profile = S.store.profile;
  const hints = { author: profile.author, organization: profile.organization, project: profile.project };
  const fields = META_TEXT_FIELDS.map(([key, label]) => `
        <div class="field" style="margin:0">
          <label for="f-meta-${key}">${label}</label>
          <input id="f-meta-${key}" class="input" data-meta="${key}" value="${esc(meta[key])}" placeholder="${esc(hints[key] ? `${hints[key]} (profile)` : key === "date" ? "export date" : "")}" />
        </div>`).join("");
  const toggles = [["frame", "Frame"], ["showTitle", "Title"], ["titleBlock", "Title block"]].map(([key, label]) =>
    `<label class="check-row"><input type="checkbox" data-meta-flag="${key}" ${meta[key] ? "checked" : ""} /> ${label}</label>`).join("");
  return `
      <div class="summary-card">
        <div class="sc-label">Document info</div>
        <div class="sc-desc">Shown in the frame, title and title block of SVG and PNG exports. Empty fields use your profile.</div>
        <div class="meta-grid">${fields}</div>
        <div class="meta-flags">${toggles}</div>
      </div>`;
}

function bindDocumentInfo(panel, d) {
  panel.querySelectorAll("[data-meta]").forEach((input) => {
    bindLive(input, (el) => { d.meta[el.dataset.meta] = el.value; });
  });
  panel.querySelectorAll("[data-meta-flag]").forEach((box) => {
    bindLive(box, (el) => { d.meta[el.dataset.metaFlag] = el.checked; }, { event: "change", coalesce: false });
  });
}

function paletteSectionMarkup() {
  const palettes = S.catalog?.palettes || [];
  if (!palettes.length) return "";
  const options = palettes.map((p) => `<option value="${esc(p.id)}"${p.id === S.store.palette ? " selected" : ""}>${esc(p.label)}</option>`).join("");
  const swatches = palettes.map((p) => `<div class="palette-row" title="${esc(p.label)}">${p.colors.map((c) => `<span class="color-dot inline" style="background:${c}"></span>`).join("")}</div>`).join("");
  return `
      <div class="summary-card">
        <div class="sc-label">Palette</div>
        <div class="field" style="margin:8px 0 0">
          <select id="f-palette" class="select">${options}</select>
        </div>
        <div class="palette-previews">${swatches}</div>
        <label class="check-row"><input type="checkbox" id="f-palette-overwrite" /> Replace colors already set</label>
        <span class="hint">Colors the top-level containers; their content and arrows inherit. Colors you pick always win.</span>
        <div class="insp-actions"><button class="btn btn-outline btn-small" id="btn-apply-palette">Apply palette</button></div>
      </div>`;
}

async function applyPaletteFromInspector(paletteId, overwrite) {
  if (!S.diagram) return;
  if (S.store.palette !== paletteId) { S.store.palette = paletteId; persistStore(); }
  const before = S.diagram;
  let result;
  try {
    result = await api.applyPalette(before, paletteId, overwrite);
  } catch (error) {
    toast(String(error), "error");
    return;
  }
  if (S.diagram !== before) return;
  if (!result.assignments.length) {
    toast("No element to color (colors already set are kept)", "info");
    return;
  }
  pushUndo();
  S.diagram = normalizeDiagram(result.diagram);
  markDirty();
  renderInspector();
  renderCanvas();
  scheduleMdRefresh();
  toast(`Palette applied to ${result.assignments.length} element${result.assignments.length === 1 ? "" : "s"}`, "info");
}

function colorPickerMarkup(current, { label = "Accent color", inherited = null } = {}) {
  const value = current || "";
  const hint = !value && inherited
    ? `<span class="hint">Inherited: <span class="color-dot inline" style="background:${inherited}"></span> ${esc(inherited)}</span>`
    : "";
  return `
    <div class="field">
      <label>${esc(label)}</label>${hint}
      <div class="color-row">
        <input type="color" class="color-swatch" id="f-color" value="${/^#[0-9a-fA-F]{6}$/.test(value) ? value : "#4f46e5"}" title="Pick color" />
        <div class="color-presets">
          ${PRESET_COLORS.map((c) => `<button type="button" class="color-dot${value.toLowerCase() === c.toLowerCase() ? " active" : ""}" data-color="${c}" style="background:${c}" title="${c}"></button>`).join("")}
          <button type="button" class="btn btn-ghost btn-small" id="f-color-reset" title="Remove custom color">Default</button>
        </div>
      </div>
    </div>`;
}

function bindColorControls(panel, apply) {
  const colorInput = panel.querySelector("#f-color");
  if (colorInput) {
    bindLive(colorInput, (input) => apply(input.value), { event: "input", coalesce: true });
  }
  panel.querySelectorAll("[data-color]").forEach((btn) => {
    btn.addEventListener("click", () => {
      pushUndo();
      apply(btn.dataset.color);
      markDirty();
      renderInspector();
      renderCanvas();
      scheduleMdRefresh();
    });
  });
  panel.querySelector("#f-color-reset")?.addEventListener("click", () => {
    pushUndo();
    apply(null);
    markDirty();
    renderInspector();
    renderCanvas();
    scheduleMdRefresh();
  });
}

function renderElementInspector(panel, el) {
  const es = S.elementSpecs[el.kind] || {};
  const kindLabel = es.label || el.kind;
  const isNote = el.kind === "note";
  const noName = PSEUDO_NO_TEXT.has(el.kind);
  const showStereotype = !isNote && !noName && !["timing_state", "timing_lifeline", "system_boundary", "partition"].includes(el.kind);
  const showCompartments = !isNote && (es.compartments || ["enum", "object"].includes(el.kind));
  const isFragment = el.kind === "fragment";
  const isTimingState = el.kind === "timing_state";
  const laneOptions = isTimingState
    ? S.diagram.elements.filter((item) => item.kind === "timing_lifeline")
    : [];
  const isLifelineEl = isLifeline(el);

  const fields = [];
  if (!noName) {
    if (isNote) {
      fields.push(`<div class="field"><label for="f-name">Name (identifier)</label><input id="f-name" class="input" type="text" value="${esc(el.name || "")}" placeholder="Note name" /></div>`);
      fields.push(`<div class="field"><label for="f-text">Note text</label><textarea id="f-text" class="textarea" rows="5" placeholder="Write a note (several lines allowed)…">${esc(el.text || "")}</textarea><span class="hint">Shown in the note; when empty the name is shown. The note grows to fit the text.</span></div>`);
    } else {
      fields.push(`<div class="field"><label for="f-name">Name</label><input id="f-name" class="input" type="text" value="${esc(el.name || "")}" placeholder="${esc(isFragment ? "Guard (e.g. [payment succeeded])" : "Element name")}" /></div>`);
    }
  }
  if (isFragment) {
    const op = el.props?.operator || "alt";
    fields.push(`<div class="field"><label for="f-operator">Fragment operator</label>
      <select id="f-operator" class="select">${FRAGMENT_OPERATORS.map((o) => `<option value="${o}"${o === op ? " selected" : ""}>${o}</option>`).join("")}</select></div>`);
  }
  if (showCompartments && el.kind !== "abstract_class") {
    fields.push(`<label class="switch-row" for="f-abstract">
      <span><strong>Abstract</strong><small>Draws the name in italic</small></span>
      <input id="f-abstract" class="switch" type="checkbox"${el.isAbstract ? " checked" : ""} />
    </label>`);
  }
  if (showStereotype) {
    fields.push(`<div class="field"><label for="f-stereotype">Stereotype</label><input id="f-stereotype" class="input" type="text" value="${esc(el.stereotype || "")}" placeholder="e.g. «entity»" /></div>`);
  }
  if (isTimingState && laneOptions.length) {
    fields.push(`<div class="field"><label for="f-parent">Timeline lane</label>
      <select id="f-parent" class="select">${laneOptions.map((lane) => `<option value="${esc(lane.id)}"${lane.id === el.parent ? " selected" : ""}>${esc(lane.name || lane.id)}</option>`).join("")}</select>
      <span class="hint">The lane determines the area where the state is drawn.</span></div>`);
  }
  fields.push(colorPickerMarkup(el.color, { inherited: effectiveElementColor(S.diagram, { ...el, color: null }) }));
  fields.push(`<div class="field"><label for="f-props">Properties</label>
      <textarea id="f-props" class="textarea" rows="3" placeholder="key: value">${esc(propsTextareaValue(el.props))}</textarea>
      <span class="hint">One <code>key: value</code> per line.</span></div>`);

  if (showCompartments) {
    const enumLike = el.kind === "enum";
    fields.push(`<div class="field"><label for="f-attributes">${enumLike ? "Enumeration values" : el.kind === "object" ? "Slot (name: value)" : "Attributes"}</label>
      <textarea id="f-attributes" class="textarea" rows="4" placeholder="${enumLike ? "VALUE_1\nVALUE_2" : "- id: UUID\n+ name: String"}">${esc(linesTextareaValue(el.attributes))}</textarea>
      <span class="hint">One line per member. UML visibility: <code>+</code> public, <code>-</code> private, <code>#</code> protected.</span></div>`);
    if (!enumLike) {
      fields.push(`<div class="field"><label for="f-methods">Methods / operations</label>
        <textarea id="f-methods" class="textarea" rows="4" placeholder="+ calculateTotal(): Money">${esc(linesTextareaValue(el.methods))}</textarea></div>`);
    }
  }

  panel.innerHTML = `
    <div class="insp-head">
      <span class="ih-icon">${icon(elementIconName(el.kind), 17)}</span>
      <div>
        <div class="ih-title">${esc(kindLabel)}</div>
        <div class="ih-sub">${esc(el.id)} · ${isBackElementKind(el.kind) ? "background layer" : "element"}</div>
      </div>
    </div>
    ${fields.join("")}
    <div class="section-sep"></div>
    <div class="insp-section-title">Geometry</div>
    ${lockSwitchMarkup(!!el.locked)}
    ${isLifelineEl ? `<p class="hint" style="margin:0 0 4px;color:var(--text-muted);font-size:11.5px">For lifelines, edit position and width; height is calculated automatically.</p>` : ""}
    <div class="field-row">
      <div class="field"><label for="f-x">X</label><input id="f-x" class="input" type="number" step="1" value="${Math.round(el.x)}"${el.locked ? " disabled" : ""} /></div>
      <div class="field"><label for="f-y">Y</label><input id="f-y" class="input" type="number" step="1" value="${Math.round(el.y)}"${el.locked ? " disabled" : ""} /></div>
    </div>
    <div class="field-row">
      <div class="field"><label for="f-w">Width</label><input id="f-w" class="input" type="number" step="1" min="8" value="${Math.round(el.width)}"${el.locked ? " disabled" : ""} /></div>
      ${isLifelineEl ? "" : `<div class="field"><label for="f-h">Height</label><input id="f-h" class="input" type="number" step="1" min="8" value="${Math.round(el.height)}"${el.locked ? " disabled" : ""} /></div>`}
    </div>
    <div class="insp-actions">
      <button class="btn btn-outline btn-small" id="f-duplicate">${icon("copy", 15)}<span>Duplicate</span></button>
      <button class="btn btn-outline btn-small danger" id="f-delete">${icon("trash", 15)}<span>Delete</span></button>
    </div>`;

  // Bind name / stereotype / fragment operator
  panel.querySelector("#f-name")?.addEventListener("input", (event) => {
    const snapshot = activeTextSnapshot && activeTextSnapshotTarget === event.target ? activeTextSnapshot : null;
    if (snapshot && !event.target.dataset.undoPushed) {
      pushUndoSnapshot(snapshot);
      event.target.dataset.undoPushed = "1";
    }
    el.name = event.target.value;
    markDirty();
    requestRender();
    scheduleMdRefresh();
  });
  const nameInput = panel.querySelector("#f-name");
  if (nameInput) {
    nameInput.addEventListener("focus", () => {
      activeTextSnapshot = snapshotDiagram();
      activeTextSnapshotTarget = nameInput;
      delete nameInput.dataset.undoPushed;
    });
  }
  panel.querySelector("#f-operator")?.addEventListener("change", (event) => {
    pushUndo();
    el.props = { ...(el.props || {}), operator: event.target.value };
    markDirty();
    renderInspector();
    renderCanvas();
    scheduleMdRefresh();
  });
  panel.querySelector("#f-locked")?.addEventListener("change", (event) => {
    pushUndo();
    el.locked = event.target.checked;
    markDirty();
    renderInspector();
    renderCanvas();
    scheduleMdRefresh();
  });
  bindLive(panel.querySelector("#f-text"), (input) => {
    el.text = input.value;
    // Grow (never shrink) the note so all the wrapped lines stay visible.
    const needed = Math.ceil(20 + 16.5 * Math.max(1, noteLines(el, el.width).length));
    if (!el.locked && needed > el.height) el.height = needed;
  });
  panel.querySelector("#f-abstract")?.addEventListener("change", (event) => {
    pushUndo();
    el.isAbstract = event.target.checked;
    if (el.props) { delete el.props.abstract; delete el.props.isAbstract; }
    markDirty();
    renderInspector();
    renderCanvas();
    scheduleMdRefresh();
  });
  bindLive(panel.querySelector("#f-props"), (input) => {
    el.props = propsFromText(input.value);
  });
  bindLive(panel.querySelector("#f-stereotype"), (input) => {
    el.stereotype = input.value.trim() || null;
  });
  bindLive(panel.querySelector("#f-parent"), (select) => {
    const lane = S.diagram.elements.find((item) => item.id === select.value && item.kind === "timing_lifeline");
    if (!lane) {
      el.parent = select.value || null;
      return;
    }
    placeTimingStateInLane(el, lane, el.x);
    updateInspectorGeometry(el);
  }, { event: "change", coalesce: false });
  bindColorControls(panel, (color) => { el.color = color; });

  if (showCompartments) {
    bindLive(panel.querySelector("#f-attributes"), (input) => {
      el.attributes = linesFromText(input.value);
    });
    bindLive(panel.querySelector("#f-methods"), (input) => {
      el.methods = linesFromText(input.value);
    });
  }

  const geom = (id, apply) => {
    const input = panel.querySelector(id);
    if (!input) return;
    bindLive(input, (node) => {
      const value = Number(node.value);
      if (!Number.isFinite(value)) return;
      apply(value);
    });
  };
  geom("#f-x", (v) => { el.x = v; });
  geom("#f-y", (v) => { el.y = v; });
  geom("#f-w", (v) => { el.width = Math.max(24, v); });
  geom("#f-h", (v) => { el.height = Math.max(8, v); });

  panel.querySelector("#f-duplicate")?.addEventListener("click", () => duplicateSelected());
  panel.querySelector("#f-delete")?.addEventListener("click", () => deleteSelected());
}

function isBackElementKind(kind) {
  return BACK_LAYER_KINDS.has(kind) || kind === "timing_lifeline";
}

// Line weight select: automatic (thin inside one container, normal otherwise) or fixed.
function lineWeightFieldMarkup(rel) {
  const automatic = effectiveLineWeight(S.diagram, { ...rel, lineWeight: null });
  const options = [["auto", `Auto (${automatic})`], ["thin", "Thin"], ["normal", "Normal"], ["bold", "Bold"]];
  const current = rel.lineWeight || "auto";
  return `<div class="field"><label for="f-rel-weight">Line weight</label>
      <select id="f-rel-weight" class="select">${options.map(([value, label]) =>
        `<option value="${value}"${value === current ? " selected" : ""}>${label}</option>`).join("")}</select></div>`;
}

function renderRelationshipInspector(panel, rel) {
  const rs = S.relSpecs[rel.kind] || {};
  const isMsg = rel.kind.startsWith("message_");
  const isTiming = rel.kind === "timing_transition";
  const showMult = !REL_NO_MULTIPLICITY.test(rel.kind) && rel.from !== rel.to;
  const showStereotype = !isMsg && !isTiming;
  const elementOptions = S.diagram.elements
    .filter((el) => !BACK_LAYER_KINDS.has(el.kind) || el.id === rel.from || el.id === rel.to)
    .map((el) => ({ id: el.id, label: `${el.name || elementLabel(el.kind)} (${el.kind})` }));
  const fromOptions = elementOptions.map((opt) => `<option value="${esc(opt.id)}"${opt.id === rel.from ? " selected" : ""}>${esc(opt.label)}</option>`).join("");
  const toOptions = elementOptions.map((opt) => `<option value="${esc(opt.id)}"${opt.id === rel.to ? " selected" : ""}>${esc(opt.label)}</option>`).join("");

  const fields = [];
  if (!isTiming) {
    fields.push(`<div class="field"><label for="f-rel-label">${isMsg ? "Message" : "Label"}</label>
      <input id="f-rel-label" class="input" type="text" value="${esc(rel.label || "")}" placeholder="${isMsg ? "e.g. processOrder()" : esc(rs.defaultLabel || rs.label || "")}" /></div>`);
  }
  if (isMsg) {
    fields.push(`<div class="field"><label for="f-rel-order">Order in sequence</label>
      <input id="f-rel-order" class="input" type="number" step="1" min="0" value="${rel.order ?? ""}" placeholder="auto" />
      <span class="hint">Messages are drawn from top to bottom according to this number.</span></div>`);
  }
  if (showMult) {
    fields.push(`<div class="field-row">
      <div class="field"><label for="f-rel-sm">Source multiplicity</label><input id="f-rel-sm" class="input" type="text" value="${esc(rel.sourceMultiplicity || "")}" placeholder="1" /></div>
      <div class="field"><label for="f-rel-tm">Target multiplicity</label><input id="f-rel-tm" class="input" type="text" value="${esc(rel.targetMultiplicity || "")}" placeholder="0..*" /></div>
    </div>`);
  }
  if (showStereotype) {
    fields.push(`<div class="field"><label for="f-rel-stereotype">Stereotype</label><input id="f-rel-stereotype" class="input" type="text" value="${esc(rel.stereotype || "")}" placeholder="e.g. «include»" /></div>`);
  }
  if (!isTiming) {
    fields.push(`<div class="field-row">
      <div class="field"><label for="f-rel-from">From</label><select id="f-rel-from" class="select">${fromOptions}</select></div>
      <div class="field"><label for="f-rel-to">To</label><select id="f-rel-to" class="select">${toOptions}</select></div>
    </div>`);
  }
  fields.push(colorPickerMarkup(rel.color, {
    label: "Line color",
    inherited: effectiveRelationshipColor(S.diagram, { ...rel, color: null }),
  }));
  fields.push(lineWeightFieldMarkup(rel));
  fields.push(`<div class="field"><label for="f-rel-props">Properties</label>
      <textarea id="f-rel-props" class="textarea" rows="3" placeholder="key: value">${esc(propsTextareaValue(rel.props))}</textarea>
      <span class="hint">One <code>key: value</code> per line.</span></div>`);

  panel.innerHTML = `
    <div class="insp-head">
      <span class="ih-icon">${icon("link", 17)}</span>
      <div>
        <div class="ih-title">${esc(rs.label || rel.kind)}</div>
        <div class="ih-sub">${esc(rel.id)} · relationship</div>
      </div>
    </div>
    ${fields.join("")}
    ${canEditWaypoints(rel) ? `<div class="field"><span class="hint">Drag the handles on the selected connector to bend it; double-click a bend to remove it.</span></div>` : ""}
    <div class="insp-actions">
      <button class="btn btn-outline btn-small" id="f-rel-reset"${rel.waypoints.length || smartLayoutOn() ? "" : " disabled"}>${icon("refresh", 15)}<span>Reset route</span></button>
      <button class="btn btn-outline btn-small danger" id="f-rel-delete">${icon("trash", 15)}<span>Delete relationship</span></button>
    </div>`;

  bindLive(panel.querySelector("#f-rel-label"), (input) => {
    rel.label = input.value.trim() || null;
  });
  bindLive(panel.querySelector("#f-rel-order"), (input) => {
    const value = input.value.trim();
    rel.order = value === "" ? null : Math.max(0, Math.round(Number(value)));
  });
  bindLive(panel.querySelector("#f-rel-sm"), (input) => {
    rel.sourceMultiplicity = input.value.trim() || null;
  });
  bindLive(panel.querySelector("#f-rel-tm"), (input) => {
    rel.targetMultiplicity = input.value.trim() || null;
  });
  bindLive(panel.querySelector("#f-rel-stereotype"), (input) => {
    rel.stereotype = input.value.trim() || null;
  });
  bindColorControls(panel, (color) => { rel.color = color; });
  bindLive(panel.querySelector("#f-rel-weight"), (select) => {
    rel.lineWeight = select.value === "auto" ? null : select.value;
  }, { event: "change", coalesce: false });
  bindLive(panel.querySelector("#f-rel-props"), (input) => {
    rel.props = propsFromText(input.value);
  });
  bindLive(panel.querySelector("#f-rel-from"), (select) => {
    if (select.value === rel.to && !rs.allowSelf) {
      select.value = rel.from;
      throw "This relationship does not allow self-connections";
    }
    rel.from = select.value;
  }, { event: "change", coalesce: false });
  bindLive(panel.querySelector("#f-rel-to"), (select) => {
    if (select.value === rel.from && !rs.allowSelf) {
      select.value = rel.to;
      throw "This relationship does not allow self-connections";
    }
    rel.to = select.value;
  }, { event: "change", coalesce: false });
  panel.querySelector("#f-rel-reset")?.addEventListener("click", () => resetRelationshipRoute(rel));
  panel.querySelector("#f-rel-delete")?.addEventListener("click", () => deleteSelected());
}

// ---------------------------------------------------------------------------
// Bidirectional Markdown tab
// ---------------------------------------------------------------------------

function scheduleMdRefresh() {
  clearTimeout(mdRefreshTimer);
  mdRefreshTimer = setTimeout(() => {
    if (S.activeTab === "markdown") refreshMarkdownFromDiagram({ force: false });
    else regenerateMarkdownQuietly();
  }, 220);
}

async function regenerateMarkdownQuietly() {
  if (!S.diagram) return;
  const token = ++mdToken;
  try {
    const md = await api.encodeMarkdown(S.diagram);
    if (token !== mdToken) return;
    S.lastMarkdown = md;
    if (!S.mdDirty) els.mdEditor.value = md;
  } catch { /* transient */ }
}

async function refreshMarkdownFromDiagram({ force = true } = {}) {
  if (!S.diagram) return;
  const token = ++mdToken;
  try {
    const md = await api.encodeMarkdown(S.diagram);
    if (token !== mdToken) return;
    S.lastMarkdown = md;
    if (force || !S.mdDirty) {
      els.mdEditor.value = md;
      S.mdDirty = false;
      hideMdError();
    }
  } catch (error) {
    showMdError(String(error));
  }
}

async function applyMarkdownFromEditor() {
  if (!S.diagram) return;
  const text = els.mdEditor.value;
  const token = ++mdToken;
  try {
    const parsed = normalizeDiagram(await api.parseMarkdown(text));
    if (token !== mdToken) return;
    if (parsed.kind !== S.diagram.kind) {
      showMdError(`The diagram is of type «${parsed.kind}», but the current editor is «${S.diagram.kind}». Open a new document of the correct type.`);
      return;
    }
    const current = S.diagram;
    if (!parsed.id) parsed.id = current.id;
    pushUndo();
    S.diagram = parsed;
    S.lastMarkdown = text;
    S.selection = { type: "diagram", id: null };
    S.connectMode = null;
    S.connectPointer = null;
    S.hoverTargetId = null;
    S.mdDirty = false;
    mdToken += 1;
    clearTimeout(mdRefreshTimer);
    mdRefreshTimer = null;
    S.activeRelKind = currentSpec()?.defaultRelationship || S.activeRelKind;
    hideMdError();
    markDirty();
    syncTopbar();
    renderPalette();
    renderInspector();
    updateConnectBanner();
    updateUndoButtons();
    fitView();
    toast("Markdown applied: sketch updated", "success");
  } catch (error) {
    showMdError(String(error));
  }
}

function setActiveTab(tab, { refresh = true } = {}) {
  S.activeTab = tab;
  els.tabs.forEach((btn) => {
    const active = btn.dataset.tab === tab;
    btn.classList.toggle("active", active);
    btn.setAttribute("aria-selected", active ? "true" : "false");
  });
  els.propsPanel.classList.toggle("hidden", tab !== "props");
  els.markdownPanel.classList.toggle("hidden", tab !== "markdown");
  if (tab === "markdown" && refresh) {
    refreshMarkdownFromDiagram({ force: !S.mdDirty });
  }
}

// ---------------------------------------------------------------------------
// Profile and preferences dialog (saved in settings.json)
// ---------------------------------------------------------------------------

function openProfileModal() {
  const store = S.store;
  const palettes = S.catalog?.palettes || [];
  const option = (value, label, current) => `<option value="${esc(value)}"${value === current ? " selected" : ""}>${esc(label)}</option>`;
  const modal = openModal(`
    <div class="modal" role="dialog" aria-modal="true" aria-labelledby="profile-title">
      <div class="modal-head">
        <div>
          <h2 id="profile-title">Profile and preferences</h2>
          <p>Saved on this device. The profile fills empty title block fields in exports; it is never written into your files.</p>
        </div>
        <button class="icon-btn" data-modal-close title="Close">${icon("close", 18)}</button>
      </div>
      <div class="modal-body">
        <div class="field"><label for="p-author">Author</label><input id="p-author" class="input" value="${esc(store.profile.author)}" /></div>
        <div class="field"><label for="p-org">Organization</label><input id="p-org" class="input" value="${esc(store.profile.organization)}" /></div>
        <div class="field"><label for="p-project">Project</label><input id="p-project" class="input" value="${esc(store.profile.project)}" /></div>
        <div class="field-row">
          <div class="field"><label for="p-theme">Theme</label>
            <select id="p-theme" class="select">${option("", "Follow system", store.theme)}${option("light", "Light", store.theme)}${option("dark", "Dark", store.theme)}</select></div>
          <div class="field"><label for="p-direction">Auto-layout direction</label>
            <select id="p-direction" class="select">${option("LR", "Left to right", store.layoutDirection || "LR")}${option("TB", "Top to bottom", store.layoutDirection || "LR")}</select></div>
        </div>
        <div class="field"><label for="p-palette">Preferred palette</label>
          <select id="p-palette" class="select">${option("", "None", store.palette)}${palettes.map((p) => option(p.id, p.label, store.palette)).join("")}</select></div>
      </div>
      <div class="modal-foot">
        <span class="spacer"></span>
        <button class="btn btn-ghost" data-modal-close>Cancel</button>
        <button class="btn btn-primary" id="profile-save">Save</button>
      </div>
    </div>`);
  const root = modal.backdrop;
  const value = (id) => root.querySelector(id).value.trim();
  root.querySelectorAll("[data-modal-close]").forEach((btn) => btn.addEventListener("click", () => modal.close()));
  root.querySelector("#profile-save").addEventListener("click", () => {
    store.profile = { author: value("#p-author"), organization: value("#p-org"), project: value("#p-project") };
    store.palette = value("#p-palette");
    store.layoutDirection = value("#p-direction");
    els.layoutDirection.value = store.layoutDirection;
    const theme = value("#p-theme");
    if (theme) applyTheme(theme);
    else { store.theme = ""; localStorage.removeItem(THEME_KEY); }
    persistStore();
    modal.close();
    toast("Profile saved", "success");
    if (S.screen === "editor") renderInspector();
  });
}

// ---------------------------------------------------------------------------
// Export modal
// ---------------------------------------------------------------------------

const EXPORT_EXTENSIONS = { mermaid: "mmd", plantuml: "puml", svg: "svg", png: "png" };
const EXPORT_BYTE_FORMATS = new Set(["svg", "png"]);

function exportDefaultName(format) {
  const base = S.filePath ? baseNameOf(S.filePath) : slugify(S.diagram?.title || "diagram");
  return `${base || "diagram"}.${EXPORT_EXTENSIONS[format] || "txt"}`;
}

function formatByteSize(bytes) {
  if (!Number.isFinite(bytes)) return "";
  if (bytes < 1024) return `${bytes} B`;
  return `${(bytes / 1024).toFixed(1)} KB`;
}

function base64ToText(base64) {
  const binary = atob(base64);
  const bytes = Uint8Array.from(binary, (char) => char.charCodeAt(0));
  return new TextDecoder().decode(bytes);
}

function joinPath(folder, name) {
  if (!folder) return name;
  const sep = folder.includes("\\") && !folder.includes("/") ? "\\" : "/";
  return folder.endsWith(sep) ? `${folder}${name}` : `${folder}${sep}${name}`;
}

function dirNameOf(path) {
  const text = String(path || "");
  const index = Math.max(text.lastIndexOf("/"), text.lastIndexOf("\\"));
  return index > 0 ? text.slice(0, index) : "";
}

function openExportModal() {
  if (!S.diagram) return;
  const prefs = S.store.export;
  let format = prefs.format;
  const meta = S.diagram.meta || normalizeMeta(null);
  const decor = { frame: meta.frame, showTitle: meta.showTitle, titleBlock: meta.titleBlock };
  const exportOptions = () => ({ ...decor, sourcePath: S.filePath || null, scale: Number(prefs.scale) || 2 });
  const modal = openModal(`
    <div class="modal modal-lg" role="dialog" aria-modal="true" aria-labelledby="export-title">
      <div class="modal-head">
        <div>
          <h2 id="export-title">Export diagram</h2>
          <p>Generate Mermaid or PlantUML code, or render the diagram as SVG or PNG, from the current model.</p>
        </div>
        <button class="icon-btn" data-modal-close title="Close">${icon("close", 18)}</button>
      </div>
      <div class="modal-body">
        <div class="export-tabs" role="tablist">
          ${["mermaid", "plantuml", "svg", "png"].map((id) => `<button class="export-tab${id === format ? " active" : ""}" data-format="${id}">${icon("code", 15)}<span>${{ mermaid: "Mermaid", plantuml: "PlantUML", svg: "SVG", png: "PNG" }[id]}</span></button>`).join("")}
        </div>
        <div class="export-decor${EXPORT_BYTE_FORMATS.has(format) ? "" : " hidden"}" id="export-decor">
          <label class="check-row"><input type="checkbox" data-decor="frame" ${decor.frame ? "checked" : ""} /> Frame</label>
          <label class="check-row"><input type="checkbox" data-decor="showTitle" ${decor.showTitle ? "checked" : ""} /> Title</label>
          <label class="check-row"><input type="checkbox" data-decor="titleBlock" ${decor.titleBlock ? "checked" : ""} /> Title block</label>
          <label class="check-row export-scale${format === "png" ? "" : " hidden"}" id="export-scale-row">Scale
            <select class="select" id="export-scale">${[1, 2, 3, 4].map((n) => `<option value="${n}"${Number(prefs.scale) === n ? " selected" : ""}>${n}x</option>`).join("")}</select>
          </label>
        </div>
        <pre class="export-preview" id="export-preview">Generating…</pre>
        <div class="export-image checker hidden" id="export-image"></div>
        <p class="export-bytes-info hidden" id="export-bytes-info"></p>
        <p class="export-note" id="export-note"></p>
      </div>
      <div class="modal-foot">
        <span class="spacer"></span>
        <button class="btn btn-ghost" data-modal-close>Close</button>
        <button class="btn btn-outline" id="export-copy">${icon("copy", 15)}<span>Copy</span></button>
        <button class="btn btn-primary" id="export-save">${icon("download", 15)}<span>Save file…</span></button>
      </div>
    </div>`);

  const preview = modal.backdrop.querySelector("#export-preview");
  const imageBox = modal.backdrop.querySelector("#export-image");
  const bytesInfo = modal.backdrop.querySelector("#export-bytes-info");
  const note = modal.backdrop.querySelector("#export-note");
  let latestRequest = 0;
  let lastText = "";
  let hasContent = false;

  const showTextMode = () => {
    preview.classList.remove("hidden");
    imageBox.classList.add("hidden");
    imageBox.innerHTML = "";
    bytesInfo.classList.add("hidden");
  };

  const loadBytes = async (request) => {
    preview.classList.add("hidden");
    imageBox.classList.add("hidden");
    bytesInfo.classList.add("hidden");
    note.textContent = "Rendering…";
    try {
      const bytes = await api.exportDiagramBytes(S.diagram, format, exportOptions());
      if (request !== latestRequest) return;
      imageBox.innerHTML = `<img alt="${esc(S.diagram.title)} (${format.toUpperCase()})" src="data:${esc(bytes.mimeType)};base64,${bytes.base64}" />`;
      imageBox.classList.remove("hidden");
      bytesInfo.textContent = `${bytes.mimeType} · ${formatByteSize(bytes.byteLength)}`;
      bytesInfo.classList.remove("hidden");
      lastText = format === "svg" ? base64ToText(bytes.base64) : "";
      hasContent = true;
      note.textContent = format === "svg"
        ? "SVG keeps the FlexUML layout as vector graphics: open it in any browser or vector editor."
        : "PNG is a raster image of the same layout.";
    } catch (error) {
      if (request !== latestRequest) return;
      imageBox.innerHTML = "";
      imageBox.classList.add("hidden");
      bytesInfo.classList.add("hidden");
      lastText = "";
      hasContent = false;
      note.textContent = String(error);
    }
  };

  const loadText = async (request) => {
    showTextMode();
    preview.textContent = "Generating…";
    note.textContent = "";
    try {
      const text = await api.exportDiagram(S.diagram, format, exportOptions());
      if (request !== latestRequest) return;
      lastText = text;
      hasContent = true;
      preview.textContent = text;
      note.textContent = format === "mermaid"
        ? "Mermaid is ideal for documentation, GitHub, and wikis. The FlexUML graphical layout is not transferred."
        : "PlantUML produces complete diagrams server-side or with the PlantUML extension. The FlexUML graphical layout is not transferred.";
    } catch (error) {
      if (request !== latestRequest) return;
      lastText = "";
      hasContent = false;
      preview.textContent = `// Export error\n${String(error)}`;
      note.textContent = "Fix the diagram and try again.";
    }
  };

  const load = () => {
    const request = ++latestRequest;
    lastText = "";
    hasContent = false;
    if (EXPORT_BYTE_FORMATS.has(format)) loadBytes(request);
    else loadText(request);
  };

  modal.backdrop.querySelectorAll("[data-format]").forEach((btn) => {
    btn.addEventListener("click", () => {
      format = btn.dataset.format;
      prefs.format = format;
      persistStore();
      modal.backdrop.querySelectorAll("[data-format]").forEach((b) => b.classList.toggle("active", b === btn));
      syncDecorControls();
      load();
    });
  });
  const decorBox = modal.backdrop.querySelector("#export-decor");
  const scaleRow = modal.backdrop.querySelector("#export-scale-row");
  const syncDecorControls = () => {
    decorBox.classList.toggle("hidden", !EXPORT_BYTE_FORMATS.has(format));
    scaleRow.classList.toggle("hidden", format !== "png");
  };
  decorBox.querySelectorAll("[data-decor]").forEach((box) => {
    box.addEventListener("change", () => { decor[box.dataset.decor] = box.checked; load(); });
  });
  decorBox.querySelector("#export-scale").addEventListener("change", (event) => {
    prefs.scale = Number(event.target.value) || 2;
    persistStore();
    load();
  });
  modal.backdrop.querySelectorAll("[data-modal-close]").forEach((btn) => btn.addEventListener("click", () => modal.close()));
  modal.backdrop.querySelector("#export-copy").addEventListener("click", async () => {
    if (!lastText) {
      toast(format === "png" ? "PNG is a binary image: save it to a file" : "Nothing to copy", "error");
      return;
    }
    const ok = await copyToClipboard(lastText);
    toast(ok ? "Code copied to clipboard" : "Unable to copy to clipboard", ok ? "success" : "error");
  });
  modal.backdrop.querySelector("#export-save").addEventListener("click", async () => {
    if (!hasContent) { toast("Nothing to save", "error"); return; }
    try {
      const path = await chooseSavePath(joinPath(prefs.folder, exportDefaultName(format)), format);
      if (!path) return;
      const saved = await api.saveExportFile(path, S.diagram, format, exportOptions());
      prefs.folder = dirNameOf(saved);
      persistStore();
      toast(`Exported to ${fileNameOf(saved)}`, "success");
    } catch (error) {
      toast(String(error), "error");
    }
  });
  load();
}

// ---------------------------------------------------------------------------
// Event wiring
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// Live reload: external edits to the open Markdown file
// ---------------------------------------------------------------------------

const WATCH_INTERVAL_MS = 1200;

function startWatch(path, modifiedMs = null) {
  stopWatch();
  if (!path) return;
  knownModifiedMs = modifiedMs;
  watchTimer = setInterval(checkExternalChange, WATCH_INTERVAL_MS);
}

function stopWatch() {
  clearInterval(watchTimer);
  watchTimer = null;
  knownModifiedMs = null;
  hideReloadBanner();
}

async function checkExternalChange() {
  if (watchBusy || !S.filePath || S.screen !== "editor") return;
  if (!els.reloadBanner.classList.contains("hidden")) return;
  const path = S.filePath;
  const sentModifiedMs = knownModifiedMs;
  watchBusy = true;
  try {
    const poll = await api.pollDocument(path, sentModifiedMs);
    if (path !== S.filePath || !poll.exists) return;
    if (knownModifiedMs !== sentModifiedMs) return;
    if (knownModifiedMs === null) {
      knownModifiedMs = poll.modifiedMs ?? null;
      return;
    }
    if (!poll.changed) return;
    pendingModifiedMs = poll.modifiedMs ?? null;
    showReloadBanner();
  } catch {
    // Transient read error: retry on the next tick.
  } finally {
    watchBusy = false;
  }
}

function showReloadBanner() {
  els.reloadText.textContent = S.dirty
    ? "The file changed on disk while you have unsaved edits."
    : "The file changed on disk.";
  els.reloadBanner.classList.remove("hidden");
}

function hideReloadBanner() {
  pendingModifiedMs = null;
  els.reloadBanner.classList.add("hidden");
}

function confirmDiscardAndReload() {
  return new Promise((resolve) => {
    let settled = false;
    const finish = (value) => {
      if (settled) return;
      settled = true;
      resolve(value);
    };
    const modal = openModal(`
      <div class="modal modal-sm" role="dialog" aria-modal="true" aria-labelledby="reload-confirm-title">
        <div class="modal-head">
          <div>
            <h2 id="reload-confirm-title">Unsaved changes</h2>
            <p>The current diagram has unsaved edits.</p>
          </div>
        </div>
        <div class="modal-body confirm-body">
          Discard unsaved edits and reload from disk?
        </div>
        <div class="modal-foot">
          <button class="btn btn-ghost" data-choice="cancel">Cancel</button>
          <span class="spacer"></span>
          <button class="btn btn-primary" data-choice="reload">Reload</button>
        </div>
      </div>`, { onClose: () => finish(false) });
    modal.backdrop.querySelectorAll("[data-choice]").forEach((btn) => {
      btn.addEventListener("click", () => {
        finish(btn.dataset.choice === "reload");
        modal.close("choice");
      });
    });
  });
}

async function reloadFromDisk() {
  const path = S.filePath;
  if (!path) return;
  if (S.dirty && !(await confirmDiscardAndReload())) return;
  try {
    const opened = await api.openDocument(path);
    loadIntoEditor({
      diagram: opened.diagram, markdown: opened.markdown, path, dirty: false,
      modifiedMs: opened.modifiedMs ?? null,
    });
    toast(`Reloaded ${fileNameOf(path)} from disk`, "success");
  } catch (error) {
    toast(String(error), "error");
  }
}

function dismissReload() {
  knownModifiedMs = pendingModifiedMs ?? knownModifiedMs;
  hideReloadBanner();
}

// ---------------------------------------------------------------------------
// AI / MCP panel
// ---------------------------------------------------------------------------

const MCP_REFRESH_MS = 2000;
const MCP_SERVER_KEY = "flexuml";

function mcpStateOf(status) {
  if (status.error) return "error";
  return status.running ? "running" : "stopped";
}

// Generic MCP client configuration over Streamable HTTP with a bearer token.
function mcpClientConfig(status) {
  return JSON.stringify({
    mcpServers: {
      [MCP_SERVER_KEY]: {
        type: "http",
        url: status.endpoint,
        headers: { Authorization: `Bearer ${status.token}` },
      },
    },
  }, null, 2);
}

function renderMcpStatus(status) {
  mcpStatusSnapshot = status;
  const state = mcpStateOf(status);
  const labels = { running: "Running", stopped: "Stopped", error: "Error" };
  els.btnMcp.dataset.state = state;
  els.btnMcp.title = `AI and MCP server: ${labels[state]}`;
  els.mcpStatus.dataset.state = state;
  els.mcpStatusText.textContent = state === "running" ? `Running on port ${status.port}` : labels[state];
  els.mcpAttached.classList.toggle("hidden", !status.attached);
  els.mcpEnabled.checked = !!status.enabled;
  if (document.activeElement !== els.mcpPort) els.mcpPort.value = String(status.port);
  els.mcpEndpoint.textContent = status.endpoint;
  els.mcpToken.value = status.token;
  els.mcpToolsCount.textContent = String(status.tools.length);
  els.mcpResourcesCount.textContent = String(status.resources.length);
  els.mcpTools.innerHTML = status.tools.map((name) => `<span>${esc(name)}</span>`).join("");
  els.mcpResources.innerHTML = status.resources.map((name) => `<span>${esc(name)}</span>`).join("");
  els.mcpError.textContent = status.error || "";
  els.mcpError.classList.toggle("hidden", !status.error);
  els.mcpConfig.textContent = mcpClientConfig(status);
}

async function refreshMcpStatus() {
  try {
    const status = await api.mcpStatus();
    renderMcpStatus(status);
    return status;
  } catch (error) {
    els.btnMcp.dataset.state = "error";
    els.mcpStatus.dataset.state = "error";
    els.mcpStatusText.textContent = "Error";
    els.mcpError.textContent = String(error);
    els.mcpError.classList.remove("hidden");
    return null;
  }
}

async function loadMcpGuide() {
  try {
    els.mcpGuide.value = await api.mcpGuide();
    mcpGuideLoaded = true;
  } catch (error) {
    els.mcpGuide.value = `Guide unavailable: ${String(error)}`;
  }
}

function setMcpPanelOpen(open) {
  rememberPanel("mcp", open);
  if (open) setSettingsPanelOpen(false);
  els.mcpPanel.classList.toggle("hidden", !open);
  els.btnMcp.setAttribute("aria-expanded", open ? "true" : "false");
  clearInterval(mcpTimer);
  mcpTimer = null;
  if (!open) return;
  refreshMcpStatus();
  if (!mcpGuideLoaded) loadMcpGuide();
  mcpTimer = setInterval(() => refreshMcpStatus(), MCP_REFRESH_MS);
}

async function onMcpEnabledChange() {
  const enabled = els.mcpEnabled.checked;
  try {
    renderMcpStatus(await api.mcpSetEnabled(enabled));
    toast(enabled ? "MCP server enabled" : "MCP server disabled", "info");
  } catch (error) {
    toast(String(error), "error");
    refreshMcpStatus();
  }
}

async function onMcpPortChange() {
  const raw = els.mcpPort.value.trim();
  const port = Number(raw);
  if (!/^\d+$/.test(raw) || !Number.isInteger(port) || port < 1 || port > 65535) {
    toast("The MCP port must be a whole number between 1 and 65535", "error");
    if (mcpStatusSnapshot) els.mcpPort.value = String(mcpStatusSnapshot.port);
    return;
  }
  try {
    renderMcpStatus(await api.mcpSetPort(port));
    toast(`MCP port set to ${port}`, "success");
  } catch (error) {
    toast(String(error), "error");
    refreshMcpStatus();
  }
}

async function onMcpRegenerateToken() {
  try {
    renderMcpStatus(await api.mcpRegenerateToken());
    toast("New token generated: update your MCP clients", "info");
  } catch (error) {
    toast(String(error), "error");
  }
}

async function copyMcpText(text, label) {
  if (!text) { toast(`Nothing to copy: ${label}`, "error"); return; }
  const ok = await copyToClipboard(text);
  toast(ok ? `${label} copied to clipboard` : "Unable to copy to clipboard", ok ? "success" : "error");
}

// ---------------------------------------------------------------------------
// MCP bridge: the embedded server reads and edits the open document here
// ---------------------------------------------------------------------------

// Heartbeat: the server treats the editor as detached when this stops (webview
// reload or crash), so it never edits a stale copy.
// It runs for as long as the window is alive, welcome screen included, so MCP
// tools can open a document in an editor that has no diagram yet.
setInterval(() => {
  api.mcpAttach().catch(() => {});
}, 5000);

// Response of the `get_document` action: LiveDocument { path, markdown, diagram }.
async function currentLiveDocument() {
  if (!S.diagram) throw "No diagram is open in the editor";
  const markdown = await api.encodeMarkdown(S.diagram);
  return { path: S.filePath, markdown, diagram: S.diagram };
}

function incomingKind(payload) {
  return payload.diagram?.kind;
}

// Payload of the `apply_document` action: { path, markdown, diagram, dirty, open }.
function applyLiveDocument(payload) {
  const opensDocument = payload.open === true;
  if (!S.diagram || (opensDocument && incomingKind(payload) !== S.diagram.kind)) {
    // Welcome screen, or a new document of another kind: open it in the editor.
    if (S.diagram && S.dirty) {
      throw "The editor has unsaved changes: save or discard them before opening another document";
    }
    loadIntoEditor({
      diagram: payload.diagram,
      markdown: String(payload.markdown ?? ""),
      path: payload.path ?? null,
      dirty: Boolean(payload.dirty),
    });
    toast("Diagram opened through MCP", "info");
    return;
  }
  const incoming = normalizeDiagram(payload.diagram);
  if (!incoming.id) incoming.id = S.diagram.id;
  if (incoming.kind !== S.diagram.kind) {
    throw `Diagram type mismatch: the editor holds «${S.diagram.kind}», received «${incoming.kind}»`;
  }
  if (opensDocument) {
    if (S.dirty) {
      throw "The editor has unsaved changes: save or discard them before opening another document";
    }
    // A different document: the history of the old one must not be undone into it.
    S.undo = [];
    S.redo = [];
    S.dirty = false;
  } else {
    pushUndo();
  }
  S.diagram = incoming;
  S.lastMarkdown = String(payload.markdown ?? "");
  const livePath = livePathFor(S.filePath, payload);
  if (livePath !== S.filePath) {
    S.filePath = livePath;
    if (livePath) startWatch(livePath, null);
    else stopWatch();
  }
  ensureValidSelection();
  S.connectMode = null;
  S.connectPointer = null;
  S.hoverTargetId = null;
  S.interaction = null;
  mdToken += 1;
  clearTimeout(mdRefreshTimer);
  mdRefreshTimer = null;
  const discardedMdEdits = S.mdDirty;
  S.mdDirty = false;
  els.mdEditor.value = S.lastMarkdown;
  hideMdError();
  syncTopbar();
  renderPalette();
  renderInspector();
  updateConnectBanner();
  updateUndoButtons();
  fitView();
  if (payload.dirty) markDirty();
  else { updateDirtyUI(); refreshWarnings(); }
  if (discardedMdEdits) toast("Markdown editor updated by an external agent; unapplied edits were discarded.", "info");
  toast("Diagram updated through MCP", "info");
}

async function handleMcpRequest(request) {
  if (!request || typeof request.id !== "number") return;
  try {
    let result = null;
    if (request.action === "get_document") result = await currentLiveDocument();
    else if (request.action === "apply_document") applyLiveDocument(request.payload ?? {});
    else throw `unsupported bridge action: ${request.action}`;
    await api.mcpRespond(request.id, true, result, null);
  } catch (error) {
    try {
      await api.mcpRespond(request.id, false, null, String(error));
    } catch (respondError) {
      console.error("Unable to send MCP error response", respondError);
    }
  }
}

function onTitleFocus() {
  titleSnapshot = snapshotDiagram();
  delete els.docTitle.dataset.undoPushed;
}

function onTitleInput() {
  if (!S.diagram) return;
  if (titleSnapshot && !els.docTitle.dataset.undoPushed) {
    pushUndoSnapshot(titleSnapshot);
    els.docTitle.dataset.undoPushed = "1";
  }
  S.diagram.title = els.docTitle.value;
  markDirty();
  scheduleMdRefresh();
}

function wireEvents() {
  // Welcome
  els.welcomeGrid.addEventListener("click", (event) => {
    const newBtn = event.target.closest("[data-new-kind]");
    if (newBtn) { openNew(newBtn.dataset.newKind, { example: false }); return; }
    const exampleBtn = event.target.closest("[data-example-kind]");
    if (exampleBtn) { openNew(exampleBtn.dataset.exampleKind, { example: true }); return; }
    const card = event.target.closest(".dcard");
    if (!card) return;
    const title = card.querySelector(".dcard-title")?.textContent || "";
    if (title) openNew(card.dataset.kind, { example: false });
  });
  els.recentList.addEventListener("click", (event) => {
    const chip = event.target.closest("[data-recent-path]");
    if (chip) openRecent(chip.dataset.recentPath);
  });
  els.welcomeOpen.addEventListener("click", () => openFileFlow());
  els.welcomeTheme.addEventListener("click", () => toggleTheme());
  els.welcomeProfile.addEventListener("click", () => openProfileModal());
  els.settingsProfile.addEventListener("click", () => openProfileModal());
  els.layoutDirection.addEventListener("change", () => {
    S.store.layoutDirection = els.layoutDirection.value;
    persistStore();
  });

  // Topbar
  els.btnHome.addEventListener("click", () => goHome());
  els.btnNew.addEventListener("click", () => openNewModal());
  els.btnOpen.addEventListener("click", () => openFileFlow());
  els.btnImport.addEventListener("click", () => openImportModal());
  els.btnSave.addEventListener("click", () => saveFileFlow(false));
  els.btnExport.addEventListener("click", () => openExportModal());
  els.btnUndo.addEventListener("click", () => undo());
  els.btnRedo.addEventListener("click", () => redo());
  els.btnTheme.addEventListener("click", () => toggleTheme());
  els.btnLayout.addEventListener("click", () => runAutoLayout());
  els.btnLock.addEventListener("click", () => toggleLockSelected());
  els.btnWarnings.addEventListener("click", () => setWarningsOpen(els.layoutWarnings.classList.contains("hidden")));
  els.warnClose.addEventListener("click", () => setWarningsOpen(false));
  els.warnList.addEventListener("click", (event) => {
    const item = event.target.closest("[data-warn-index]");
    if (!item || !S.diagram) return;
    const warning = S.warnings.items[Number(item.dataset.warnIndex)];
    if (warning) selectWarningTarget(warning);
  });
  els.btnSettings.addEventListener("click", () => setSettingsPanelOpen(els.settingsPanel.classList.contains("hidden")));
  els.settingsClose.addEventListener("click", () => setSettingsPanelOpen(false));
  els.settingSmart.addEventListener("change", () => onSettingChange("smartLayout", els.settingSmart.checked));
  els.settingCrossings.addEventListener("change", () => onSettingChange("countCrossingsAsErrors", els.settingCrossings.checked));
  els.btnMcp.addEventListener("click", () => setMcpPanelOpen(els.mcpPanel.classList.contains("hidden")));
  els.mcpClose.addEventListener("click", () => setMcpPanelOpen(false));
  els.mcpEnabled.addEventListener("change", () => onMcpEnabledChange());
  els.mcpPort.addEventListener("change", () => onMcpPortChange());
  els.mcpCopyEndpoint.addEventListener("click", () => copyMcpText(els.mcpEndpoint.textContent, "Endpoint"));
  els.mcpTokenCopy.addEventListener("click", () => copyMcpText(els.mcpToken.value, "Token"));
  els.mcpTokenRegen.addEventListener("click", () => onMcpRegenerateToken());
  els.mcpCopyConfig.addEventListener("click", () => copyMcpText(els.mcpConfig.textContent, "Client configuration"));
  els.mcpCopyGuide.addEventListener("click", () => copyMcpText(els.mcpGuide.value, "Agent guide"));
  els.reloadNow.addEventListener("click", () => reloadFromDisk());
  els.reloadDismiss.addEventListener("click", () => dismissReload());
  els.docTitle.addEventListener("focus", onTitleFocus);
  els.docTitle.addEventListener("input", onTitleInput);
  els.docTitle.addEventListener("keydown", (event) => {
    if (event.key === "Enter") { event.preventDefault(); els.docTitle.blur(); }
  });
  els.docTitle.addEventListener("blur", () => { titleSnapshot = null; });

  // Palette
  els.paletteElements.addEventListener("click", (event) => {
    const item = event.target.closest("[data-add-kind]");
    if (item) addElement(item.dataset.addKind, null);
  });
  els.paletteElements.addEventListener("dragstart", (event) => {
    const item = event.target.closest("[data-add-kind]");
    if (!item) return;
    const kind = item.dataset.addKind;
    S.draggingPaletteKind = kind;
    try {
      event.dataTransfer.setData("application/x-flexuml-element", kind);
      event.dataTransfer.setData("text/plain", kind);
      event.dataTransfer.effectAllowed = "copy";
    } catch { /* ignore */ }
  });
  els.paletteElements.addEventListener("dragend", () => { S.draggingPaletteKind = null; });
  els.paletteRelations.addEventListener("click", (event) => {
    const item = event.target.closest("[data-rel-kind]");
    if (item) activateRelation(item.dataset.relKind);
  });

  // Canvas
  els.canvas.addEventListener("pointerdown", onCanvasPointerDown);
  els.canvas.addEventListener("wheel", onCanvasWheel, { passive: false });
  els.canvas.addEventListener("dragover", onCanvasDragOver);
  els.canvas.addEventListener("drop", onCanvasDrop);
  els.canvas.addEventListener("dblclick", onCanvasDoubleClick);
  els.canvasWrap.addEventListener("wheel", (event) => { if (event.target === els.canvasWrap) onCanvasWheel(event); }, { passive: false });
  els.connectBanner.addEventListener("click", (event) => {
    if (event.target.closest("#connect-cancel")) {
      cancelConnect();
      renderRelationsPalette();
    }
  });

  // Zoom
  els.zoomIn.addEventListener("click", () => zoomBy(1.2));
  els.zoomOut.addEventListener("click", () => zoomBy(1 / 1.2));
  els.zoomFit.addEventListener("click", () => fitView());

  // Tabs
  els.tabs.forEach((btn) => btn.addEventListener("click", () => setActiveTab(btn.dataset.tab)));

  // Markdown tab
  els.mdEditor.addEventListener("input", () => {
    S.mdDirty = true;
    mdToken += 1;
    hideMdError();
  });
  els.mdEditor.addEventListener("keydown", (event) => {
    if ((event.ctrlKey || event.metaKey) && event.key === "Enter") {
      event.preventDefault();
      applyMarkdownFromEditor();
    } else if (event.key === "Tab") {
      event.preventDefault();
      const start = els.mdEditor.selectionStart;
      const end = els.mdEditor.selectionEnd;
      els.mdEditor.value = `${els.mdEditor.value.slice(0, start)}  ${els.mdEditor.value.slice(end)}`;
      els.mdEditor.selectionStart = els.mdEditor.selectionEnd = start + 2;
      S.mdDirty = true;
      mdToken += 1;
      clearTimeout(mdRefreshTimer);
      mdRefreshTimer = null;
      hideMdError();
    }
  });
  els.mdApply.addEventListener("click", () => applyMarkdownFromEditor());
  els.mdRefresh.addEventListener("click", () => refreshMarkdownFromDiagram({ force: true }).then(() => toast("Markdown regenerated from the diagram", "info")));
  els.mdCopy.addEventListener("click", async () => {
    const ok = await copyToClipboard(els.mdEditor.value);
    toast(ok ? "Markdown copied to clipboard" : "Unable to copy to clipboard", ok ? "success" : "error");
  });

  // Global
  window.addEventListener("pointermove", onWindowPointerMove);
  window.addEventListener("pointerup", onWindowPointerUp);
  window.addEventListener("pointercancel", onWindowPointerUp);
  window.addEventListener("keydown", onKeyDown);
  window.addEventListener("keyup", onKeyUp);
  window.addEventListener("blur", () => {
    spacePressed = false;
    els.canvas.classList.remove("pan-mode");
  });
  window.addEventListener("resize", () => requestRender());
  window.addEventListener("beforeunload", (event) => {
    if (S.dirty && S.screen === "editor") {
      event.preventDefault();
      event.returnValue = "";
    }
  });
}

// ---------------------------------------------------------------------------
// Boot
// ---------------------------------------------------------------------------

function handleHashRoute() {
  const hash = (location.hash || "").replace(/^#/, "").trim();
  if (!hash) return false;
  const [route, arg] = hash.split("/");
  const kind = decodeURIComponent(arg || "");
  if (!kind || !S.kindMap[kind]) return false;
  if (route === "example") {
    openNew(kind, { example: true }).then(() => {
      if (location.hash.includes("markdown")) setActiveTab("markdown");
    });
    return true;
  }
  if (route === "new") { openNew(kind, { example: false }); return true; }
  return false;
}

async function boot() {
  await loadStore();
  loadSettings();
  // The local paint cache is only a fallback when settings.json could not be read.
  const storedTheme = S.store.theme || (storeLoaded ? "" : localStorage.getItem(THEME_KEY));
  const preferred = window.matchMedia && window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
  applyTheme(storedTheme || preferred, false);
  applyIcons(document);
  wireEvents();

  try {
    const catalog = await api.getCatalog();
    S.catalog = catalog;
    for (const spec of catalog.diagrams || []) {
      S.kindMap[spec.id] = spec;
      for (const el of spec.elements || []) S.elementSpecs[el.id] = el;
      for (const rel of spec.relationships || []) S.relSpecs[rel.id] = rel;
    }
  } catch (error) {
    toast(`Unable to load catalog: ${String(error)}`, "error");
  }

  const catalogDiagrams = S.catalog?.diagrams || [];
  els.statKinds.textContent = String(catalogDiagrams.length);
  els.statElements.textContent = String(S.catalog?.elementCount ?? Object.keys(S.elementSpecs).length);
  els.statRelationships.textContent = String(S.catalog?.relationshipCount ?? Object.keys(S.relSpecs).length);

  if (S.store.layoutDirection) els.layoutDirection.value = S.store.layoutDirection;
  renderWelcome();
  renderRecent();
  updateUndoButtons();
  updateZoomLabel();
  renderCanvas();
  updateLockButton();
  applyIcons(document);
  refreshMcpStatus();
  onMcpRequest(handleMcpRequest).catch(() => {});
  restorePanels();
  window.addEventListener("beforeunload", () => { if (storeTimer) flushStore(); });

  // Debug / automation hooks (used by headless UI checks)
  window.__flexuml = {
    state: () => S,
    open: (kind, example = true) => openNew(kind, { example }),
    select: (id) => selectElement(id),
    setTab: (tab) => setActiveTab(tab),
    openExport: () => openExportModal(),
    save: () => saveFileFlow(false),
    layout: () => runAutoLayout(),
    toggleLock: () => toggleLockSelected(),
    warnings: () => S.warnings.items,
    openMcp: () => setMcpPanelOpen(true),
    openSettings: () => setSettingsPanelOpen(true),
    settings: () => ({ ...S.settings }),
    store: () => S.store,
    openProfile: () => openProfileModal(),
    exportBytes: (format) => api.exportDiagramBytes(S.diagram, format),
  };

  handleHashRoute();
  if (!runtime.isTauri) {
    document.documentElement.dataset.runtime = "mock";
  }
  appVersion().then((version) => {
    const pill = document.getElementById("app-version");
    if (pill && version) {
      pill.textContent = `v${version}`;
      pill.hidden = false;
    }
  });
}

boot();
