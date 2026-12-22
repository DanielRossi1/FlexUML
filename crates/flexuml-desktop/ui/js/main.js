// FlexUML — frontend application (driving adapter UI).
// Owns view state, interactions and panels; all domain operations are
// delegated to the backend through the bridge (Tauri commands or mock).

import { applyIcons, icon, escapeHtml as esc } from "./icons.js";
import { livePathFor } from "./live-document.js";
import { welcomeThumb } from "./thumbs.js";
import { mountStylePanel } from "./style-panel.js";
import { renderBlockPalette, BLOCK_DRAG_TYPE } from "./block-palette.js";
import { validateBlock, blockFits, blockBounds, blockFromSelection, placeBlock, blocksFile, parseBlocksFile } from "./blocks.js";
import {
  addImage, documentBytes, hidePictures, naturalSize, readPicture, usedImages, pictureOf,
  MAX_DOCUMENT_BYTES, PICTURE_ACCEPT,
} from "./images.js";
import { figureArea } from "./nn.js";
import {
  BACK_LAYER_KINDS, isLifeline, elementById, selectionRect, isDense,
  anchorPoint, diagramBounds, elementFrontMarkup, elementBackMarkup,
  relationshipMarkup, relationshipLabelMarkup, sequenceLayout, paletteGlyph,
  effectiveElementColor, effectiveRelationshipColor, effectiveLineWeight,
  relationshipGlyph, relationshipPolyline, polylineSignature, noteLines,
} from "./shapes.js";
import {
  alignMoves, distributeMoves, topLevelIds, boxesInside,
  mayHaveContainer, containerChoices, containerAtPoint, parentAfterMove, subtreeIds, dropOutcome, spotIn, hasRoom,
  containerPadding, headerHeight, innerArea, insideArea, freeSpot, innerWaypoints, canContain,
} from "./arrange.js";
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
  btnRoute: $("#btn-route"),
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
  paletteBlocks: $("#palette-blocks"),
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
  settingNodeNode: $("#setting-spacing-node-node"),
  settingNodeEdge: $("#setting-spacing-node-edge"),
  settingEdgeEdge: $("#setting-spacing-edge-edge"),
  settingSpacingReset: $("#setting-spacing-reset"),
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

// Layout spacing margins (diagram units). The keys match the backend LayoutOptionsDto.
const SPACING_DEFAULTS = { nodeNode: 24, nodeEdge: 24, edgeEdge: 16 };
const SPACING_MIN = 4; // mirrors flexuml_domain MARGIN_RANGE
const SPACING_MAX = 200;

const S = {
  catalog: null,
  kindMap: {},
  elementSpecs: {},
  relSpecs: {},
  screen: "welcome",
  diagram: null,
  selection: { type: "diagram", id: null },
  marquee: null,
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
  // Containers that would receive what is being dragged.
  dropTargets: new Set(),
  interaction: null,
  lastPointerWorld: null,
  warnings: { items: [], elements: new Set(), relationships: new Set(), blocking: 0 },
  // Relationship label anchors chosen by the backend (id -> point), refreshed with the warnings.
  labelAnchors: new Map(),
  // View of the persisted editor settings (see `S.store`), loaded at boot.
  settings: { smartLayout: true, countCrossingsAsErrors: false, ...SPACING_DEFAULTS },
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
    nodeNodeSpacing: SPACING_DEFAULTS.nodeNode, nodeEdgeSpacing: SPACING_DEFAULTS.nodeEdge, edgeEdgeSpacing: SPACING_DEFAULTS.edgeEdge,
    panels: {}, recents: [], blocks: [],
  };
}

// Clamps a spacing to SPACING_MIN..SPACING_MAX (whole units). Anything that is
// not a finite number, including an empty input, becomes the fallback.
function spacingValue(value, fallback) {
  const number = typeof value === "number" ? value : (typeof value === "string" && value.trim() !== "" ? Number(value) : NaN);
  if (!Number.isFinite(number)) return fallback;
  return Math.min(SPACING_MAX, Math.max(SPACING_MIN, Math.round(number)));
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
      format: ["mermaid", "plantuml", "svg", "png", "pdf"].includes(r.export?.format) ? r.export.format : base.export.format,
      scale: Number.isFinite(r.export?.scale) && r.export.scale > 0 ? r.export.scale : base.export.scale,
      folder: text(r.export?.folder),
    },
    palette: text(r.palette),
    theme: r.theme === "dark" || r.theme === "light" ? r.theme : "",
    layoutDirection: r.layoutDirection === "TB" || r.layoutDirection === "LR" ? r.layoutDirection : "",
    smartLayout: r.smartLayout !== false,
    countCrossingsAsErrors: r.countCrossingsAsErrors === true,
    nodeNodeSpacing: spacingValue(r.nodeNodeSpacing, SPACING_DEFAULTS.nodeNode),
    nodeEdgeSpacing: spacingValue(r.nodeEdgeSpacing, SPACING_DEFAULTS.nodeEdge),
    edgeEdgeSpacing: spacingValue(r.edgeEdgeSpacing, SPACING_DEFAULTS.edgeEdge),
    panels: r.panels && typeof r.panels === "object" ? { ...r.panels } : {},
    blocks: Array.isArray(r.blocks) ? r.blocks.filter((block) => block && typeof block === "object") : [],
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
  S.settings = {
    smartLayout: S.store.smartLayout,
    countCrossingsAsErrors: S.store.countCrossingsAsErrors,
    nodeNode: S.store.nodeNodeSpacing,
    nodeEdge: S.store.nodeEdgeSpacing,
    edgeEdge: S.store.edgeEdgeSpacing,
  };
}

const PRESET_COLORS = ["#4f46e5", "#0ea5e9", "#10b981", "#f59e0b", "#ec4899", "#ef4444", "#64748b"];

const modalStack = [];
let mdRefreshTimer = null;
let mdToken = 0;
let renderQueued = false;
let viewQueued = false;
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

// Per-document layout spacing. Null means the defaults.
function normalizeLayout(layout) {
  if (!layout || typeof layout !== "object") return null;
  const pick = (value, fallback) =>
    Number.isFinite(Number(value)) && value != null ? Math.min(SPACING_MAX, Math.max(SPACING_MIN, Number(value))) : fallback;
  const margins = {
    nodeNode: pick(layout.nodeNode, SPACING_DEFAULTS.nodeNode),
    nodeEdge: pick(layout.nodeEdge, SPACING_DEFAULTS.nodeEdge),
    edgeEdge: pick(layout.edgeEdge, SPACING_DEFAULTS.edgeEdge),
  };
  return Object.keys(SPACING_DEFAULTS).every((key) => margins[key] === SPACING_DEFAULTS[key]) ? null : margins;
}

const PORT_SIDES = ["top", "right", "bottom", "left"];

function normalizeSide(value) {
  const side = value == null ? "" : String(value).trim().toLowerCase();
  return PORT_SIDES.includes(side) ? side : null;
}

// Pictures stay out of the undo history: a snapshot holds a short token in
// place of each data URI.
const pictureTokens = new Map();
const tokenPictures = new Map();

function pictureToken(uri) {
  let token = pictureTokens.get(uri);
  if (!token) {
    token = `~${pictureTokens.size + 1}`;
    pictureTokens.set(uri, token);
    tokenPictures.set(token, uri);
  }
  return token;
}

function normalizeImages(images) {
  const out = {};
  if (!images || typeof images !== "object") return out;
  for (const [id, value] of Object.entries(images)) {
    if (typeof value === "string" && id !== "__proto__") out[id] = tokenPictures.get(value) || value;
  }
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
    images: normalizeImages(out.images),
    layout: normalizeLayout(out.layout),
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
          locked: rel.locked === true,
          sourceSide: normalizeSide(rel.sourceSide),
          targetSide: normalizeSide(rel.targetSide),
          props: rel.props && typeof rel.props === "object" ? { ...rel.props } : {},
        }))
      : [],
  };
}

// ---------------------------------------------------------------------------
// Layout guardrails, lock and warnings
// ---------------------------------------------------------------------------

// The single selected element. Null for no selection and for a multi-selection.
function selectedElement() {
  if (!S.diagram || S.selection.type !== "element" || isMultiSelection()) return null;
  return elementById(S.diagram, S.selection.id);
}

// Ids of the selected elements ({ type: "element", id, ids }: `id` is the
// primary one, `ids` every selected element). [] when no element is selected.
function selectedIds() {
  const sel = S.selection;
  if (!S.diagram || sel.type !== "element") return [];
  const ids = sel.ids && sel.ids.length ? sel.ids : [sel.id];
  return ids.filter((id) => elementById(S.diagram, id));
}

function isMultiSelection() {
  return selectedIds().length > 1;
}

function setElementSelection(ids, primary = ids[ids.length - 1]) {
  if (!ids.length) { S.selection = { type: "diagram", id: null }; return; }
  S.selection = { type: "element", id: primary, ids: [...ids] };
}

// Elements that move together for `ids`: the top-level ones (a selected
// container carries its selected children) and their unlocked descendants.
function groupMoveSet(ids) {
  const parentOf = (id) => elementById(S.diagram, id)?.parent || null;
  const roots = topLevelIds(ids, parentOf);
  const moved = new Set();
  const visit = (id, root) => {
    if (moved.has(id)) return;
    const el = elementById(S.diagram, id);
    if (!el || (!root && el.locked)) return;
    moved.add(id);
    for (const child of S.diagram.elements) if (child.parent === id) visit(child.id, false);
  };
  for (const id of roots) visit(id, true);
  return { roots, ids: [...moved] };
}

function issueKey(issue) {
  return `${issue.kind}|${[...issue.elements].sort().join(",")}|${[...issue.relationships].sort().join(",")}`;
}

// Layout checks and routing run in the backend only. While a move is dragged
// the elements follow the pointer and the arrows are drawn from their stored
// route; when the move ends the backend re-routes the attached arrows and
// reports node spacing conflicts (see settleGeometryChange).

// Keys of the node spacing conflicts that already involve `ids` (baseline of a move).
async function conflictKeys(ids, diagram = S.diagram) {
  if (!diagram || !smartLayoutOn()) return new Set();
  try {
    const result = await api.settleMove(diagram, ids, false, layoutOptions());
    return new Set(result.conflicts.map(issueKey));
  } catch {
    return new Set();
  }
}

// Moves wait here until a reply covers them. Only the latest request counts.
let pendingGestures = [];
let settleSeq = 0;

function geometryOf(el) {
  return { x: el.x, y: el.y, width: el.width, height: el.height, parent: el.parent };
}

// Two moves of the same element are judged together, from the older start.
function mergeGestures(older, newer) {
  return {
    diagram: newer.diagram,
    ids: new Set([...older.ids, ...newer.ids]),
    before: new Map([...newer.before, ...older.before]),
    snapshots: [...older.snapshots, ...newer.snapshots],
    previous: older.previous,
    baseline: Promise.all([older.baseline, newer.baseline]).then(([first, second]) => new Set([
      ...first,
      ...[...second].filter((key) => !key.split("|")[1].split(",").some((id) => older.ids.has(id))),
    ])),
    bypass: newer.bypass,
    created: [...older.created, ...newer.created],
  };
}

// Finishes a move, resize or nudge of `ids`. With smart routing on, the backend
// re-routes the attached arrows and reports node spacing conflicts. A move that
// introduces new conflicts is undone unless `bypass` (Alt) is set.
async function settleGeometryChange(ids, { baseline, snapshot, bypass, created = [] }) {
  const diagram = S.diagram;
  if (!diagram) return;
  const previous = JSON.parse(snapshot);
  const before = new Map();
  for (const id of ids) {
    const old = elementById(previous, id);
    if (old) before.set(id, geometryOf(old));
  }
  let gesture = { diagram, ids: new Set(ids), before, snapshots: [snapshot], previous, baseline: baseline || new Set(), bypass, created };
  const apart = [];
  for (const other of pendingGestures) {
    if (other.diagram !== diagram) continue;
    if ([...other.ids].some((id) => gesture.ids.has(id))) gesture = mergeGestures(other, gesture);
    else apart.push(other);
  }
  pendingGestures = [...apart, gesture];
  await runSettle();
}

async function runSettle() {
  const diagram = S.diagram;
  pendingGestures = pendingGestures.filter((gesture) => gesture.diagram === diagram);
  if (!diagram || !pendingGestures.length) return;
  const seq = ++settleSeq;
  const edits = editSeq;
  const smart = smartLayoutOn();
  const ids = [...new Set(pendingGestures.flatMap((gesture) => [...gesture.ids]))].filter((id) => elementById(diagram, id));
  const lockedBefore = new Set(diagram.relationships.filter((rel) => rel.locked).map((rel) => rel.id));
  let settled = null;
  // Without smart routing a locked route still follows its elements.
  if (smart || lockedBefore.size) {
    try {
      settled = await api.settleMove(diagram, ids, smart, layoutOptions(), pendingGestures[0].previous);
    } catch (error) {
      toast(String(error), "error");
    }
  }
  const baselines = await Promise.all(pendingGestures.map((gesture) => gesture.baseline));
  // An older reply, or a diagram replaced meanwhile (undo, open, MCP).
  if (seq !== settleSeq || S.diagram !== diagram) return;
  // A drag in progress settles again when it ends.
  if (S.interaction && (S.interaction.type === "drag" || S.interaction.type === "resize")) return;
  if (editSeq !== edits) { await runSettle(); return; } // edited meanwhile: ask again

  if (settled && smart) {
    const blocked = pendingGestures.filter((gesture, index) => !gesture.bypass && settled.conflicts.some(
      (issue) => issue.elements.some((id) => gesture.ids.has(id)) && !baselines[index].has(issueKey(issue)),
    ));
    if (blocked.length) {
      for (const gesture of blocked) revertGesture(gesture);
      pendingGestures = pendingGestures.filter((gesture) => !blocked.includes(gesture));
      ensureValidSelection();
      markDirty();
      updateUndoButtons();
      syncTopbar();
      refreshElementInspector();
      renderCanvas();
      scheduleMdRefresh();
      const what = blocked.some((gesture) => gesture.created.length) ? "Drop" : "Move";
      toast(`${what} blocked by the layout guardrails (hold Alt to bypass)`, "error");
      await runSettle();
      return;
    }
  }
  let rerouted = false;
  if (settled) {
    const routed = new Map(settled.diagram.relationships.map((rel) => [rel.id, rel.waypoints]));
    for (const rel of diagram.relationships) {
      // Without smart routing only locked routes follow. A route locked after the request stays.
      if (rel.locked ? !lockedBefore.has(rel.id) : !smart) continue;
      const waypoints = routed.get(rel.id);
      if (!waypoints || JSON.stringify(waypoints) === JSON.stringify(rel.waypoints)) continue;
      rel.waypoints = waypoints.map((p) => ({ x: p.x, y: p.y }));
      rerouted = true;
    }
  }
  const done = pendingGestures;
  pendingGestures = [];
  if (rerouted) {
    markDirty();
    scheduleMdRefresh();
  }
  renderCanvas();
  announceContainers(done);
}

// Keeps the arrows inside moved containers in step with `ids`.
function followInnerArrows(previous, ids, diagram = S.diagram) {
  const bends = innerWaypoints(diagram.elements, previous, new Set(ids));
  for (const rel of diagram.relationships) {
    if (bends.has(rel.id) && !rel.locked) rel.waypoints = bends.get(rel.id);
  }
}

// Puts the moved elements (and their parent) back, and takes the move out of
// the undo history. Edits made while waiting are kept.
function revertGesture(gesture) {
  const created = new Set(gesture.created);
  const restore = (diagram) => {
    diagram.elements = diagram.elements.filter((el) => !created.has(el.id));
    diagram.relationships = diagram.relationships.filter((rel) => !created.has(rel.from) && !created.has(rel.to));
    for (const [id, geometry] of gesture.before) {
      const el = elementById(diagram, id);
      if (el) Object.assign(el, geometry);
    }
    followInnerArrows(gesture.previous, gesture.ids, diagram);
    return diagram;
  };
  restore(S.diagram);
  const first = S.undo.indexOf(gesture.snapshots[0]);
  if (first < 0) return;
  const own = new Set(gesture.snapshots);
  const later = S.undo.slice(first).filter((snap) => !own.has(snap))
    .map((snap) => JSON.stringify(restore(JSON.parse(snap))));
  S.undo.length = first;
  S.undo.push(...later);
}

// Called before history replaces the diagram: the moves still waiting.
function unsettledGestures() {
  return pendingGestures.filter((gesture) => gesture.diagram === S.diagram);
}

// Undo and redo drop a pending settle. If an earlier move is still part of the
// restored diagram, settle it once so its arrows are routed.
function settleRestored(waiting) {
  const diagram = S.diagram;
  const kept = waiting.filter((gesture) => [...gesture.ids].some((id) => {
    const now = elementById(diagram, id);
    const start = elementById(gesture.previous, id);
    return now && start && JSON.stringify(geometryOf(now)) !== JSON.stringify(geometryOf(start));
  }));
  if (!kept.length) return;
  pendingGestures = [{
    diagram, ids: new Set(kept.flatMap((gesture) => [...gesture.ids])), before: new Map(), snapshots: [],
    previous: kept[0].previous, baseline: new Set(), bypass: true, created: [],
  }];
  runSettle().catch((error) => toast(String(error), "error"));
}

// Redraws the element inspector without taking the focus from a field in use.
function refreshElementInspector() {
  const active = document.activeElement;
  if (active && els.propsPanel.contains(active) && active.matches("input, textarea")) {
    const el = selectedElement();
    if (el) updateInspectorGeometry(el);
    return;
  }
  renderInspector();
}

// ---------------------------------------------------------------------------
// Containment
// ---------------------------------------------------------------------------

function isBackKind(kind) {
  return !!S.elementSpecs[kind]?.backLayer;
}

function elementName(el) {
  return el.name || S.elementSpecs[el.kind]?.label || el.id;
}

// Parent each of `roots` gets where it now is. `moving` are all elements in the move.
function parentsAfterMove(roots, moving, previous) {
  const travelling = new Set(moving);
  const result = new Map();
  for (const id of roots) {
    const el = elementById(S.diagram, id);
    const before = previous.get(id);
    if (el && before) result.set(id, parentAfterMove(S.diagram.elements, el, before, travelling, isBackKind));
  }
  return result;
}

function adoptContainers(roots, moving, snapshot) {
  const old = JSON.parse(snapshot);
  const previous = new Map(roots.map((id) => [id, elementById(old, id)]));
  for (const [id, parent] of parentsAfterMove(roots, moving, previous)) elementById(S.diagram, id).parent = parent;
}

// What the drag in progress would do to each of its roots if dropped now.
function dragOutcomes(it) {
  const moving = new Set(it.ids);
  const margins = layoutOptions();
  return it.roots.map((id) => {
    const el = elementById(S.diagram, id);
    if (!el) return null;
    const before = { ...geometryOf(el), ...it.origins.get(id) };
    const grabbed = subtreeIds(S.diagram.elements, id).has(it.id);
    return { el, ...dropOutcome(S.diagram.elements, el, before, moving, isBackKind, margins, grabbed ? it.pointer : null) };
  }).filter(Boolean);
}

// Ends a drag: parents change, elements placed in a container move inside it,
// containers grow, then the whole gesture settles as one.
async function finishDrag(it, bypass) {
  const diagram = S.diagram;
  const outcomes = dragOutcomes(it);
  for (const { el, parent } of outcomes) el.parent = parent;
  const placed = outcomes.filter((outcome) => outcome.place).map((outcome) => outcome.el);
  for (const el of placed) {
    const spot = spotIn(diagram.elements, elementById(diagram, el.parent), el, layoutOptions(), isBackKind);
    const dx = spot.x - el.x;
    const dy = spot.y - el.y;
    const own = subtreeIds(diagram.elements, el.id);
    for (const item of diagram.elements) {
      if (own.has(item.id) && it.ids.includes(item.id)) { item.x += dx; item.y += dy; }
    }
  }
  if (placed.length) followInnerArrows(it.previous, it.ids);
  markDirty();
  scheduleMdRefresh();
  renderInspector();
  renderCanvas();
  for (const el of placed) {
    await growContainers(diagram, el.id);
    if (S.diagram !== diagram) return;
  }
  const previous = JSON.parse(it.snapshot);
  const grown = resizedIds(previous, diagram);
  if (grown.length) {
    markDirty();
    scheduleMdRefresh();
    renderCanvas();
  }
  const ids = [...new Set([...it.ids, ...grown])];
  // Grown containers are judged by the guardrails like anything moved.
  const baseline = grown.length ? conflictKeys(ids, previous) : it.baseline;
  await settleGeometryChange(ids, { baseline, snapshot: it.snapshot, bypass });
}

// Elements whose size differs from the one in `previous`.
function resizedIds(previous, diagram) {
  return diagram.elements.filter((item) => {
    const was = elementById(previous, item.id);
    return was && (was.width !== item.width || was.height !== item.height);
  }).map((item) => item.id);
}

// One short message when a gesture changed containers.
function announceContainers(gestures) {
  const changes = [];
  for (const gesture of gestures) {
    for (const [id, before] of gesture.before) {
      const el = elementById(S.diagram, id);
      if (el && (el.parent || null) !== (before.parent || null)) changes.push({ el, from: before.parent, to: el.parent });
    }
  }
  if (!changes.length) return;
  refreshElementInspector();
  const subject = changes.length === 1 ? `«${elementName(changes[0].el)}»` : `${changes.length} elements`;
  const host = (id) => {
    const el = id && elementById(S.diagram, id);
    return el ? `«${elementName(el)}»` : null;
  };
  const into = new Set(changes.map((change) => change.to));
  const from = new Set(changes.map((change) => change.from));
  if (into.size === 1 && host(changes[0].to)) toast(`${subject} moved into ${host(changes[0].to)}`, "info");
  else if (into.size === 1 && from.size === 1 && host(changes[0].from)) toast(`${subject} moved out of ${host(changes[0].from)}`, "info");
  else toast(`${subject} changed container`, "info");
}

// Container a palette element dropped at `point` goes into.
function paletteHost(kind, point) {
  if (!mayHaveContainer(kind)) return null;
  const size = S.elementSpecs[kind];
  if (!size) return null;
  const margins = layoutOptions();
  const child = { id: null, x: point.x - size.width / 2, y: point.y - size.height / 2, width: size.width, height: size.height };
  return containerAtPoint(S.diagram.elements, kind, point, isBackKind,
    (host) => !host.locked || hasRoom(S.diagram.elements, host, child, margins, isBackKind));
}

// Grows the containers around `childId` where it does not fit. Never shrinks.
async function growContainers(diagram, childId) {
  let child = elementById(diagram, childId);
  const seen = new Set();
  while (child && child.parent && !seen.has(child.parent)) {
    const host = elementById(diagram, child.parent);
    if (!host || host.locked) return;
    seen.add(host.id);
    const margins = layoutOptions();
    if (!insideArea(child, innerArea(host, margins, isBackKind))) {
      let fitted = null;
      try {
        fitted = await api.fitContainer(diagram, host.id, margins);
      } catch (error) {
        toast(String(error), "error");
      }
      if (S.diagram !== diagram) return;
      const pad = containerPadding(margins);
      const header = headerHeight(host.kind, isBackKind);
      const boxes = [host, { x: child.x - pad, y: child.y - header, width: child.width + 2 * pad, height: child.height + header + pad }];
      const fit = fitted && fitted.elements.find((el) => el.id === host.id);
      if (fit) boxes.push(fit);
      const x = Math.floor(Math.min(...boxes.map((box) => box.x)));
      const y = Math.floor(Math.min(...boxes.map((box) => box.y)));
      const right = Math.ceil(Math.max(...boxes.map((box) => box.x + box.width)));
      const bottom = Math.ceil(Math.max(...boxes.map((box) => box.y + box.height)));
      Object.assign(host, { x, y, width: right - x, height: bottom - y });
    }
    child = host;
  }
}

// Inspector choice of a container (null for none), as one undo step.
async function setContainer(el, hostId) {
  const diagram = S.diagram;
  if (!diagram || el.locked || (el.parent || null) === hostId) return;
  const snapshot = snapshotDiagram();
  const margins = layoutOptions();
  // A locked container cannot grow, so it only takes what fits.
  const chosen = hostId ? elementById(diagram, hostId) : null;
  if (chosen && chosen.locked && !hasRoom(diagram.elements, chosen, el, margins, isBackKind)) {
    toast(`«${elementName(chosen)}» is locked and has no room`, "info");
    renderInspector();
    return;
  }
  const own = subtreeIds(diagram.elements, el.id);
  const old = el.parent ? elementById(diagram, el.parent) : null;
  el.parent = hostId;
  let spot = null;
  if (hostId) {
    const host = elementById(diagram, hostId);
    const area = innerArea(host, margins, isBackKind);
    if (!insideArea(el, area)) {
      const siblings = diagram.elements.filter((item) => item.parent === hostId && item.id !== el.id && item.kind !== "port");
      spot = freeSpot(area, el, siblings, margins.nodeNode);
    }
  } else if (old && !isBackKind(old.kind)) {
    // Out of a solid container, to its right, so it is not left drawn on top of it.
    let outer = old;
    for (let i = 0; outer.parent && i < diagram.elements.length; i += 1) outer = elementById(diagram, outer.parent) || outer;
    const area = { x: outer.x + outer.width + margins.nodeNode, y: el.y, width: el.width, height: 0 };
    const others = diagram.elements.filter((item) => !own.has(item.id) && !isBackKind(item.kind));
    spot = freeSpot(area, el, others, margins.nodeNode);
  }
  if (spot) {
    const dx = spot.x - el.x;
    const dy = spot.y - el.y;
    for (const item of diagram.elements) {
      if (own.has(item.id) && (item === el || !item.locked)) { item.x += dx; item.y += dy; }
    }
  }
  pushUndo(snapshot);
  markDirty();
  if (hostId) await growContainers(diagram, el.id);
  if (S.diagram !== diagram) return;
  renderInspector();
  renderCanvas();
  scheduleMdRefresh();
  // Containers that grew settle too, so their arrows follow.
  const start = JSON.parse(snapshot);
  const ids = diagram.elements.filter((item) => {
    const was = elementById(start, item.id);
    return own.has(item.id) || (was && (was.x !== item.x || was.y !== item.y || was.width !== item.width || was.height !== item.height));
  }).map((item) => item.id);
  await settleGeometryChange(ids, { baseline: new Set(), snapshot, bypass: true });
}

function issueDisplay(issue) {
  switch (issue.kind) {
    case "node_overlap":
    case "edge_overlap":
      return { dataKind: "overlap", label: "Overlap" };
    case "node_too_close":
      return { dataKind: "margin", label: "Too close" };
    case "edge_near_node":
      return { dataKind: "margin", label: "Near node" };
    case "edge_too_close":
      return { dataKind: "margin", label: "Lines too close" };
    case "edge_along_band":
      return { dataKind: "margin", label: "Along title band" };
    case "edge_through_node":
      return { dataKind: "overlap", label: "Through node" };
    case "edge_crossing":
      return { dataKind: "crossing", label: "Crossing" };
    case "edge_along_border":
      return { dataKind: "margin", label: "Along border" };
    case "edge_short_stub":
      return { dataKind: "margin", label: "Short stub" };
    case "edge_jog":
      return { dataKind: "margin", label: "Tiny jog" };
    case "edge_end_detached":
      return { dataKind: "overlap", label: "End touches nothing" };
    case "edge_side_ignored":
      return { dataKind: "margin", label: "Side not honoured" };
    case "edge_reenters_container":
      return { dataKind: "margin", label: "Re-enters container" };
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
    case "label_over_border":
      return { dataKind: "overlap", label: "Label on container border" };
    case "container_too_small":
      return { dataKind: "overlap", label: "Container too small" };
    case "container_too_loose":
      return { dataKind: "margin", label: "Container too large" };
    case "text_truncated":
      return { dataKind: "margin", label: "Truncated text" };
    case "isolated_element":
      return { dataKind: "isolated", label: "Isolated" };
    case "design":
      return { dataKind: "margin", label: "Design advice" };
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
  const previous = S.warnings;
  const sameMarks = previous && sameSet(previous.elements, elements) && sameSet(previous.relationships, relationships);
  S.warnings = { items, elements, relationships, blocking };
  S.labelAnchors = labelAnchors;
  renderWarnings();
  // Only warning marks and label positions changed: toggle the marks in place
  // and repaint the label layer, not the whole diagram (a full rebuild repaints
  // every shadow and costs far more than the change).
  if (!renderQueued && (sameMarks || applyWarningMarks()) && refreshLabelLayer()) return;
  requestRender();
}

// Syncs the `is-warning` class of the drawn nodes and edges with S.warnings.
function applyWarningMarks() {
  if (!els.canvas || !els.canvas.querySelector(".layer-nodes")) return false;
  const { elements, relationships } = S.warnings;
  els.canvas.querySelectorAll(".uml-node[data-el-id]").forEach((node) => {
    node.classList.toggle("is-warning", elements.has(node.getAttribute("data-el-id")));
  });
  els.canvas.querySelectorAll(".layer-edges > .uml-edge[data-rel-id]").forEach((edge) => {
    edge.classList.toggle("is-warning", relationships.has(edge.getAttribute("data-rel-id")));
  });
  return true;
}

function sameSet(a, b) {
  if (a.size !== b.size) return false;
  for (const value of a) if (!b.has(value)) return false;
  return true;
}

function refreshLabelLayer() {
  const layer = els.canvas && els.canvas.querySelector(".layer-labels");
  const diagram = S.diagram;
  if (!layer || !diagram) return false;
  const ctx = {
    selected: S.selection,
    defaultLabels: defaultLabelsMap(),
    sequenceLayout: diagram.kind === "sequence" ? sequenceLayout(diagram) : null,
    diagram,
    labelAnchors: S.labelAnchors,
  };
  layer.innerHTML = diagram.relationships.map((rel) => relationshipLabelMarkup(rel, diagram, ctx)).join("");
  return true;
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
  // Route of every edge as sent to the backend, so an anchor is only reused while its route is unchanged.
  const routeSigs = new Map(diagram.relationships.map((rel) => [rel.id, polylineSignature(relationshipPolyline(rel, diagram))]));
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
  const anchors = new Map(Object.entries(analysis.labelAnchors).map(([id, a]) => [id, { ...a, sig: routeSigs.get(id) }]));
  setWarnings(warningItems(analysis), anchors);
}

const WARN_PAGE = 40;
let warnLimit = WARN_PAGE;

function renderWarnings() {
  const { items, blocking } = S.warnings;
  // The badge counts blocking issues only; informational crossings stay in the list.
  els.warningCount.textContent = String(blocking);
  els.warningCount.classList.toggle("hidden", blocking === 0);
  els.warnCount.textContent = String(items.length);
  // A long list (hundreds of crossings on a big diagram) is laid out in pages:
  // the first layout of all of it costs about a second.
  if (items.length <= WARN_PAGE) warnLimit = WARN_PAGE;
  const shown = items.slice(0, warnLimit);
  els.warnList.innerHTML = shown.map((item, index) => `
    <li class="warn-item" data-kind="${item.dataKind}" data-warn-index="${index}" tabindex="0" title="${esc(item.message)}">
      <span class="warn-kind">${esc(item.label || WARNING_LABELS[item.dataKind] || item.dataKind)}</span>
      <span class="warn-msg">${esc(item.message)}</span>
    </li>`).join("") + (items.length > shown.length
    ? `<li class="warn-more"><button type="button" class="btn btn-small btn-ghost" data-warn-more>Show ${Math.min(WARN_PAGE, items.length - shown.length)} more (${items.length - shown.length} hidden)</button></li>`
    : "");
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
  if (elementId) { selectElement(elementId); revealWorldBox(elementBox(elementById(S.diagram, elementId))); return; }
  const rel = item.relationships.map((id) => S.diagram.relationships.find((r) => r.id === id)).find(Boolean);
  if (rel) { selectRelationship(rel.id); revealWorldBox(pointsBox(relationshipPolyline(rel, S.diagram))); }
}

function elementBox(el) {
  return { x: el.x, y: el.y, width: el.width, height: el.height };
}

function pointsBox(points) {
  if (!points || !points.length) return null;
  const xs = points.map((p) => p.x);
  const ys = points.map((p) => p.y);
  const x = Math.min(...xs);
  const y = Math.min(...ys);
  return { x, y, width: Math.max(...xs) - x, height: Math.max(...ys) - y };
}

// Brings a box of the diagram into view: nothing when it is already visible,
// a pan when it fits at the current zoom, a zoom-out (to fit) otherwise.
function revealWorldBox(box) {
  if (!box) return;
  const { w, h } = canvasSize();
  const pad = 48;
  let zoom = S.view.zoom;
  const visible = box.x >= S.view.x + pad / zoom && box.y >= S.view.y + pad / zoom
    && box.x + box.width <= S.view.x + (w - pad) / zoom && box.y + box.height <= S.view.y + (h - pad) / zoom;
  if (visible) return;
  const fits = Math.min((w - pad * 2) / Math.max(box.width, 1), (h - pad * 2) / Math.max(box.height, 1));
  if (fits < zoom) zoom = clamp(fits, 0.2, zoom);
  const cx = box.x + box.width / 2;
  const cy = box.y + box.height / 2;
  S.view = { zoom, x: cx - w / (2 * zoom), y: cy - h / (2 * zoom) };
  renderCanvas();
}

function updateLockButton() {
  if (isMultiSelection()) {
    const group = selectedIds().map((id) => elementById(S.diagram, id));
    const allLocked = group.every((el) => el.locked);
    els.btnLock.disabled = false;
    els.btnLock.setAttribute("aria-pressed", allLocked ? "true" : "false");
    els.btnLock.title = allLocked ? "Unlock the selected elements" : "Lock the selected elements";
    els.btnLock.innerHTML = icon(allLocked ? "lock" : "unlock", 18);
    return;
  }
  const el = selectedElement();
  const rel = el ? null : selectedRelationship();
  const target = el || (rel && isRoutableRelationship(rel) ? rel : null);
  const locked = !!(target && target.locked);
  const what = rel ? "route" : "element";
  els.btnLock.disabled = !target;
  els.btnLock.setAttribute("aria-pressed", locked ? "true" : "false");
  els.btnLock.title = locked ? `Unlock the selected ${what}` : `Lock the selected ${what}`;
  els.btnLock.innerHTML = icon(locked ? "lock" : "unlock", 18);
}

function toggleLockSelected() {
  if (isMultiSelection()) {
    const group = selectedIds().map((id) => elementById(S.diagram, id));
    const lock = group.some((el) => !el.locked);
    pushUndo();
    for (const el of group) el.locked = lock;
    markDirty();
    renderInspector();
    renderCanvas();
    scheduleMdRefresh();
    return;
  }
  const el = selectedElement();
  const rel = el ? null : selectedRelationship();
  const target = el || (rel && isRoutableRelationship(rel) ? rel : null);
  if (!target) {
    toast("Select an element or an arrow to lock or unlock it", "info");
    return;
  }
  if (target === rel) {
    setRouteLocked(rel, !(rel.locked || pendingLocks.has(rel.id)));
    return;
  }
  pushUndo();
  target.locked = !target.locked;
  markDirty();
  renderInspector();
  renderCanvas();
  scheduleMdRefresh();
}

// Arrows waiting for a route before they are locked.
const pendingLocks = new Set();

// Locking keeps the stored route, so an arrow without one is routed first.
async function setRouteLocked(rel, locked) {
  const diagram = S.diagram;
  if (!locked) pendingLocks.delete(rel.id);
  let points = null;
  if (locked && !rel.waypoints.length && isRoutableRelationship(rel)) {
    if (pendingLocks.has(rel.id)) return;
    pendingLocks.add(rel.id);
    routeSeq.set(rel.id, (routeSeq.get(rel.id) || 0) + 1); // older route replies are dropped
    let edits;
    do {
      edits = editSeq;
      points = await requestRoute(rel);
      if (S.diagram !== diagram || !diagram.relationships.includes(rel) || !pendingLocks.has(rel.id)) {
        pendingLocks.delete(rel.id);
        return;
      }
    } while (points && editSeq !== edits);
    pendingLocks.delete(rel.id);
  }
  if (rel.locked === locked) return;
  pushUndo();
  if (points && points.length && !rel.waypoints.length) rel.waypoints = points;
  rel.locked = locked;
  markDirty();
  renderInspector();
  renderCanvas();
  scheduleMdRefresh();
}

// Routes every unlocked arrow again around the current element positions:
// one undo step, element geometry untouched.
async function rerouteAllArrows() {
  if (!S.diagram) return;
  if (!S.diagram.relationships.length) {
    toast("There are no arrows to re-route", "info");
    return;
  }
  if (!runtime.isTauri) {
    toast("Re-routing needs the desktop app, the browser preview keeps routes as given", "info");
    return;
  }
  const diagram = S.diagram;
  const seq = editSeq;
  const snapshot = snapshotDiagram();
  const ids = diagram.elements.map((el) => el.id);
  let settled;
  try {
    settled = await api.settleMove(diagram, ids, true, layoutOptions(), JSON.parse(snapshot));
  } catch (error) {
    toast(String(error), "error");
    return;
  }
  if (S.diagram !== diagram || editSeq !== seq) {
    toast("The diagram changed while re-routing: run Re-route again", "info");
    return;
  }
  pushUndo(snapshot);
  const routed = new Map(settled.diagram.relationships.map((rel) => [rel.id, rel.waypoints]));
  for (const rel of diagram.relationships) {
    const waypoints = routed.get(rel.id);
    if (waypoints && !rel.locked) rel.waypoints = waypoints.map((p) => ({ x: p.x, y: p.y }));
  }
  markDirty();
  renderInspector();
  renderCanvas();
  scheduleMdRefresh();
  toast("Arrows re-routed", "success");
}

// Resizes container `id` to its content (children stay in place) as one undo step.
async function fitContainerToContent(id) {
  const diagram = S.diagram;
  const el = diagram && elementById(diagram, id);
  if (!el) return;
  if (el.locked) {
    toast("The container is locked: unlock it to fit it", "info");
    return;
  }
  const seq = editSeq;
  let fitted;
  try {
    fitted = await api.fitContainer(diagram, id, layoutOptions());
  } catch (error) {
    toast(String(error), "error");
    return;
  }
  if (S.diagram !== diagram || editSeq !== seq) return; // edited meanwhile: drop the stale fit
  if (!fitted) {
    toast("Nothing to fit: the container has no content or fitting is unavailable here", "info");
    return;
  }
  const snapshot = snapshotDiagram();
  const next = normalizeDiagram(fitted);
  const box = elementById(next, id);
  pushUndo(snapshot);
  Object.assign(el, { x: box.x, y: box.y, width: box.width, height: box.height });
  const routed = new Map(next.relationships.map((rel) => [rel.id, rel.waypoints]));
  for (const rel of diagram.relationships) {
    const waypoints = routed.get(rel.id);
    if (waypoints && !rel.locked) rel.waypoints = waypoints.map((p) => ({ x: p.x, y: p.y }));
  }
  markDirty();
  renderInspector();
  renderCanvas();
  scheduleMdRefresh();
  toast("Container fitted to its content", "success");
}

async function runAutoLayout() {
  if (!S.diagram) return;
  const before = S.diagram;
  const seq = editSeq;
  const direction = els.layoutDirection.value === "TB" ? "top-to-bottom" : "left-to-right";
  let result;
  try {
    result = await api.layoutDiagram(before, direction, null);
  } catch (error) {
    toast(String(error), "error");
    return;
  }
  if (S.diagram !== before || editSeq !== seq) {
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
  fitView(); // renders the new layout once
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
  const images = Object.entries(S.diagram?.images || {});
  if (!images.length) return JSON.stringify(S.diagram);
  return JSON.stringify({ ...S.diagram, images: Object.fromEntries(images.map(([id, uri]) => [id, pictureToken(uri)])) });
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
    : isMultiSelection()
      ? "Drag to move the group · arrows nudge · Shift+click toggles · Shift+drag on empty canvas selects an area"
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
  S.store.nodeNodeSpacing = spacingValue(S.settings.nodeNode, SPACING_DEFAULTS.nodeNode);
  S.store.nodeEdgeSpacing = spacingValue(S.settings.nodeEdge, SPACING_DEFAULTS.nodeEdge);
  S.store.edgeEdgeSpacing = spacingValue(S.settings.edgeEdge, SPACING_DEFAULTS.edgeEdge);
  persistStore();
}

function syncSettingsControls() {
  els.settingSmart.checked = S.settings.smartLayout;
  els.settingCrossings.checked = S.settings.countCrossingsAsErrors;
  els.settingNodeNode.value = S.settings.nodeNode;
  els.settingNodeEdge.value = S.settings.nodeEdge;
  els.settingEdgeEdge.value = S.settings.edgeEdge;
}

function smartLayoutOn() {
  return !!S.settings.smartLayout;
}

// Options sent with every layout, routing and analysis call: the margins of
// the current document (the defaults when it stores none).
function layoutOptions() {
  const margins = (S.diagram && S.diagram.layout) || SPACING_DEFAULTS;
  return {
    nodeNode: margins.nodeNode,
    nodeEdge: margins.nodeEdge,
    edgeEdge: margins.edgeEdge,
    countCrossingsAsErrors: !!S.settings.countCrossingsAsErrors,
  };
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
  onSettingsPatch({ [key]: value });
}

// Applies one or more settings at once, then re-runs the layout analysis.
function onSettingsPatch(patch) {
  S.settings = { ...S.settings, ...patch };
  saveSettings();
  refreshWarnings();
}

// Reads one spacing input back into the settings (clamped, or the default when invalid).
function onSpacingInput(key, input, fallback) {
  const value = spacingValue(input.value, fallback);
  input.value = value;
  onSettingChange(key, value);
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

// Latest route request of every relationship (id -> number).
const routeSeq = new Map();

// Routes a relationship in the background. Older replies are dropped, and after
// other edits it asks again, so the route fits the diagram as it now is.
async function routeInBackground(rel, hint = null) {
  const diagram = S.diagram;
  const seq = (routeSeq.get(rel.id) || 0) + 1;
  routeSeq.set(rel.id, seq);
  await null; // the caller finishes its own edit first
  const stale = () => S.diagram !== diagram || routeSeq.get(rel.id) !== seq
    || !diagram.relationships.includes(rel) || rel.locked;
  let points;
  let edits;
  do {
    if (stale()) return;
    edits = editSeq;
    points = await requestRoute(rel, hint);
    if (!points || stale()) return;
  } while (editSeq !== edits);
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
    "ai-architecture": "sparkles", "neural-architecture": "network",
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
  renderBlocks();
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
  S.lastMarkdown = hidePictures(markdown);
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
  els.propsPanel.scrollTop = 0; // a different document starts at the top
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
      // The app settings are the starting spacing of a new document.
      const start = { nodeNode: S.settings.nodeNode, nodeEdge: S.settings.nodeEdge, edgeEdge: S.settings.edgeEdge };
      if (Object.keys(SPACING_DEFAULTS).some((key) => start[key] !== SPACING_DEFAULTS[key])) diagram.layout = start;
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

let saveRun = null;
let saveAgain = null;
let savedSeq = -1;

// One save at a time. A request made while one runs is served afterwards, if
// there are newer edits or it asked for a new file.
function saveFileFlow(forceDialog = false) {
  if (saveRun) {
    saveAgain = { forceDialog: forceDialog || !!saveAgain?.forceDialog };
    return saveRun;
  }
  saveRun = (async () => {
    let request = { forceDialog };
    let ok = false;
    try {
      do {
        saveAgain = null;
        ok = await saveOnce(request.forceDialog);
        request = saveAgain;
      } while (ok && request && (request.forceDialog || editSeq !== savedSeq));
    } finally {
      saveRun = null;
      saveAgain = null;
    }
    return ok;
  })();
  return saveRun;
}

async function saveOnce(forceDialog) {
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
    savedSeq = seqBeforeSave;
    S.filePath = saved.path;
    S.lastMarkdown = hidePictures(saved.markdown);
    if (editSeq === seqBeforeSave) S.dirty = false;
    if (S.activeTab === "markdown" && !S.mdDirty) els.mdEditor.value = S.lastMarkdown;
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
          <p>Choose one of the 23 diagram types (UML 2.5, C4, DAG, DFD, graphs, AI and neural architecture): you can add elements from the palette.</p>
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
    viewQueued = false;
    renderCanvas();
  });
}

// Zoom and pan only move the viewport: the diagram markup is untouched, so
// only the viewBox, the background grid and the zoom-dependent overlay (handles,
// selection outlines) are refreshed, once per frame.
function requestViewUpdate() {
  if (viewQueued || renderQueued) return;
  viewQueued = true;
  requestAnimationFrame(() => {
    if (!viewQueued) return;
    viewQueued = false;
    applyView();
    const overlay = els.canvas && els.canvas.querySelector(".layer-overlay");
    if (overlay && S.diagram) overlay.innerHTML = selectionOverlayMarkup();
  });
}

const FAR_ZOOM = 0.4;
const LARGE_DIAGRAM = 100;

function applyView() {
  const { w, h } = canvasSize();
  const zoom = S.view.zoom;
  els.canvas.setAttribute("viewBox", `${S.view.x} ${S.view.y} ${w / zoom} ${h / zoom}`);
  // Seen from far away, member lines are a few pixels high and are most of
  // the repaint cost of a large diagram: they are left out until zooming in.
  els.canvas.classList.toggle("is-far", zoom < FAR_ZOOM && (S.diagram?.elements.length ?? 0) > LARGE_DIAGRAM);
  // Hollow arrowheads keep a proportional outline from afar, or they fill up.
  els.canvas.classList.toggle("is-small", zoom < FAR_ZOOM);
  els.canvasWrap.style.backgroundSize = `${22 * zoom}px ${22 * zoom}px`;
  els.canvasWrap.style.backgroundPosition = `${-S.view.x * zoom}px ${-S.view.y * zoom}px`;
  updateZoomLabel();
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
  applyView();
  const diagram = S.diagram;
  if (!diagram) {
    els.canvas.innerHTML = "";
    return;
  }
  const seqLayout = diagram.kind === "sequence" ? sequenceLayout(diagram) : null;
  const ctx = {
    selected: S.selection,
    defaultLabels: defaultLabelsMap(),
    sequenceLayout: seqLayout,
    diagram,
  };
  const backAll = diagram.elements
    .filter((el) => BACK_LAYER_KINDS.has(el.kind) || isLifeline(el))
    .sort((a, b) => (b.width * b.height) - (a.width * a.height));
  // A background shape inside a drawn container (e.g. a state region in a
  // composite state) is painted after the containers, or their fill hides it.
  const insideContainer = (el) => {
    const parent = el.parent && diagram.elements.find((other) => other.id === el.parent);
    return Boolean(parent) && !BACK_LAYER_KINDS.has(parent.kind) && !isLifeline(parent);
  };
  const back = backAll.filter((el) => !insideContainer(el));
  const backInside = backAll.filter(insideContainer);
  // Containers (elements holding children) sit under the edges, outer first,
  // so their opaque fill never hides routes drawn inside them.
  const parentIds = new Set(diagram.elements.map((el) => el.parent).filter(Boolean));
  const byId = new Map(diagram.elements.map((el) => [el.id, el]));
  const depthOf = (el) => {
    let depth = 0;
    let parent = el.parent;
    while (parent && depth <= diagram.elements.length) {
      depth += 1;
      parent = byId.get(parent)?.parent;
    }
    return depth;
  };
  const front = diagram.elements.filter((el) => !BACK_LAYER_KINDS.has(el.kind));
  const containers = front.filter((el) => parentIds.has(el.id))
    .map((el, index) => ({ el, index, depth: depthOf(el) }))
    .sort((a, b) => a.depth - b.depth || a.index - b.index)
    .map((entry) => entry.el);
  const leaves = front.filter((el) => !parentIds.has(el.id) && el.kind !== "activation");
  // Activation bars go under the messages, so no arrowhead is hidden by one.
  const bars = front.filter((el) => !parentIds.has(el.id) && el.kind === "activation");
  const labelAnchors = S.labelAnchors;
  const edgeCtx = { ...ctx, skipLabels: true, labelAnchors };
  let markup = "";
  markup += `<g class="layer-back">${back.map((el) => decorateNodeMarkup(el, elementBackMarkup(el, ctx))).join("")}</g>`;
  markup += `<g class="layer-containers">${containers.map((el) => decorateNodeMarkup(el, elementFrontMarkup(el, ctx))).join("")}</g>`;
  if (backInside.length) markup += `<g class="layer-back-inner">${backInside.map((el) => decorateNodeMarkup(el, elementBackMarkup(el, ctx))).join("")}</g>`;
  markup += `<g class="layer-bars">${bars.map((el) => decorateNodeMarkup(el, elementFrontMarkup(el, ctx))).join("")}</g>`;
  markup += `<g class="layer-edges">${diagram.relationships.map((rel) => decorateEdgeMarkup(rel, relationshipMarkup(rel, diagram, edgeCtx))).join("")}</g>`;
  markup += `<g class="layer-nodes">${leaves.map((el) => decorateNodeMarkup(el, elementFrontMarkup(el, ctx))).join("")}</g>`;
  markup += `<g class="layer-labels">${diagram.relationships.map((rel) => relationshipLabelMarkup(rel, diagram, { ...ctx, labelAnchors })).join("")}</g>`;
  markup += `<g class="layer-marks">${lockBadgesMarkup()}</g>`;
  markup += `<g class="layer-overlay">${selectionOverlayMarkup()}</g>`;
  patchCanvas(markup);
  els.emptyHint.classList.toggle("hidden", diagram.elements.length > 0);
}

// Replaces only the nodes that differ, so the browser does not lay out the
// whole diagram again for one change.
function patchCanvas(markup) {
  const next = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  next.innerHTML = markup;
  const layers = [...els.canvas.children];
  const fresh = [...next.children];
  const same = layers.length === fresh.length
    && layers.every((layer, i) => layer.getAttribute("class") === fresh[i].getAttribute("class"));
  if (!same) {
    els.canvas.replaceChildren(...fresh);
    return;
  }
  fresh.forEach((layer, i) => {
    const old = [...layers[i].children];
    const items = [...layer.children];
    if (old.length !== items.length) {
      layers[i].replaceChildren(...items);
      return;
    }
    items.forEach((item, j) => {
      if (!old[j].isEqualNode(item)) old[j].replaceWith(item);
    });
  });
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
  if (sel.type === "element" && S.diagram && isMultiSelection()) {
    const p = 4 / zoom;
    const rects = [];
    for (const id of selectedIds()) {
      const r = selectionRect(elementById(S.diagram, id));
      rects.push({ x: r.x, y: r.y, width: r.w, height: r.h });
      out += `<rect class="sel-outline${id === sel.id ? "" : " secondary"}" x="${r.x - p}" y="${r.y - p}" width="${r.w + 2 * p}" height="${r.h + 2 * p}" rx="8"/>`;
    }
    const x1 = Math.min(...rects.map((r) => r.x));
    const y1 = Math.min(...rects.map((r) => r.y));
    const x2 = Math.max(...rects.map((r) => r.x + r.width));
    const y2 = Math.max(...rects.map((r) => r.y + r.height));
    const g = 10 / zoom;
    out += `<rect class="sel-outline sel-group" x="${x1 - g}" y="${y1 - g}" width="${x2 - x1 + 2 * g}" height="${y2 - y1 + 2 * g}" rx="10"/>`;
  } else if (sel.type === "element" && S.diagram) {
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
  for (const id of S.dropTargets) {
    const host = elementById(S.diagram, id);
    if (!host) continue;
    const r = selectionRect(host);
    out += `<rect class="drop-target" x="${r.x}" y="${r.y}" width="${r.w}" height="${r.h}" rx="10"/>`;
  }
  if (sel.type === "relationship") out += waypointHandlesMarkup();
  if (S.marquee) {
    const m = S.marquee;
    out += `<rect class="marquee" x="${m.x}" y="${m.y}" width="${m.w}" height="${m.h}"/>`;
  }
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
  requestViewUpdate();
}

function zoomBy(factor) {
  const rect = els.canvasWrap.getBoundingClientRect();
  zoomAt(rect.left + rect.width / 2, rect.top + rect.height / 2, factor);
}

// ---------------------------------------------------------------------------
// Selection & diagram mutations
// ---------------------------------------------------------------------------

function selectElement(id) {
  S.selection = { type: "element", id, ids: [id] };
  renderInspector();
  updateStatus();
  renderCanvas();
}

// Ctrl+A: every top-level element (containers carry their children).
function selectAllElements() {
  if (!S.diagram || S.connectMode) return;
  const ids = S.diagram.elements.filter((el) => !el.parent).map((el) => el.id);
  if (!ids.length) return;
  setElementSelection(ids);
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

async function addElement(kind, drop = null, { bypassGuard = false, preset = null } = {}) {
  if (!S.diagram) return null;
  const spec = currentSpec();
  const es = preset && S.elementSpecs[kind] ? { ...S.elementSpecs[kind], width: preset.width, height: preset.height } : S.elementSpecs[kind];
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
  // Dropped onto a container: the new element belongs to it, placed inside.
  const host = drop ? paletteHost(kind, drop) : null;
  if (host) {
    parent = host.id;
    if (!bypassGuard) {
      const child = { id: null, x, y, width: es.width, height: es.height };
      ({ x, y } = spotIn(S.diagram.elements, host, child, layoutOptions(), isBackKind));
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
  const diagram = S.diagram;
  const snapshot = snapshotDiagram();
  pushUndo(snapshot);
  const existing = new Set(S.diagram.elements.map((el) => el.id));
  const id = uniqueId(kind, existing);
  const el = {
    id, kind, name: es.defaultName || "",
    x: Math.round(x), y: Math.round(y),
    width: es.width, height: es.height,
    stereotype: null, attributes: [], methods: [], color: null, parent, locked: false, props: { ...(preset?.props || {}) },
  };
  S.diagram.elements.push(el);
  S.selection = { type: "element", id };
  markDirty();
  renderInspector();
  updateStatus();
  renderCanvas();
  scheduleMdRefresh();
  if (host) {
    if (!bypassGuard) {
      await growContainers(diagram, el.id);
      if (S.diagram !== diagram) return el;
      const previous = JSON.parse(snapshot);
      const grown = resizedIds(previous, diagram);
      if (grown.length) {
        renderCanvas();
        scheduleMdRefresh();
        const ids = [el.id, ...grown];
        await settleGeometryChange(ids, {
          baseline: conflictKeys(ids, previous), snapshot, bypass: false, created: [el.id],
        });
      }
    }
    // A blocked drop takes the element back out, so it is only announced when it stayed.
    if (S.diagram === diagram && diagram.elements.includes(el)) {
      toast(`«${elementName(el)}» added to «${elementName(host)}»`, "info");
    }
  }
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
    stereotype: null, order, waypoints: [], locked: false, sourceSide: null, targetSide: null, props: {},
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
    const picked = selectedIds();
    if (!picked.length) return;
    const removeIds = new Set(picked);
    for (const id of picked) {
      if (elementById(S.diagram, id).kind !== "timing_lifeline") continue;
      for (const item of S.diagram.elements) {
        if (item.kind === "timing_state" && item.parent === id) removeIds.add(item.id);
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
  const picked = selectedIds();
  if (!picked.length) return;
  pushUndo();
  const existing = new Set(S.diagram.elements.map((item) => item.id));
  const idMap = new Map();
  const clones = [];
  const sources = new Map();
  for (const sourceId of picked) {
    const el = elementById(S.diagram, sourceId);
    const id = uniqueId(el.kind, existing);
    existing.add(id);
    idMap.set(sourceId, id);
    const clone = JSON.parse(JSON.stringify(el));
    clone.id = id;
    clone.locked = false;
    clone.x = Math.round(el.x + 26);
    clone.y = Math.round(el.y + 26);
    clones.push(clone);
    sources.set(clone.id, el);
  }
  for (const clone of clones) {
    const source = sources.get(clone.id);
    // A duplicated container adopts the duplicates of its selected children.
    clone.parent = idMap.get(source.parent) || (source.parent && source.parent !== source.id ? source.parent : null);
    if (clone.kind === "timing_state" && clone.parent && !idMap.has(source.parent)) {
      const lane = S.diagram.elements.find((item) => item.id === clone.parent && item.kind === "timing_lifeline");
      if (lane) placeTimingStateInLane(clone, lane, clone.x);
    }
    S.diagram.elements.push(clone);
  }
  if (picked.length > 1) {
    // Relationships between duplicated elements follow their copies.
    const relIds = new Set(S.diagram.relationships.map((rel) => rel.id));
    let order = S.diagram.relationships.reduce((max, rel) => Math.max(max, rel.order ?? 0), 0);
    for (const rel of [...S.diagram.relationships]) {
      if (!idMap.has(rel.from) || !idMap.has(rel.to)) continue;
      const copy = JSON.parse(JSON.stringify(rel));
      copy.id = uniqueId(rel.kind.startsWith("message_") ? "msg" : rel.kind, relIds);
      relIds.add(copy.id);
      copy.from = idMap.get(rel.from);
      copy.to = idMap.get(rel.to);
      copy.locked = false;
      copy.waypoints = (rel.waypoints || []).map((p) => ({ x: p.x + 26, y: p.y + 26 }));
      if (rel.order != null) copy.order = ++order;
      S.diagram.relationships.push(copy);
    }
  }
  setElementSelection(clones.map((clone) => clone.id));
  markDirty();
  renderInspector();
  updateStatus();
  renderCanvas();
  scheduleMdRefresh();
}

async function nudgeSelected(event) {
  if (!S.diagram || S.selection.type !== "element") return;
  const picked = selectedIds();
  if (!picked.length) return;
  const step = event.shiftKey ? 10 : 1;
  let dx = 0, dy = 0;
  if (event.key === "ArrowLeft") dx = -step;
  else if (event.key === "ArrowRight") dx = step;
  else if (event.key === "ArrowUp") dy = -step;
  else if (event.key === "ArrowDown") dy = step;
  else return;
  event.preventDefault();
  const group = groupMoveSet(picked);
  if (group.roots.some((id) => elementById(S.diagram, id).locked)) {
    toast(picked.length > 1 ? "The selection contains a locked element: unlock it to move the group" : "The element is locked: unlock it to move it", "info");
    return;
  }
  await moveGroupBy(group.ids, dx, dy, { bypass: event.altKey });
}

// Moves `ids` by (dx, dy) as one undo step, then re-routes and checks the guardrails.
async function moveGroupBy(ids, dx, dy, { bypass = false } = {}) {
  const snapshot = snapshotDiagram();
  const baseline = conflictKeys(ids);
  for (const id of ids) {
    const moved = elementById(S.diagram, id);
    if (moved) { moved.x += dx; moved.y += dy; }
  }
  followInnerArrows(JSON.parse(snapshot), ids);
  adoptContainers(topLevelIds(ids, (id) => elementById(S.diagram, id)?.parent || null), ids, snapshot);
  pushUndo(snapshot);
  markDirty();
  renderCanvas();
  const primary = selectedElement();
  if (primary) updateInspectorGeometry(primary);
  scheduleMdRefresh();
  await settleGeometryChange(ids, { baseline, snapshot, bypass });
}

// Aligns or distributes the selection (op: "left" ... "bottom", "dist-x", "dist-y").
// The reference is the selection bounds. Locked elements stay where they are.
async function arrangeSelected(op, { bypass = false } = {}) {
  const picked = selectedIds();
  if (picked.length < 2) return;
  const roots = groupMoveSet(picked).roots;
  const boxes = roots.map((id) => {
    const el = elementById(S.diagram, id);
    const r = selectionRect(el);
    return { id, x: r.x, y: r.y, w: r.w, h: r.h, locked: !!el.locked };
  });
  const moves = op === "dist-x" ? distributeMoves(boxes, "x")
    : op === "dist-y" ? distributeMoves(boxes, "y")
      : alignMoves(boxes, op);
  if (op.startsWith("dist") && roots.length < 3) {
    toast("Select at least three elements to distribute them", "info");
    return;
  }
  if (!moves.size) {
    toast("Already arranged (locked elements do not move)", "info");
    return;
  }
  const snapshot = snapshotDiagram();
  const movedIds = new Set();
  const delta = new Map();
  for (const [rootId, move] of moves) {
    for (const id of groupMoveSet([rootId]).ids) {
      movedIds.add(id);
      delta.set(id, move);
    }
  }
  const ids = [...movedIds];
  const baseline = conflictKeys(ids);
  for (const [id, move] of delta) {
    const el = elementById(S.diagram, id);
    el.x += move.dx;
    el.y += move.dy;
  }
  followInnerArrows(JSON.parse(snapshot), ids);
  adoptContainers([...moves.keys()], ids, snapshot);
  pushUndo(snapshot);
  markDirty();
  renderCanvas();
  scheduleMdRefresh();
  await settleGeometryChange(ids, { baseline, snapshot, bypass });
}

function undo() {
  if (!S.undo.length || !S.diagram) return;
  const waiting = unsettledGestures();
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
  settleRestored(waiting);
}

function redo() {
  if (!S.redo.length || !S.diagram) return;
  const waiting = unsettledGestures();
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
  settleRestored(waiting);
}

function ensureValidSelection() {
  const sel = S.selection;
  if (sel.type === "element") {
    const ids = selectedIds();
    if (!ids.length) S.selection = { type: "diagram", id: null };
    else if (!ids.includes(sel.id) || ids.length !== (sel.ids || [sel.id]).length) setElementSelection(ids, ids.includes(sel.id) ? sel.id : ids[ids.length - 1]);
  }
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
  // Fully connected neuron layers are drawn as a fan, without a route.
  return isRoutableRelationship(rel) && !rel.locked && rel.from !== rel.to && !isDense(S.diagram, rel);
}

// Sequence and timing messages are laid out by fixed renderers: no routing, lock or sides.
function isRoutableRelationship(rel) {
  if (!rel || !S.diagram) return false;
  return S.diagram.kind !== "sequence" && S.diagram.kind !== "timing";
}

// Small padlock at the middle of a locked selected route (replaces the handles).
function routeLockMarkup(rel) {
  const points = relationshipPolyline(rel, S.diagram);
  if (points.length < 2) return "";
  const k = Math.floor((points.length - 1) / 2);
  const x = (points[k].x + points[k + 1].x) / 2;
  const y = (points[k].y + points[k + 1].y) / 2;
  return `<g class="route-lock" transform="translate(${x} ${y}) scale(${1 / S.view.zoom})" pointer-events="none">
    <circle r="10" /><rect x="-4" y="-1" width="8" height="6" rx="1" /><path d="M-2.6 -1 v-2 a2.6 2.6 0 0 1 5.2 0 v2" /><title>Route locked</title></g>`;
}

// Handles: circle.wp-handle for existing bends, circle.wp-handle.wp-mid at segment midpoints.
function waypointHandlesMarkup() {
  const rel = selectedRelationship();
  if (rel && rel.locked && isRoutableRelationship(rel)) return routeLockMarkup(rel);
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
  if (S.diagram !== diagram || !diagram.relationships.includes(rel) || rel.locked) return;
  if (!routed && !rel.waypoints.length) return;
  pushUndo();
  rel.waypoints = routed || [];
  markDirty();
  renderInspector();
  renderCanvas();
  scheduleMdRefresh();
}

// The stored route belongs to the old endpoints: drop it and, with smart
// layout on, route the arrow between the new ones.
function reroutedAfterEndpointChange(rel) {
  rel.waypoints = [];
  if (smartLayoutOn()) routeInBackground(rel);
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
    if (event.shiftKey || event.ctrlKey || event.metaKey) {
      // Shift/Ctrl-click toggles the element in the selection.
      const current = selectedIds();
      const next = current.includes(id) ? current.filter((other) => other !== id) : [...current, id];
      setElementSelection(next, current.includes(id) ? next[next.length - 1] : id);
      renderInspector();
      updateStatus();
      renderCanvas();
      return;
    }
    // Pressing a member of a multi-selection keeps it, so the group can be dragged.
    // A click without movement then narrows the selection to that element.
    const inGroup = isMultiSelection() && selectedIds().includes(id);
    if (inGroup) S.selection = { ...S.selection, id };
    else selectElement(id);
    const group = groupMoveSet(inGroup ? selectedIds() : [id]);
    const blocked = group.roots.some((rootId) => elementById(S.diagram, rootId).locked);
    if (blocked && !inGroup) return;
    const origins = new Map();
    for (const moveId of group.ids) {
      const item = elementById(S.diagram, moveId);
      origins.set(moveId, { x: item.x, y: item.y });
    }
    S.interaction = {
      type: "drag", id, startWorld: world,
      snapshot: snapshotDiagram(), origins, changed: false,
      ids: group.ids,
      roots: group.roots,
      baseline: null,
      bypass: false,
      blocked,
      collapseTo: inGroup ? id : null,
    };
    return;
  }

  const edge = target.closest && target.closest("[data-rel-id]");
  if (edge) {
    event.preventDefault();
    selectRelationship(edge.getAttribute("data-rel-id"));
    return;
  }

  if (event.shiftKey) {
    // Shift+drag on empty canvas selects every element fully inside the rectangle
    // (plain drag pans). Ctrl+Shift+drag adds to the current selection.
    S.interaction = {
      type: "marquee", startWorld: world, moved: false,
      startClient: { x: event.clientX, y: event.clientY },
      additive: event.ctrlKey || event.metaKey,
    };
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
    requestViewUpdate();
    return;
  }

  if (it.type === "drag") {
    const world = screenToWorld(event.clientX, event.clientY);
    const dx = world.x - it.startWorld.x;
    const dy = world.y - it.startWorld.y;
    if (!it.changed) {
      if (Math.hypot(dx, dy) * S.view.zoom < 2.5) return;
      if (it.blocked) {
        // A locked member keeps the whole group still.
        toast("The selection contains a locked element: unlock it to move the group", "info");
        it.collapseTo = null;
        S.interaction = null;
        return;
      }
      it.baseline = conflictKeys(it.ids); // spacing conflicts before the first move
      pushUndo(it.snapshot);
      it.previous = JSON.parse(it.snapshot);
      it.changed = true;
    }
    for (const [id, origin] of it.origins) {
      const el = elementById(S.diagram, id);
      if (!el) continue;
      el.x = Math.round(origin.x + dx);
      el.y = Math.round(origin.y + dy);
    }
    followInnerArrows(it.previous, it.ids);
    it.bypass = event.altKey;
    it.pointer = world;
    S.dropTargets = new Set(dragOutcomes(it)
      .filter(({ el, parent }) => parent && parent !== el.parent)
      .map((outcome) => outcome.parent));
    const primary = selectedElement();
    if (primary) updateInspectorGeometry(primary);
    requestRender();
    return;
  }

  if (it.type === "marquee") {
    const world = screenToWorld(event.clientX, event.clientY);
    if (!it.moved && Math.hypot(event.clientX - it.startClient.x, event.clientY - it.startClient.y) < 3) return;
    it.moved = true;
    S.marquee = {
      x: Math.min(it.startWorld.x, world.x), y: Math.min(it.startWorld.y, world.y),
      w: Math.abs(world.x - it.startWorld.x), h: Math.abs(world.y - it.startWorld.y),
    };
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
    // Pictures keep their proportions unless Shift is held.
    if (el.kind === "image" && !event.shiftKey && orig.w > 0 && orig.h > 0) {
      const sideways = handle === "e" || handle === "w"
        || (handle.length === 2 && Math.abs(w - orig.w) / orig.w >= Math.abs(h - orig.h) / orig.h);
      if (sideways) h = (w * orig.h) / orig.w;
      else w = (h * orig.w) / orig.h;
      if (handle.includes("w")) x = orig.x + orig.w - w;
      if (handle.includes("n")) y = orig.y + orig.h - h;
    }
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
  if (it.type === "marquee") {
    const rect = S.marquee;
    S.marquee = null;
    if (it.moved && rect && S.diagram) {
      const boxes = S.diagram.elements.map((el) => {
        const r = selectionRect(el);
        return { id: el.id, x: r.x, y: r.y, w: r.w, h: r.h };
      });
      const hit = boxesInside(boxes, rect).map((box) => box.id);
      const base = it.additive ? selectedIds() : [];
      const merged = [...base, ...hit.filter((id) => !base.includes(id))];
      setElementSelection(merged);
      renderInspector();
      updateStatus();
    }
    renderCanvas();
    return;
  }
  S.dropTargets = new Set();
  if (it.type === "drag" && !it.changed && it.collapseTo) {
    selectElement(it.collapseTo);
    runSettle(); // a reply may have waited for this press to end
    return;
  }
  if (it.type === "drag" || it.type === "resize") {
    if (!it.changed) runSettle();
    else {
      const ids = it.type === "drag" ? it.ids : [it.id];
      const bypass = !!(it.bypass || (event && event.altKey));
      let done;
      if (it.type === "drag") done = finishDrag(it, bypass);
      else {
        markDirty();
        scheduleMdRefresh();
        renderCanvas();
        done = settleGeometryChange(ids, { baseline: it.baseline, snapshot: it.snapshot, bypass });
      }
      done.catch((error) => toast(String(error), "error"));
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
    requestViewUpdate();
  }
}

function onCanvasDragOver(event) {
  if (!S.diagram) return;
  const types = event.dataTransfer ? Array.from(event.dataTransfer.types || []) : [];
  if (S.draggingPaletteKind || types.includes("application/x-flexuml-element") || types.includes("text/plain")
    || types.includes(BLOCK_DRAG_TYPE) || types.includes("Files")) {
    event.preventDefault();
    event.dataTransfer.dropEffect = "copy";
    const kind = S.draggingPaletteKind;
    const host = kind ? paletteHost(kind, screenToWorld(event.clientX, event.clientY)) : null;
    showDropTarget(host ? host.id : null);
  }
}

function showDropTarget(id) {
  if (S.dropTargets.size === (id ? 1 : 0) && (!id || S.dropTargets.has(id))) return;
  S.dropTargets = new Set(id ? [id] : []);
  requestRender();
}

function onCanvasDrop(event) {
  if (!S.diagram) return;
  event.preventDefault();
  const point = screenToWorld(event.clientX, event.clientY);
  const block = event.dataTransfer?.getData(BLOCK_DRAG_TYPE);
  if (block) {
    S.draggingPaletteKind = null;
    showDropTarget(null);
    insertBlock(block, point, { bypassGuard: event.altKey });
    return;
  }
  const file = [...(event.dataTransfer?.files || [])].find((item) => item.type.startsWith("image/"));
  if (file || event.dataTransfer?.files?.length) {
    showDropTarget(null);
    if (file) insertPicture(file, point, { bypassGuard: event.altKey });
    else toast("Only picture files can be dropped here", "info");
    return;
  }
  let kind = S.draggingPaletteKind;
  try {
    kind = event.dataTransfer.getData("application/x-flexuml-element")
      || event.dataTransfer.getData("text/plain") || kind;
  } catch { /* ignore */ }
  S.draggingPaletteKind = null;
  showDropTarget(null);
  if (!kind) return;
  if (kind === "image") choosePictureAndInsert(point, { bypassGuard: event.altKey });
  else addElement(kind, point, { bypassGuard: event.altKey });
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
  if (mod && key === "a") {
    event.preventDefault();
    selectAllElements();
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
  if (kind.startsWith("ai_")) return kind === "ai_agent" ? "hexagon" : "square";
  if (kind === "nn_group") return "frame";
  if (kind === "nn_op") return "circle";
  if (kind === "nn_neurons" || kind === "nn_tokens") return "network";
  if (kind.startsWith("nn_")) return "layers";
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

function lockSwitchMarkup(locked, id = "f-locked", hint = "Prevents moving and resizing, auto layout keeps it in place") {
  return `<label class="switch-row" for="${id}">
      <span><strong>Locked</strong><small>${hint}</small></span>
      <input id="${id}" class="switch" type="checkbox"${locked ? " checked" : ""} />
    </label>`;
}

function sideSelectMarkup(id, label, value, disabled) {
  const options = [["", "Auto"], ["top", "Top"], ["right", "Right"], ["bottom", "Bottom"], ["left", "Left"]];
  return `<div class="field"><label for="${id}">${label}</label>
      <select id="${id}" class="select"${disabled ? " disabled" : ""}>${options.map(([v, text]) =>
        `<option value="${v}"${v === (value || "") ? " selected" : ""}>${text}</option>`).join("")}</select></div>`;
}

// ---------------------------------------------------------------------------
// Pictures
// ---------------------------------------------------------------------------

function pickFile(accept) {
  return new Promise((resolve) => {
    const input = document.createElement("input");
    input.type = "file";
    input.accept = accept;
    input.addEventListener("change", () => resolve(input.files[0] || null));
    input.addEventListener("cancel", () => resolve(null));
    input.click();
  });
}

// Reads a picture and checks that the document can still hold it.
async function loadPicture(file) {
  try {
    const picture = await readPicture(file);
    if (documentBytes(S.diagram, picture.uri) > MAX_DOCUMENT_BYTES) throw new Error("The document can hold 24 MB of pictures at most");
    if (picture.scaled) toast(`The picture was scaled down to ${picture.width} x ${picture.height}`, "info");
    return picture;
  } catch (error) {
    toast(error.message || String(error), "error");
    return null;
  }
}

async function insertPicture(file, drop = null, { bypassGuard = false } = {}) {
  if (!S.diagram || !currentSpec()?.elements.some((entry) => entry.id === "image")) return;
  const diagram = S.diagram;
  const picture = await loadPicture(file);
  if (!picture || S.diagram !== diagram) return;
  // At most 320 units on the long side, with the proportions of the picture.
  const factor = Math.min(1, 320 / Math.max(picture.width, picture.height));
  const preset = {
    width: Math.max(24, Math.round(picture.width * factor)),
    height: Math.max(24, Math.round(picture.height * factor)),
    props: { image: addImage(diagram, picture.uri) },
  };
  await addElement("image", drop, { bypassGuard, preset });
}

async function choosePictureAndInsert(drop, options) {
  const file = await pickFile(PICTURE_ACCEPT);
  if (file) await insertPicture(file, drop, options);
}

function onPastePicture(event) {
  if (S.screen !== "editor" || !S.diagram || modalStack.length || isEditingTarget(event.target)) return;
  const file = [...(event.clipboardData?.files || [])].find((item) => item.type.startsWith("image/"));
  if (!file) return;
  event.preventDefault();
  insertPicture(file);
}

// Runs `change` on the element as one undo step and redraws.
function changeElement(id, change) {
  const el = S.diagram && elementById(S.diagram, id);
  if (!el) return;
  pushUndo();
  change(el);
  markDirty();
  renderInspector();
  renderCanvas();
  scheduleMdRefresh();
}

async function replacePicture(id) {
  const diagram = S.diagram;
  const file = await pickFile(PICTURE_ACCEPT);
  if (!file || S.diagram !== diagram) return;
  const picture = await loadPicture(file);
  if (!picture || S.diagram !== diagram) return;
  changeElement(id, (el) => { el.props = { ...el.props, image: addImage(diagram, picture.uri) }; });
}

function removePicture(id) {
  changeElement(id, (el) => {
    el.props = { ...el.props };
    delete el.props.image;
  });
}

// Sets the height so that the picture has its own proportions.
async function originalProportions(id) {
  const diagram = S.diagram;
  const el = elementById(diagram, id);
  const uri = el && pictureOf(el, diagram);
  if (!uri) return;
  const size = await naturalSize(uri).catch(() => null);
  if (!size || S.diagram !== diagram) return;
  changeElement(id, (target) => {
    const caption = figureArea(target).caption.height;
    target.height = Math.max(24, Math.round((target.width * size.height) / size.width + caption));
  });
}

// ---------------------------------------------------------------------------
// Blocks
// ---------------------------------------------------------------------------

const knownKinds = () => ({ elementSpecs: S.elementSpecs, relSpecs: S.relSpecs });
const blockCache = new WeakMap();

// The checked form of a stored or catalog block, null when it is not usable.
function checkedBlock(raw) {
  if (!blockCache.has(raw)) {
    let block = null;
    try {
      block = validateBlock(raw, knownKinds(), normalizeDiagram);
      block.diagrams = raw.diagrams || raw.diagramKinds || raw.kinds || null;
    } catch (error) {
      console.warn(error.message);
    }
    blockCache.set(raw, block);
  }
  return blockCache.get(raw);
}

const blockSource = (key) => (key.startsWith("lib:") ? S.catalog?.blocks || [] : S.store?.blocks || []);
const blockByKey = (key) => checkedBlock(blockSource(key)[Number(key.slice(4))] || {});

function renderBlocks() {
  const spec = currentSpec();
  const list = (raws, prefix) => raws
    .map((raw, index) => ({ block: checkedBlock(raw), key: `${prefix}:${index}` }))
    .filter(({ block }) => block && blockFits(block, spec));
  renderBlockPalette(els.paletteBlocks, {
    hasLibrary: Boolean(S.catalog?.blocks?.length),
    library: list(S.catalog?.blocks || [], "lib"),
    own: list(S.store?.blocks || [], "own"),
    insert: (key) => insertBlock(key, null),
    drag: (key) => {
      const block = key && blockByKey(key);
      // The drop preview marks the container that would take the block.
      S.draggingPaletteKind = block ? block.elements[0].kind : null;
      if (!block) showDropTarget(null);
    },
    action: (name, key) => blockAction(name, key),
  });
}

// Inserts a block as one undo step, at `drop` or in the middle of the view,
// then routes its arrows.
async function insertBlock(key, drop = null, { bypassGuard = false } = {}) {
  const block = blockByKey(key);
  const diagram = S.diagram;
  if (!diagram || !block || !blockFits(block, currentSpec())) return;
  const extra = Object.values(block.images || {}).join("");
  if (documentBytes(diagram) + extra.length * 0.75 > MAX_DOCUMENT_BYTES) {
    toast("The document can hold 24 MB of pictures at most", "error");
    return;
  }
  const bounds = blockBounds(block);
  const { w, h } = canvasSize();
  const centre = drop || { x: S.view.x + w / (2 * S.view.zoom), y: S.view.y + h / (2 * S.view.zoom) };
  let x = centre.x - bounds.width / 2;
  let y = centre.y - bounds.height / 2;
  const roots = block.elements.filter((el) => !el.parent);
  const host = drop && roots.length ? paletteHost(roots[0].kind, drop) : null;
  const node = block.elements.find((el) => !isBackKind(el.kind));
  if (!host && !bypassGuard && node && diagram.kind !== "sequence" && diagram.kind !== "timing") {
    try {
      const free = await api.findFreePosition(diagram, node.kind, bounds.width, bounds.height, Math.round(x), Math.round(y), layoutOptions());
      ({ x, y } = free);
    } catch (error) {
      toast(String(error), "error");
    }
    if (S.diagram !== diagram) return;
  }
  const snapshot = snapshotDiagram();
  const added = placeBlock(block, diagram, x, y, uniqueId);
  pushUndo(snapshot);
  if (host) {
    for (const el of added.elements) {
      if (!el.parent && canContain(host.kind, el.kind, isBackKind)) el.parent = host.id;
    }
  }
  diagram.elements.push(...added.elements);
  diagram.relationships.push(...added.relationships);
  setElementSelection(added.elements.map((el) => el.id));
  markDirty();
  renderInspector();
  updateStatus();
  renderCanvas();
  scheduleMdRefresh();
  if (host) {
    for (const el of added.elements) if (el.parent === host.id) await growContainers(diagram, el.id);
    if (S.diagram !== diagram) return;
  }
  // Arrows saved with bends keep them.
  const open = added.relationships.filter((rel) => !rel.waypoints.length);
  if (!open.length || !smartLayoutOn()) return;
  const edits = editSeq;
  try {
    const settled = await api.settleMove(diagram, added.elements.map((el) => el.id), true, layoutOptions(), null);
    if (S.diagram !== diagram || editSeq !== edits) return;
    const routed = new Map(settled.diagram.relationships.map((rel) => [rel.id, rel.waypoints]));
    for (const rel of open) {
      const waypoints = routed.get(rel.id);
      if (waypoints) rel.waypoints = waypoints.map((p) => ({ x: p.x, y: p.y }));
    }
  } catch (error) {
    toast(String(error), "error");
    return;
  }
  markDirty();
  renderCanvas();
  scheduleMdRefresh();
}

function setOwnBlocks(blocks) {
  if (!S.store) return;
  S.store.blocks = blocks;
  if (!storeLoaded) toast("The settings could not be read: blocks are kept until the app closes", "error");
  else {
    clearTimeout(storeTimer);
    flushStore().then((saved) => { if (!saved) toast("The blocks could not be saved", "error"); });
  }
  renderBlocks();
}

// Asks for the name and group of a block. Resolves to null when cancelled.
function askBlockName(title, label = "", group = "") {
  return new Promise((resolve) => {
    let result = null;
    const modal = openModal(`
      <div class="modal modal-sm" role="dialog" aria-modal="true" aria-labelledby="block-title">
        <div class="modal-head"><div><h2 id="block-title">${esc(title)}</h2></div></div>
        <form class="modal-body" id="block-form">
          <div class="field"><label for="block-name">Name</label><input id="block-name" class="input" maxlength="80" required value="${esc(label)}" /></div>
          <div class="field"><label for="block-group">Group (optional)</label><input id="block-group" class="input" maxlength="80" value="${esc(group)}" /></div>
          <div class="insp-actions">
            <button type="button" class="btn btn-ghost" data-cancel>Cancel</button>
            <button type="submit" class="btn btn-primary">Save</button>
          </div>
        </form>
      </div>`, { onClose: () => resolve(result) });
    modal.backdrop.querySelector("[data-cancel]").addEventListener("click", () => modal.close("cancel"));
    modal.backdrop.querySelector("#block-form").addEventListener("submit", (event) => {
      event.preventDefault();
      const name = modal.backdrop.querySelector("#block-name").value.trim();
      if (!name) return;
      result = { label: name, group: modal.backdrop.querySelector("#block-group").value.trim() };
      modal.close("save");
    });
    modal.backdrop.querySelector("#block-name").focus();
  });
}

async function saveSelectionAsBlock() {
  const diagram = S.diagram;
  const ids = selectedIds();
  if (!diagram || !ids.length) return;
  const named = await askBlockName("Save as block", ids.length === 1 ? elementById(diagram, ids[0]).name : "");
  if (!named || S.diagram !== diagram) return;
  const block = blockFromSelection(diagram, ids, named.label, named.group);
  block.id = `block-${Date.now().toString(36)}`;
  setOwnBlocks([...(S.store?.blocks || []), block]);
  toast(`Block «${named.label}» saved`, "success");
}

async function blockAction(action, key) {
  const own = S.store?.blocks || [];
  const index = key ? Number(key.slice(4)) : -1;
  const block = own[index];
  if (action === "rename" && block) {
    const named = await askBlockName("Rename block", block.label, block.group);
    if (named) setOwnBlocks(S.store.blocks.map((item) => (item === block ? { ...item, ...named } : item)));
  } else if (action === "delete" && block) {
    if (window.confirm(`Delete the block «${block.label}»?`)) setOwnBlocks(S.store.blocks.filter((item) => item !== block));
  } else if (action === "export" && block) {
    await exportBlocks([block], `${slugify(block.label) || "block"}.blocks.json`);
  } else if (action === "export-all" && own.length) {
    await exportBlocks(own, "flexuml-blocks.json");
  } else if (action === "import") {
    await importBlocks();
  }
}

async function exportBlocks(blocks, name) {
  const contents = blocksFile(blocks);
  if (runtime.isTauri) {
    try {
      const path = await chooseSavePath(name, "blocks");
      if (!path) return;
      await api.saveBlocksFile(path, contents);
      toast(`Blocks exported to ${fileNameOf(path)}`, "success");
    } catch (error) {
      toast(String(error), "error");
    }
    return;
  }
  const url = URL.createObjectURL(new Blob([contents], { type: "application/json" }));
  const link = document.createElement("a");
  link.href = url;
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

async function importBlocks() {
  const file = await pickFile(".json,application/json");
  if (file) await importBlocksFile(file);
}

async function importBlocksFile(file) {
  try {
    if (file.size > 40 * 1024 * 1024) throw new Error("The file is too large");
    const { blocks, errors } = parseBlocksFile(await file.text(), knownKinds(), normalizeDiagram);
    if (blocks.length) {
      blocks.forEach((block, i) => { block.id = `block-${Date.now().toString(36)}-${i}`; });
      setOwnBlocks([...(S.store?.blocks || []), ...blocks]);
    }
    if (errors.length) toast(`${blocks.length} blocks imported, ${errors.length} refused: ${errors[0]}`, "error");
    else toast(`${blocks.length} blocks imported`, "success");
  } catch (error) {
    toast(error.message || String(error), "error");
  }
}

// The Style and Layer sections of the inspector (see style-panel.js).
function mountSections(panel, type, items) {
  return mountStylePanel(panel, {
    type,
    items,
    primaryId: S.selection.id,
    pushUndo,
    bindLive,
    changed: () => {
      markDirty();
      renderCanvas();
      scheduleMdRefresh();
      updateStatus();
    },
    rerender: renderInspector,
    notify: (message) => toast(message, "info"),
  });
}

function renderInspector() {
  const panel = els.propsPanel;
  updateLockButton();
  if (!S.diagram) {
    panel.innerHTML = "";
    return;
  }
  ensureValidSelection();
  const sel = S.selection;
  if (sel.type === "element") {
    if (isMultiSelection()) { renderMultiInspector(panel, selectedIds()); return; }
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
      ${diagramSpacingMarkup(d)}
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
          <div class="shortcut-row"><span>Add / remove from selection</span><span><span class="kbd">Shift</span> + click</span></div>
          <div class="shortcut-row"><span>Select an area</span><span><span class="kbd">Shift</span> + drag on empty canvas</span></div>
          <div class="shortcut-row"><span>Select all</span><span class="kbd">Ctrl+A</span></div>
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
  bindDiagramSpacing(panel);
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

// Layout spacing saved in the document: the same diagram lays out and checks
// the same way in the app, the CLI, MCP and CI.
const SPACING_FIELDS = [
  ["nodeNode", "Element gap", "Minimum gap between two elements."],
  ["nodeEdge", "Arrow-element gap", "Space kept free around elements so arrows stay off their borders."],
  ["edgeEdge", "Arrow-arrow gap", "Space kept between parallel arrows."],
];

function diagramSpacingMarkup(d) {
  const margins = d.layout || SPACING_DEFAULTS;
  const fields = SPACING_FIELDS.map(([key, label, hint]) => `
        <div class="field" style="margin:0">
          <label for="f-spacing-${key}">${label}</label>
          <input id="f-spacing-${key}" class="input" type="number" min="${SPACING_MIN}" max="${SPACING_MAX}" step="1" inputmode="numeric" data-spacing="${key}" value="${margins[key]}" title="${esc(hint)}" />
        </div>`).join("");
  return `
      <div class="summary-card">
        <div class="sc-label">Diagram spacing</div>
        <div class="sc-desc">Saved in the file and used by the app, the CLI and MCP. Changing it re-routes all arrows.</div>
        <div class="spacing-rows">${fields}</div>
        <div class="insp-actions"><button class="btn btn-outline btn-small" id="btn-spacing-reset" type="button"${d.layout ? "" : " disabled"}>Reset to defaults</button></div>
      </div>`;
}

function bindDiagramSpacing(panel) {
  panel.querySelectorAll("[data-spacing]").forEach((input) => {
    input.addEventListener("change", () => {
      const key = input.dataset.spacing;
      const current = S.diagram.layout || SPACING_DEFAULTS;
      const value = spacingValue(input.value, current[key]);
      input.value = value;
      applyDiagramSpacing({ ...current, [key]: value });
    });
  });
  panel.querySelector("#btn-spacing-reset")?.addEventListener("click", () => applyDiagramSpacing(null));
}

// Undoable document change: store the margins (absent when they equal the
// defaults), re-route every arrow with them and re-run the analysis.
async function applyDiagramSpacing(margins) {
  const diagram = S.diagram;
  if (!diagram) return;
  const isDefault = !margins || Object.keys(SPACING_DEFAULTS).every((key) => margins[key] === SPACING_DEFAULTS[key]);
  const next = isDefault ? null : margins;
  const before = diagram.layout || SPACING_DEFAULTS;
  const after = next || SPACING_DEFAULTS;
  const same = Object.keys(SPACING_DEFAULTS).every((key) => before[key] === after[key]);
  // Reset always drops a stored block, even one that equals the defaults.
  if (same && !(next === null && diagram.layout)) return;
  pushUndo();
  diagram.layout = next;
  if (!same && diagram.relationships.length) {
    // The arrows are re-routed in the backend. An edit made while it works would
    // be overwritten, so a result is applied only when the diagram did not change
    // meanwhile, otherwise the routing is run again on the newer state.
    let applied = false;
    try {
      for (let attempt = 0; attempt < 3 && !applied; attempt += 1) {
        const seq = editSeq;
        const ids = diagram.elements.map((el) => el.id);
        const settled = await api.settleMove(diagram, ids, true, layoutOptions());
        if (S.diagram !== diagram) return; // replaced meanwhile (undo, open, MCP)
        if (editSeq !== seq) continue;
        const routed = new Map(settled.diagram.relationships.map((rel) => [rel.id, rel.waypoints]));
        for (const rel of diagram.relationships) {
          const waypoints = routed.get(rel.id);
          if (waypoints) rel.waypoints = waypoints.map((p) => ({ x: p.x, y: p.y }));
        }
        applied = true;
      }
      if (!applied) toast("Spacing saved, but the diagram kept changing: use Reset route to re-route the arrows", "error");
    } catch (error) {
      toast(String(error), "error");
    }
  }
  if (S.diagram !== diagram) return;
  markDirty();
  renderInspector();
  renderCanvas();
  scheduleMdRefresh();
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

const ARRANGE_ACTIONS = [
  { op: "left", icon: "align-left", label: "Align left" },
  { op: "hcenter", icon: "align-hcenter", label: "Align horizontal centres" },
  { op: "right", icon: "align-right", label: "Align right" },
  { op: "top", icon: "align-top", label: "Align top" },
  { op: "vcenter", icon: "align-vcenter", label: "Align vertical centres" },
  { op: "bottom", icon: "align-bottom", label: "Align bottom" },
];
const DISTRIBUTE_ACTIONS = [
  { op: "dist-x", icon: "distribute-h", label: "Distribute horizontally (equal gaps)" },
  { op: "dist-y", icon: "distribute-v", label: "Distribute vertically (equal gaps)" },
];

// Inspector for a multi-selection: align / distribute, lock and delete.
function renderMultiInspector(panel, ids) {
  const group = ids.map((id) => elementById(S.diagram, id));
  const lockedCount = group.filter((el) => el.locked).length;
  const roots = groupMoveSet(ids).roots;
  const canDistribute = roots.length >= 3;
  const button = (action, disabled) => `<button class="btn btn-outline btn-small arrange-btn" data-arrange="${action.op}" title="${esc(action.label)} (Alt bypasses the guardrails)" aria-label="${esc(action.label)}"${disabled ? " disabled" : ""}>${icon(action.icon, 17)}</button>`;
  panel.innerHTML = `
    <div class="insp-head">
      <span class="ih-icon">${icon("layers", 17)}</span>
      <div>
        <div class="ih-title">${group.length} elements selected</div>
        <div class="ih-sub">${lockedCount ? `${lockedCount} locked · ` : ""}Aligned to the selection bounds</div>
      </div>
    </div>
    <div class="insp-section-title">Align</div>
    <div class="arrange-row">${ARRANGE_ACTIONS.map((action) => button(action, false)).join("")}</div>
    <div class="insp-section-title">Distribute</div>
    <div class="arrange-row">${DISTRIBUTE_ACTIONS.map((action) => button(action, !canDistribute)).join("")}</div>
    ${canDistribute ? "" : `<p class="hint" style="margin:6px 0 0;color:var(--text-muted);font-size:11.5px">Distribute needs at least three elements.</p>`}
    <div class="section-sep"></div>
    ${lockSwitchMarkup(lockedCount === group.length)}
    <div data-slot="style"></div>
    <div class="insp-actions block-save"><button type="button" class="btn btn-outline btn-small" id="f-save-block">Save as block</button></div>
    <div class="insp-actions">
      <button class="btn btn-outline btn-small" id="f-duplicate">${icon("copy", 15)}<span>Duplicate</span></button>
      <button class="btn btn-outline btn-small danger" id="f-delete">${icon("trash", 15)}<span>Delete</span></button>
    </div>`;
  panel.querySelectorAll("[data-arrange]").forEach((btn) => {
    btn.addEventListener("click", (event) => {
      arrangeSelected(btn.getAttribute("data-arrange"), { bypass: event.altKey })
        .catch((error) => toast(String(error), "error"));
    });
  });
  mountSections(panel, "element", group);
  panel.querySelector("#f-save-block")?.addEventListener("click", () => saveSelectionAsBlock());
  panel.querySelector("#f-locked")?.addEventListener("change", () => toggleLockSelected());
  panel.querySelector("#f-duplicate")?.addEventListener("click", () => duplicateSelected());
  panel.querySelector("#f-delete")?.addEventListener("click", () => deleteSelected());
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
      const placeholder = isFragment ? "Guard (e.g. [payment succeeded])" : el.kind === "nn_op" ? "Shows the operator symbol" : "Element name";
      fields.push(`<div class="field"><label for="f-name">Name</label><input id="f-name" class="input" type="text" value="${esc(el.name || "")}" placeholder="${esc(placeholder)}" /><span class="hint">Math: <code>d_{model}</code>, <code>x^{2}</code>, <code>\\alpha</code></span></div>`);
    }
  }
  if (el.kind === "image" || el.kind === "nn_tensor") {
    const has = Boolean(pictureOf(el, S.diagram));
    fields.push(`<div class="field insp-actions">
      <button type="button" class="btn btn-outline btn-small" id="f-picture">${has ? "Replace picture" : "Add picture"}</button>
      ${el.kind === "image" ? `<button type="button" class="btn btn-outline btn-small" id="f-proportions"${has ? "" : " disabled"}>Original proportions</button>`
        : has ? `<button type="button" class="btn btn-outline btn-small" id="f-picture-remove">Remove picture</button>` : ""}
    </div>`);
  }
  fields.push(`<div data-slot="layer"></div>`);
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
  if (mayHaveContainer(el.kind)) {
    const choices = containerChoices(S.diagram.elements, el, isBackKind);
    const current = el.parent && elementById(S.diagram, el.parent);
    if (current && !choices.includes(current)) choices.push(current);
    if (choices.length) {
      const option = (value, text) => `<option value="${esc(value)}"${value === (el.parent || "") ? " selected" : ""}>${esc(text)}</option>`;
      fields.push(`<div class="field"><label for="f-container">Container</label>
        <select id="f-container" class="select"${el.locked ? " disabled" : ""}>${option("", "None")}${choices.map((c) =>
          option(c.id, `${elementName(c)} (${(S.elementSpecs[c.kind]?.label || c.kind).toLowerCase()})`)).join("")}</select></div>`);
    }
  }
  fields.push(colorPickerMarkup(el.color, { inherited: effectiveElementColor(S.diagram, { ...el, color: null }) }));
  fields.push(`<div data-slot="style"></div>`);
  fields.push(`<div class="insp-actions block-save"><button type="button" class="btn btn-outline btn-small" id="f-save-block">Save as block</button></div>`);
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
      ${S.diagram.elements.some((child) => child.parent === el.id) ? `<button class="btn btn-outline btn-small" id="f-fit" title="Resize the container to its content">${icon("fit", 15)}<span>Fit to content</span></button>` : ""}
      <button class="btn btn-outline btn-small" id="f-duplicate">${icon("copy", 15)}<span>Duplicate</span></button>
      <button class="btn btn-outline btn-small danger" id="f-delete">${icon("trash", 15)}<span>Delete</span></button>
    </div>`;
  panel.querySelector("#f-fit")?.addEventListener("click", () => fitContainerToContent(el.id));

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
  const redrawSections = mountSections(panel, "element", [el]);
  panel.querySelector("#f-save-block")?.addEventListener("click", () => saveSelectionAsBlock());
  panel.querySelector("#f-picture")?.addEventListener("click", () => replacePicture(el.id));
  panel.querySelector("#f-proportions")?.addEventListener("click", () => originalProportions(el.id));
  panel.querySelector("#f-picture-remove")?.addEventListener("click", () => removePicture(el.id));
  bindLive(panel.querySelector("#f-props"), (input) => {
    el.props = propsFromText(input.value);
    redrawSections();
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
  panel.querySelector("#f-container")?.addEventListener("change", (event) => {
    setContainer(el, event.target.value || null).catch((error) => toast(String(error), "error"));
  });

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
      <div class="field"><label for="f-rel-from">From</label><select id="f-rel-from" class="select"${rel.locked ? " disabled" : ""}>${fromOptions}</select></div>
      <div class="field"><label for="f-rel-to">To</label><select id="f-rel-to" class="select"${rel.locked ? " disabled" : ""}>${toOptions}</select></div>
    </div>`);
  }
  fields.push(colorPickerMarkup(rel.color, {
    label: "Line color",
    inherited: effectiveRelationshipColor(S.diagram, { ...rel, color: null }),
  }));
  fields.push(lineWeightFieldMarkup(rel));
  fields.push(`<div data-slot="layer"></div><div data-slot="style"></div>`);
  const routable = isRoutableRelationship(rel);
  if (routable) {
    fields.push(lockSwitchMarkup(!!rel.locked, "f-rel-locked", "Keeps this route as it is: moves, re-routing and auto layout leave it alone"));
    if (rel.from !== rel.to) {
      fields.push(`<div class="field-row">
        ${sideSelectMarkup("f-rel-source-side", "Leaves from", rel.sourceSide, rel.locked)}
        ${sideSelectMarkup("f-rel-target-side", "Arrives at", rel.targetSide, rel.locked)}
      </div>`);
    }
  }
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
    ${routable && rel.locked ? `<div class="field"><span class="hint">The route is locked: unlock it to edit the bends, sides or ends.</span></div>` : ""}
    <div class="insp-actions">
      <button class="btn btn-outline btn-small" id="f-rel-reset"${!rel.locked && (rel.waypoints.length || smartLayoutOn()) ? "" : " disabled"}>${icon("refresh", 15)}<span>Reset route</span></button>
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
  const redrawSections = mountSections(panel, "relationship", [rel]);
  bindLive(panel.querySelector("#f-rel-props"), (input) => {
    rel.props = propsFromText(input.value);
    redrawSections();
  });
  bindLive(panel.querySelector("#f-rel-from"), (select) => {
    if (select.value === rel.to && !rs.allowSelf) {
      select.value = rel.from;
      throw "This relationship does not allow self-connections";
    }
    rel.from = select.value;
    reroutedAfterEndpointChange(rel);
  }, { event: "change", coalesce: false });
  bindLive(panel.querySelector("#f-rel-to"), (select) => {
    if (select.value === rel.from && !rs.allowSelf) {
      select.value = rel.to;
      throw "This relationship does not allow self-connections";
    }
    rel.to = select.value;
    reroutedAfterEndpointChange(rel);
  }, { event: "change", coalesce: false });
  panel.querySelector("#f-rel-locked")?.addEventListener("change", (event) => {
    setRouteLocked(rel, event.target.checked);
  });
  // A new side re-routes the arrow (the stored preference is kept even when the
  // router has to fall back to automatic ports: the warnings panel reports it).
  for (const [id, field] of [["#f-rel-source-side", "sourceSide"], ["#f-rel-target-side", "targetSide"]]) {
    bindLive(panel.querySelector(id), (select) => {
      rel[field] = normalizeSide(select.value);
      if (smartLayoutOn()) routeInBackground(rel);
    }, { event: "change", coalesce: false });
  }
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
    const md = await api.encodeMarkdownForEditor(S.diagram);
    if (token !== mdToken) return;
    S.lastMarkdown = md;
    if (!S.mdDirty) els.mdEditor.value = md;
  } catch { /* transient */ }
}

async function refreshMarkdownFromDiagram({ force = true } = {}) {
  if (!S.diagram) return;
  const token = ++mdToken;
  try {
    const md = await api.encodeMarkdownForEditor(S.diagram);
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
    // The editor text does not show the pictures.
    parsed.images = { ...current.images, ...parsed.images };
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

const EXPORT_EXTENSIONS = { mermaid: "mmd", plantuml: "puml", svg: "svg", png: "png", pdf: "pdf" };
const EXPORT_BYTE_FORMATS = new Set(["svg", "png", "pdf"]);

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
          <p>Generate Mermaid or PlantUML code, or render the diagram as SVG, PNG or PDF, from the current model.</p>
        </div>
        <button class="icon-btn" data-modal-close title="Close">${icon("close", 18)}</button>
      </div>
      <div class="modal-body">
        <div class="export-tabs" role="tablist">
          ${["mermaid", "plantuml", "svg", "png", "pdf"].map((id) => `<button class="export-tab${id === format ? " active" : ""}" data-format="${id}">${icon("code", 15)}<span>${{ mermaid: "Mermaid", plantuml: "PlantUML", svg: "SVG", png: "PNG", pdf: "PDF" }[id]}</span></button>`).join("")}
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
    bytesInfo.textContent = "";
  };

  const loadBytes = async (request) => {
    preview.classList.add("hidden");
    imageBox.classList.add("hidden");
    bytesInfo.classList.add("hidden");
    bytesInfo.textContent = "";
    note.textContent = "Rendering…";
    try {
      // A PNG preview is drawn small. The saved file keeps the chosen scale.
      const options = format === "png" ? { ...exportOptions(), scale: 1 } : exportOptions();
      // A PDF cannot be shown here, so its preview is the SVG of the same drawing.
      const bytes = await api.exportDiagramBytes(S.diagram, format === "pdf" ? "svg" : format, options);
      if (request !== latestRequest) return;
      imageBox.innerHTML = `<img alt="${esc(S.diagram.title)} (${format.toUpperCase()})" src="data:${esc(bytes.mimeType)};base64,${bytes.base64}" />`;
      imageBox.classList.remove("hidden");
      bytesInfo.textContent = format === "png"
        ? bytes.mimeType
        : format === "pdf"
          ? "application/pdf"
          : `${bytes.mimeType} · ${formatByteSize(bytes.byteLength)}`;
      bytesInfo.classList.remove("hidden");
      lastText = format === "svg" ? base64ToText(bytes.base64) : "";
      hasContent = true;
      note.textContent = format === "svg"
        ? "SVG keeps the FlexUML layout as vector graphics: open it in any browser or vector editor."
        : format === "pdf"
          ? "PDF is a one page vector drawing with selectable text. The preview shows the same drawing as SVG."
          : "PNG is a raster image of the same layout.";
    } catch (error) {
      if (request !== latestRequest) return;
      imageBox.innerHTML = "";
      imageBox.classList.add("hidden");
      bytesInfo.classList.add("hidden");
      bytesInfo.textContent = "";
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
      const binary = { png: "PNG is a binary image", pdf: "PDF is a binary file" }[format];
      toast(binary ? `${binary}: save it to a file` : "Nothing to copy", "error");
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
    els.propsPanel.scrollTop = 0;
  } else {
    pushUndo();
  }
  S.diagram = incoming;
  S.lastMarkdown = hidePictures(payload.markdown);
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
  els.btnRoute.addEventListener("click", () => rerouteAllArrows());
  els.btnLock.addEventListener("click", () => toggleLockSelected());
  els.btnWarnings.addEventListener("click", () => setWarningsOpen(els.layoutWarnings.classList.contains("hidden")));
  els.warnClose.addEventListener("click", () => setWarningsOpen(false));
  els.warnList.addEventListener("click", (event) => {
    if (event.target.closest("[data-warn-more]")) {
      warnLimit += WARN_PAGE;
      renderWarnings();
      return;
    }
    const item = event.target.closest("[data-warn-index]");
    if (!item || !S.diagram) return;
    const warning = S.warnings.items[Number(item.dataset.warnIndex)];
    if (warning) selectWarningTarget(warning);
  });
  els.warnList.addEventListener("keydown", (event) => {
    if (event.key !== "Enter" && event.key !== " ") return;
    const item = event.target.closest && event.target.closest("[data-warn-index]");
    if (!item || !S.diagram) return;
    event.preventDefault();
    const warning = S.warnings.items[Number(item.dataset.warnIndex)];
    if (warning) selectWarningTarget(warning);
  });
  els.btnSettings.addEventListener("click", () => setSettingsPanelOpen(els.settingsPanel.classList.contains("hidden")));
  els.settingsClose.addEventListener("click", () => setSettingsPanelOpen(false));
  els.settingSmart.addEventListener("change", () => onSettingChange("smartLayout", els.settingSmart.checked));
  els.settingCrossings.addEventListener("change", () => onSettingChange("countCrossingsAsErrors", els.settingCrossings.checked));
  els.settingNodeNode.addEventListener("change", () => onSpacingInput("nodeNode", els.settingNodeNode, SPACING_DEFAULTS.nodeNode));
  els.settingNodeEdge.addEventListener("change", () => onSpacingInput("nodeEdge", els.settingNodeEdge, SPACING_DEFAULTS.nodeEdge));
  els.settingEdgeEdge.addEventListener("change", () => onSpacingInput("edgeEdge", els.settingEdgeEdge, SPACING_DEFAULTS.edgeEdge));
  els.settingSpacingReset.addEventListener("click", () => {
    onSettingsPatch({ ...SPACING_DEFAULTS });
    syncSettingsControls();
  });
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
    if (!item) return;
    if (item.dataset.addKind === "image") choosePictureAndInsert(null);
    else addElement(item.dataset.addKind, null);
  });
  document.addEventListener("paste", onPastePicture);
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
  els.paletteElements.addEventListener("dragend", () => { S.draggingPaletteKind = null; showDropTarget(null); });
  els.paletteRelations.addEventListener("click", (event) => {
    const item = event.target.closest("[data-rel-kind]");
    if (item) activateRelation(item.dataset.relKind);
  });

  // Canvas
  els.canvas.addEventListener("pointerdown", onCanvasPointerDown);
  els.canvas.addEventListener("wheel", onCanvasWheel, { passive: false });
  els.canvas.addEventListener("dragover", onCanvasDragOver);
  els.canvas.addEventListener("drop", onCanvasDrop);
  els.canvas.addEventListener("dragleave", (event) => {
    if (!els.canvas.contains(event.relatedTarget)) showDropTarget(null);
  });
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
    let text = els.mdEditor.value;
    // The copy carries the pictures the editor leaves out.
    if (S.diagram && !S.mdDirty && Object.keys(usedImages(S.diagram)).length) {
      try { text = await api.encodeMarkdown(S.diagram); } catch { /* keep the shown text */ }
    }
    const ok = await copyToClipboard(text);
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
    importBlocks: (file) => importBlocksFile(file),
    insertPicture: (file, drop) => insertPicture(file, drop),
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
