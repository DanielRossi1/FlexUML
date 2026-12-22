// SVG rendering of UML elements and relationships.
// Pure presentation: every function receives domain-shaped data and returns
// SVG markup strings in world coordinates.

import { escapeHtml as esc } from "./icons.js";
import { relationshipPoints, anchorPoint as shapeAnchor } from "./geometry.js";
import { textWidth, truncateWidth, wrapLines } from "./metrics.js";
import { familyOf, userPaint } from "./theme.js";


export const BACK_LAYER_KINDS = new Set([
  "architecture_boundary",
  "system_boundary",
  "partition",
  "fragment",
  "timing_lifeline",
  "graph_group",
  "state_region",
]);

const LIFELINE_KINDS = new Set([
  "lifeline",
  "actor_lifeline",
  "boundary_lifeline",
  "control_lifeline",
  "entity_lifeline",
]);

const MESSAGE_KINDS = new Set([
  "message_sync",
  "message_async",
  "message_reply",
  "message_create",
  "message_destroy",
]);

const DEFAULT_STEREOTYPES = {
  interface: "interface",
  abstract_class: "abstract",
  stereotype: "stereotype",
  metaclass: "metaclass",
  structured_classifier: "structuredClassifier",
  part: "part",
  artifact: "artifact",
  device: "device",
  execution_environment: "executionEnvironment",
  c4_person: "person",
  c4_system: "software system",
  c4_external_system: "external system",
  c4_container: "container",
  c4_component: "component",
  c4_code: "code element",
  c4_database: "container: database",
};

const FALLBACK_REL_LABELS = {
  exception_handler: "«exception»",
  extension: "«extension»",
  ai_retrieves: "«retrieve»",
  ai_delegates: "«delegate»",
  ai_guards: "«guard»",
  interface_provided: "«provided»",
  interface_required: "«required»",
};

const LIFELINE_STEREOTYPES = {
  boundary_lifeline: "boundary",
  control_lifeline: "control",
  entity_lifeline: "entity",
};

const MESSAGES_DEFAULT_LABELS = {
  message_create: "«create»",
  message_destroy: "«destroy»",
};

export function isLifeline(el) {
  return LIFELINE_KINDS.has(el.kind);
}

export function isMessage(rel) {
  return MESSAGE_KINDS.has(rel.kind);
}

export function lifelineHeaderHeight(el) {
  if (el.kind === "actor_lifeline") return 78;
  if (el.kind === "lifeline") return 46;
  return 50;
}

export function elementById(diagram, id) {
  return diagram.elements.find((e) => e.id === id);
}

// ---------------------------------------------------------------------------
// Geometry helpers
// ---------------------------------------------------------------------------

export function rectOf(el) {
  return { x: el.x, y: el.y, w: el.width, h: el.height };
}

export function selectionRect(el) {
  if (isLifeline(el)) {
    return { x: el.x, y: el.y, w: el.width, h: lifelineHeaderHeight(el) };
  }
  return rectOf(el);
}


// Where a line toward `target` meets the drawn element (connect preview).
export function anchorPoint(el, target) {
  return shapeAnchor(isLifeline(el) ? { ...el, height: lifelineHeaderHeight(el) } : el, target);
}

export function diagramBounds(diagram) {
  if (!diagram.elements.length) return null;
  let minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity;
  for (const el of diagram.elements) {
    let r = rectOf(el);
    if (isLifeline(el)) {
      const msgCount = diagram.relationships.filter(isMessage).length;
      const bottom = Math.max(el.y + el.height, el.y + lifelineHeaderHeight(el) + 70 + msgCount * 48 + 20);
      r = { x: el.x, y: el.y, w: el.width, h: bottom - el.y };
    }
    if (el.kind === "actor") {
      r = { x: el.x, y: el.y, w: el.width, h: el.height };
    }
    minX = Math.min(minX, r.x);
    minY = Math.min(minY, r.y);
    maxX = Math.max(maxX, r.x + r.w);
    maxY = Math.max(maxY, r.y + r.h);
  }
  return { x: minX, y: minY, width: maxX - minX, height: maxY - minY };
}

// ---------------------------------------------------------------------------
// Text helpers
// ---------------------------------------------------------------------------

// Note metrics, mirroring the NOTE_* constants of flexuml_domain::text.
const NOTE_FONT = 12;
const NOTE_PAD_X = 22;
const NOTE_PAD_Y = 20;
const NOTE_LINE_H = 16.5;
const NOTE_MAX_WIDTH = 280;
const NOTE_MIN_WIDTH = 96;

function r(v) {
  return Math.round(v * 10) / 10;
}

function safeColor(color) {
  if (!color) return null;
  const c = String(color).trim();
  if (/^#[0-9a-fA-F]{3,8}$/.test(c) || /^rgba?\([\d.,\s%]+\)$/.test(c)) return c;
  return null;
}

// Colour inheritance (render-time, never stored). Mirrors
// flexuml_domain::palette: an element without a colour takes the colour of its
// nearest coloured ancestor; a relationship without a colour takes the
// effective colour of its source element.
function hexColor(color) {
  if (color == null) return null;
  const c = String(color).trim();
  return /^#([0-9a-fA-F]{3,4}|[0-9a-fA-F]{6}|[0-9a-fA-F]{8})$/.test(c) ? c : null;
}

export function effectiveElementColor(diagram, el) {
  const own = hexColor(el.color);
  if (own) return own;
  let current = el;
  for (let i = 0; i < diagram.elements.length; i++) {
    const parent = current.parent ? diagram.elements.find((e) => e.id === current.parent) : null;
    if (!parent) return null;
    const color = hexColor(parent.color);
    if (color) return color;
    current = parent;
  }
  return null;
}

// Line weights. Mirrors flexuml_domain::LineWeight (stroke width and marker scale)
// and flexuml_domain::effective_line_weight.
const LINE_WEIGHTS = new Map([
  ["thin", { stroke: 1.3, scale: 0.85 }],
  ["normal", { stroke: 1.6, scale: 1.0 }],
  ["bold", { stroke: 2.6, scale: 1.2 }],
]);

function topLevelAncestorId(diagram, id) {
  let current = diagram.elements.find((e) => e.id === id);
  if (!current) return null;
  for (let i = 0; i < diagram.elements.length; i++) {
    const parent = current.parent ? diagram.elements.find((e) => e.id === current.parent) : null;
    if (!parent) break;
    current = parent;
  }
  return current.id;
}

export function effectiveLineWeight(diagram, rel) {
  const explicit = String(rel.lineWeight ?? "").trim().toLowerCase();
  if (LINE_WEIGHTS.has(explicit)) return explicit;
  const a = topLevelAncestorId(diagram, rel.from);
  const b = topLevelAncestorId(diagram, rel.to);
  return a !== null && a === b ? "thin" : "normal";
}

export function lineWeightSpec(diagram, rel) {
  return LINE_WEIGHTS.get(effectiveLineWeight(diagram, rel));
}

// Palette extension beyond the base colours. Mirrors flexuml_domain::palette_color_at.
const PALETTE_SURFACES = ["#ffffff", "#131b2e"];
const PALETTE_HUE_STEP = 17.0;
const PALETTE_LIGHTNESS_STEPS = [0.0, -0.05, 0.05, -0.1, 0.1, -0.15, 0.15, -0.2, 0.2];

function clamp01(v) { return Math.min(1, Math.max(0, v)); }

function hexToRgb(hex) {
  const channel = (i) => parseInt(hex.slice(i, i + 2), 16) / 255;
  return [channel(1), channel(3), channel(5)];
}

function rgbToHex([r, g, b]) {
  const byte = (v) => Math.min(255, Math.max(0, Math.round(v * 255)));
  return "#" + [r, g, b].map((v) => byte(v).toString(16).padStart(2, "0")).join("");
}

function rgbToHsl([r, g, b]) {
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const l = (max + min) / 2;
  const d = max - min;
  if (d === 0) return [0, 0, l];
  const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
  let h;
  if (max === r) h = (g - b) / d + (g < b ? 6 : 0);
  else if (max === g) h = (b - r) / d + 2;
  else h = (r - g) / d + 4;
  return [h * 60, s, l];
}

function hslToRgb(h, s, l) {
  if (s === 0) return [l, l, l];
  const q = l < 0.5 ? l * (1 + s) : l + s - l * s;
  const p = 2 * l - q;
  const hue = (t) => {
    if (t < 0) t += 1;
    else if (t > 1) t -= 1;
    if (t < 1 / 6) return p + (q - p) * 6 * t;
    if (t < 0.5) return q;
    if (t < 2 / 3) return p + (q - p) * (2 / 3 - t) * 6;
    return p;
  };
  const t = h / 360;
  return [hue(t + 1 / 3), hue(t), hue(t - 1 / 3)];
}

function luminanceOf(hex) {
  const v = (c) => (c <= 0.03928 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4));
  const [r, g, b] = hexToRgb(hex);
  return 0.2126 * v(r) + 0.7152 * v(g) + 0.0722 * v(b);
}

function contrastOf(a, b) {
  const la = luminanceOf(a);
  const lb = luminanceOf(b);
  return (Math.max(la, lb) + 0.05) / (Math.min(la, lb) + 0.05);
}

export function paletteColorAt(colors, index) {
  const n = Math.max(colors.length, 1);
  if (index < colors.length) return colors[index];
  const round = Math.floor(index / n);
  const [h, s, l] = rgbToHsl(hexToRgb(colors[index % n]));
  const hue = (h + PALETTE_HUE_STEP * round) % 360;
  for (const step of PALETTE_LIGHTNESS_STEPS) {
    const hex = rgbToHex(hslToRgb(hue, s, clamp01(l + step)));
    if (PALETTE_SURFACES.every((surface) => contrastOf(hex, surface) >= 3)) return hex;
  }
  return colors[index % n];
}

const NESTED_LIGHTER_STEPS = [0.12, 0.09, 0.06, 0.04];
const NESTED_DARKER_STEPS = [0.16, 0.12, 0.08, 0.05];

// Shade of a parent colour for a package nested `depth` levels deep (odd depths
// prefer lighter, even darker; 3:1 contrast on both surfaces).
// Mirrors flexuml_domain::nested_shade.
export function nestedShade(parent, depth) {
  if (!/^#[0-9a-fA-F]{6}$/.test(parent)) return parent;
  const [h, s, l] = rgbToHsl(hexToRgb(parent));
  const lighter = depth % 2 === 1;
  const directions = lighter
    ? [[1, NESTED_LIGHTER_STEPS], [-1, NESTED_DARKER_STEPS]]
    : [[-1, NESTED_DARKER_STEPS], [1, NESTED_LIGHTER_STEPS]];
  for (const [sign, steps] of directions) {
    for (const step of steps) {
      const hex = rgbToHex(hslToRgb(h, s, clamp01(l + sign * step)));
      const readable = PALETTE_SURFACES.every((surface) => contrastOf(hex, surface) >= 3);
      if (readable && hex.toLowerCase() !== parent.toLowerCase()) return hex;
    }
  }
  return parent;
}

export function effectiveRelationshipColor(diagram, rel) {
  const own = hexColor(rel.color);
  if (own) return own;
  const source = diagram.elements.find((e) => e.id === rel.from);
  return source ? effectiveElementColor(diagram, source) : null;
}

function withEffectiveColor(el, ctx) {
  if (!ctx.diagram) return el;
  const color = effectiveElementColor(ctx.diagram, el);
  return color === (el.color || null) ? el : { ...el, color };
}

// UML abstract classifier: the isAbstract flag, abstract_class, stereotype «abstract» or props.abstract = true.
export function isAbstractElement(el) {
  if (el.kind === "abstract_class" || el.isAbstract === true) return true;
  const stereo = String(el.stereotype || "").trim().replace(/^«|»$/g, "").trim().toLowerCase();
  if (stereo === "abstract") return true;
  return String((el.props && el.props.abstract) || "").trim().toLowerCase() === "true";
}

// Inline custom properties recolouring one edge group (line, markers, label).
function edgeColorStyle(rel, diagram) {
  const color = effectiveRelationshipColor(diagram, rel);
  return color ? ` style="--c-edge:${color};--c-edge-soft:${color};--c-ink:${color}"` : "";
}

// Opening tag of an element group: its family colours, or the user's colour.
function nodeGroup(el) {
  const color = safeColor(el.color);
  const style = color ? ` style="${userPaint(color)}"` : "";
  return `<g class="uml-node k-${familyOf(el, isAbstractElement(el))}" data-el-id="${esc(el.id)}"${style}>`;
}

// ---------------------------------------------------------------------------
// Element rendering
// ---------------------------------------------------------------------------

export function elementFrontMarkup(source, ctx = {}) {
  const el = withEffectiveColor(source, ctx);
  if (BACK_LAYER_KINDS.has(el.kind)) return "";
  if (isLifeline(el)) {
    return `${nodeGroup(el)}${lifelineHeaderMarkup(el)}</g>`;
  }
  const kind = el.kind;
  let inner = "";
  switch (kind) {
    case "note": inner = noteMarkup(el); break;
    case "package":
    case "profile": inner = packageMarkup(el, kind === "profile"); break;
    case "component": inner = componentMarkup(el, Boolean(ctx.diagram && ctx.diagram.elements.some((e) => e.parent === el.id))); break;
    case "provided_interface":
    case "required_interface": inner = interfaceCircleMarkup(el, kind === "required_interface"); break;
    case "port": inner = portMarkup(el); break;
    case "artifact": inner = artifactMarkup(el); break;
    case "node":
    case "device":
    case "container":
    case "process":
    case "execution_environment": inner = nodeMarkup(el, Boolean(ctx.diagram && ctx.diagram.elements.some((e) => e.parent === el.id))); break;
    case "structured_classifier":
    case "part":
      inner = cardMarkup(el, { kind }); break;
    case "class":
    case "interface":
    case "abstract_class":
    case "enum":
    case "object":
    case "stereotype":
    case "metaclass":
    case "c4_person":
    case "c4_system":
    case "c4_external_system":
    case "c4_container":
    case "c4_component":
    case "c4_code":
    case "c4_database":
      inner = cardMarkup(el, { kind }); break;
    case "ai_agent":
    case "ai_model":
    case "ai_tool":
    case "ai_knowledge_store":
    case "ai_data_source":
    case "ai_memory":
    case "ai_guardrail":
      inner = aiMarkup(el, Boolean(ctx.diagram && ctx.diagram.elements.some((e) => e.parent === el.id))); break;
    case "activation": inner = activationMarkup(el); break;
    case "dag_node":
    case "dag_input":
    case "dag_output": inner = dagMarkup(el); break;
    case "dfd_process": inner = dfdProcessMarkup(el); break;
    case "dfd_data_store": inner = dfdDataStoreMarkup(el); break;
    case "dfd_external_entity": inner = flatBoxMarkup(el, "external entity", 6); break;
    case "graph_node": inner = graphNodeMarkup(el); break;
    case "actor": inner = actorMarkup(el); break;
    case "use_case": inner = useCaseMarkup(el); break;
    case "system_boundary": inner = systemBoundaryMarkup(el); break;
    case "action": inner = actionMarkup(el, "action"); break;
    case "send_signal": inner = actionMarkup(el, "send_signal"); break;
    case "accept_event": inner = actionMarkup(el, "accept_event"); break;
    case "object_node": inner = objectNodeMarkup(el); break;
    case "interaction_use": inner = interactionUseMarkup(el); break;
    case "initial_node": inner = initialNodeMarkup(el); break;
    case "final_node": inner = finalNodeMarkup(el); break;
    case "flow_final_node": inner = flowFinalMarkup(el); break;
    case "decision_node":
    case "merge_node": inner = diamondMarkup(el); break;
    case "fork_node":
    case "join_node": inner = barMarkup(el); break;
    case "partition": inner = ""; break;
    case "fragment": inner = ""; break;
    case "state": inner = stateMarkup(el, false); break;
    case "composite_state": inner = stateMarkup(el, true); break;
    case "initial_pseudo": inner = initialNodeMarkup(el); break;
    case "final_state": inner = finalNodeMarkup(el); break;
    case "choice_pseudo": inner = diamondMarkup(el); break;
    case "fork_bar":
    case "join_bar": inner = barMarkup(el); break;
    case "history_pseudo": inner = historyMarkup(el); break;
    case "timing_lifeline": inner = ""; break;
    case "timing_state": inner = timingStateMarkup(el); break;
    default: inner = cardMarkup(el, { kind: "class" });
  }
  return `${nodeGroup(el)}${inner}</g>`;
}

export function elementBackMarkup(source, ctx = {}) {
  const el = withEffectiveColor(source, ctx);
  if (BACK_LAYER_KINDS.has(el.kind) && !isLifeline(el)) {
    let inner = "";
    if (el.kind === "system_boundary") inner = systemBoundaryMarkup(el);
    else if (el.kind === "architecture_boundary" || el.kind === "graph_group") inner = boundaryMarkup(el);
    else if (el.kind === "partition") inner = partitionMarkup(el);
    else if (el.kind === "fragment") inner = fragmentMarkup(el);
    else if (el.kind === "state_region") inner = stateRegionMarkup(el);
    else if (el.kind === "timing_lifeline") inner = timingLifelineMarkup(el);
    return `${nodeGroup(el)}${inner}</g>`;
  }
  if (isLifeline(el)) {
    const cx = el.x + el.width / 2;
    const top = el.y + lifelineHeaderHeight(el);
    const bottom = el.y + Math.max(el.height, lifelineHeaderHeight(el) + 40);
    return `<g class="lifeline-back" data-el-id="${esc(el.id)}" style="pointer-events:none">
      <line x1="${r(cx)}" y1="${r(top)}" x2="${r(cx)}" y2="${r(bottom)}" fill="none" stroke="var(--c-border)" stroke-width="1.6" stroke-dasharray="7 6" vector-effect="non-scaling-stroke"/>
    </g>`;
  }
  return "";
}

// --- shared pieces (mirroring the helpers of svg.rs) ------------------------
// Family colours come from the `k-<family>` class of the node group (theme.js).

const INK = "var(--c-ink)";
const MUTED = "var(--c-muted)";
const SURFACE = "var(--c-surface)";
const BORDER = "var(--c-border)";
const KEY = "var(--k-ink)";
const SOFT = "var(--k-soft)";
const EDGE_K = "var(--k-border)";
const LINE_K = "var(--k-line)";

function txt(x, y, content, { anchor = "middle", size = 12, weight = 500, fill = "", italic = false, underline = false } = {}) {
  const style = fill ? ` style="fill:${fill}"` : "";
  const it = italic ? ` font-style="italic"` : "";
  const dec = underline ? ` text-decoration="underline"` : "";
  return `<text x="${r(x)}" y="${r(y)}" text-anchor="${anchor}" font-size="${size}" font-weight="${weight}"${style}${it}${dec}>${esc(content)}</text>`;
}

function textLines(lines, x, y, pitch, options) {
  return lines.map((line, i) => txt(x, y + i * pitch, line, options)).join("");
}

function keyword(x, y, size, word) {
  return txt(x, y, `«${word}»`, { size, weight: 600, italic: true, fill: KEY });
}

// Name lines as text.rs wraps them: bold, except where noted.
function nameLines(el, maxWidth, size, maxLines, bold = true) {
  return wrapLines(el.name, maxWidth, size, maxLines, bold);
}

// Name of a single-compartment shape, centred on `cy`.
function centredName(el, cx, cy, maxWidth, size, maxLines, pitch) {
  const lines = nameLines(el, maxWidth, size, maxLines);
  const base = cy + 4.5 - (Math.max(lines.length, 1) - 1) * pitch / 2;
  return textLines(lines, cx, base, pitch, { size, weight: 600 });
}

// A member line: visibility marker and type muted, the text kept character for character.
function memberText(x, y, size, line) {
  const marker = /^[+\-#~]/.test(line) ? 1 : 0;
  const rest = line.slice(marker);
  let split = rest.includes("(")
    ? (rest.lastIndexOf(")") < 0 ? -1 : rest.lastIndexOf(")") + 1)
    : rest.indexOf(": ");
  if (split < 0 || split >= rest.length) split = rest.length;
  const body = rest.slice(0, split);
  const kind = rest.slice(split);
  const trimmed = kind.trimStart();
  const gap = kind.slice(0, kind.length - trimmed.length);
  const mark = marker ? `<tspan style="fill:${MUTED}">${esc(line[0])}</tspan>` : "";
  const type = trimmed ? `<tspan style="fill:${MUTED}">${esc(trimmed)}</tspan>` : "";
  return `<text x="${r(x)}" y="${r(y)}" font-size="${size}" font-weight="450" xml:space="preserve">${mark}${esc(body + gap)}${type}</text>`;
}

function plainLine(x, y, size, text) {
  return `<text x="${r(x)}" y="${r(y)}" font-size="${size}" font-weight="450">${esc(text)}</text>`;
}

function box(x, y, w, h, rx, attrs) {
  return `<rect x="${r(x)}" y="${r(y)}" width="${r(w)}" height="${r(h)}" rx="${r(rx)}" ${attrs}/>`;
}

// Cheap shadows: faint shapes under the element, no filters.
function shadow(x, y, w, h, rx) {
  return box(x, y + 2, w, h, rx, `class="sh sh1"`) + box(x - 1.5, y + 2.5, w + 3, h + 2, rx + 2, `class="sh sh2"`);
}

function pathShadow(d) {
  return `<path class="sh sh3" d="${d}" transform="translate(0 2.5)"/>`;
}

function ellipseShadow(cx, cy, rx, ry) {
  return `<ellipse class="sh sh3" cx="${r(cx)}" cy="${r(cy + 2.5)}" rx="${r(rx)}" ry="${r(ry)}"/>`;
}

// Fill and outline of a symbolic shape.
function symbol(width) {
  return `class="uml-shape" style="fill:${SOFT};stroke:${LINE_K};stroke-opacity:var(--k-line-op);stroke-width:${width}"`;
}

function detail() {
  return `class="uml-shape" style="fill:none;stroke:${LINE_K};stroke-opacity:var(--k-line-op);stroke-width:1.2"`;
}

function outlineAttrs() {
  return `class="shape-card shape-outline"`;
}

// White box with shadow and family border.
function cardBox(el, rx) {
  const { x, y, width: w, height: h } = el;
  return shadow(x, y, w, h, rx) + box(x, y, w, h, rx, `class="shape-card"`);
}

function rule(x, y, w) {
  return `<line class="shape-line" x1="${r(x)}" y1="${r(y)}" x2="${r(x + w)}" y2="${r(y)}"/>`;
}

// Tinted header with rounded top corners. The outline is drawn again over it.
function headerMarkup(el, height, rx) {
  const { x, y, width: w, height: h } = el;
  return `<path d="M ${r(x)} ${r(y + rx)} Q ${r(x)} ${r(y)} ${r(x + rx)} ${r(y)} H ${r(x + w - rx)} Q ${r(x + w)} ${r(y)} ${r(x + w)} ${r(y + rx)} V ${r(y + height)} H ${r(x)} Z" style="fill:${SOFT}"/>`
    + rule(x, y + height, w)
    + box(x, y, w, h, rx, outlineAttrs());
}

// --- cards (class / interface / enum / object / stereotype ...) -------------

const CARD = { headerH: 36, stereoHeaderH: 46, first: 16, lineH: 16.5, separatorH: 10 };

function cardMarkup(el, { kind }) {
  const { x, y, width: w, height: h } = el;
  const stereotype = (el.stereotype || "").trim() || DEFAULT_STEREOTYPES[kind] || "";
  const headerH = Math.min(h, stereotype ? CARD.stereoHeaderH : CARD.headerH);
  const attrs = (el.attributes || []).map((s) => String(s).trim()).filter(Boolean);
  const methods = kind === "enum" ? [] : (el.methods || []).map((s) => String(s).trim()).filter(Boolean);
  const rx = Math.min(12, h / 2);
  let out = cardBox(el, rx) + headerMarkup(el, headerH, rx);
  if (stereotype) out += keyword(x + w / 2, y + 16.5, 10.5, stereotype);
  const name = wrapLines(el.name, w - 22, 13.5, 1, true)[0];
  if (name) {
    out += txt(x + w / 2, stereotype ? y + 34 : y + 23, name, {
      size: 13.5, weight: 700, italic: isAbstractElement(el), underline: kind === "object",
    });
  }
  // Grouped so a far zoom can skip them (see `.is-far`).
  out += `<g class="card-members">`;
  let cursor = y + headerH + CARD.first;
  const bottom = y + h - 6;
  const line = (text) => truncateWidth(text, w - 24, 12);
  const technology = String((el.props && el.props.technology) || "").trim();
  if (technology && cursor <= bottom) {
    out += txt(x + w / 2, cursor, truncateWidth(`[${technology}]`, w - 24, 11), { size: 11, italic: true, fill: MUTED });
    cursor += CARD.lineH;
  }
  const plain = kind === "enum" || (kind.startsWith("c4_") && kind !== "c4_code");
  for (const attr of attrs) {
    if (cursor > bottom) break;
    out += plain ? plainLine(x + 12, cursor, 12, line(attr)) : memberText(x + 12, cursor, 12, line(attr));
    cursor += CARD.lineH;
  }
  if (attrs.length && methods.length && cursor + 2 < bottom) {
    out += rule(x, cursor - 9, w);
    cursor += CARD.separatorH;
  }
  for (const method of methods) {
    if (cursor > bottom) break;
    out += memberText(x + 12, cursor, 12, line(method));
    cursor += CARD.lineH;
  }
  return `${out}</g>`;
}

// Text a note shows: its body, or its name when the body is empty.
export function noteText(el) {
  return String(el.text || "").trim() ? el.text : el.name;
}

// Wrapped note lines at width `w`. Mirrors the note rows of `text::text_blocks`.
export function noteLines(el, w) {
  const hasText = String(el.text || "").trim() !== "";
  return wrapLines(noteText(el), w - NOTE_PAD_X, NOTE_FONT, hasText ? 10000 : 4, false, hasText);
}

// Width and height that show `text` in full. Mirrors `text::note_size`.
export function noteSize(text) {
  const wrap = (width) => wrapLines(text, width, NOTE_FONT, 10000, false, true);
  const longest = Math.max(0, ...wrap(NOTE_MAX_WIDTH - NOTE_PAD_X).map((line) => textWidth(line, NOTE_FONT)));
  const width = Math.min(NOTE_MAX_WIDTH, Math.max(NOTE_MIN_WIDTH, Math.ceil(longest + NOTE_PAD_X)));
  const count = Math.max(1, wrap(width - NOTE_PAD_X).length);
  return { width, height: Math.ceil(NOTE_PAD_Y + NOTE_LINE_H * count) };
}

function noteMarkup(el) {
  const { x, y, width: w, height: h } = el;
  const fold = Math.min(16, w / 4, h / 4);
  const d = `M ${r(x)} ${r(y)} H ${r(x + w - fold)} L ${r(x + w)} ${r(y + fold)} V ${r(y + h)} H ${r(x)} Z`;
  let out = pathShadow(d);
  out += `<path class="uml-shape" d="${d}" fill="var(--c-note)" stroke="var(--c-note-border)" stroke-width="1.3"/>`;
  out += `<path d="M ${r(x + w - fold)} ${r(y)} V ${r(y + fold)} H ${r(x + w)}" fill="none" stroke="var(--c-note-border)" stroke-width="1.2" vector-effect="non-scaling-stroke"/>`;
  // A note with a body shows all of it (the height grows); otherwise the name, 4 lines at most.
  out += textLines(noteLines(el, w), x + 11, y + 21, 16.5, { size: 12, anchor: "start", fill: "var(--c-note-ink)" });
  return out;
}

const PACKAGE_ATTR = { font: 11, lineH: 14.5 };

function packageMarkup(el, isProfile) {
  const { x, y, width: w, height: h } = el;
  const tabW = Math.min(w * 0.46, 118);
  const tabH = 17;
  const edge = `stroke-width="1.3" vector-effect="non-scaling-stroke"`;
  let out = shadow(x, y + tabH, w, h - tabH, 10);
  out += `<path class="uml-shape" d="M ${r(x)} ${r(y + 8)} V ${r(y + tabH - 6)} Q ${r(x)} ${r(y)} ${r(x + 8)} ${r(y)} H ${r(x + tabW - 8)} Q ${r(x + tabW)} ${r(y)} ${r(x + tabW + 5)} ${r(y + 7)} L ${r(x + tabW + 8)} ${r(y + tabH)} H ${r(x)} Z" style="fill:${SOFT};stroke:${EDGE_K}" ${edge}/>`;
  out += `<path class="uml-shape" d="M ${r(x)} ${r(y + tabH)} H ${r(x + w)} V ${r(y + h - 12)} Q ${r(x + w)} ${r(y + h)} ${r(x + w - 12)} ${r(y + h)} H ${r(x + 12)} Q ${r(x)} ${r(y + h)} ${r(x)} ${r(y + h - 12)} Z" style="fill:${SURFACE};stroke:${EDGE_K}" ${edge}/>`;
  const stereo = isProfile ? (el.stereotype || "profile") : (el.stereotype || "");
  let nameY = y + tabH + 30;
  if (String(stereo).trim()) {
    out += keyword(x + w / 2, y + tabH + 19, 10.5, stereo);
    nameY += 8;
  }
  const lines = nameLines(el, w - 24, 13.5, 2);
  out += textLines(lines, x + w / 2, nameY, 17.3, { size: 13.5, weight: 700 });
  // Attribute lines under the name (text.rs PACKAGE_ATTR_*, svg.rs package arm).
  const attrs = (el.attributes || []).map((s) => String(s).trim()).filter(Boolean);
  let baseline = nameY + (Math.max(lines.length, 1) - 1) * 17.3 + 15;
  for (const attr of attrs) {
    if (baseline > y + h - 4) break;
    out += plainLine(x + 12, baseline, PACKAGE_ATTR.font, truncateWidth(attr, w - 24, PACKAGE_ATTR.font));
    baseline += PACKAGE_ATTR.lineH;
  }
  return out;
}

function componentMarkup(el, holdsChildren = false) {
  const { x, y, width: w, height: h } = el;
  const rx = Math.min(12, h / 2);
  let out = cardBox(el, rx) + headerMarkup(el, Math.min(30, h), rx);
  const ix = x + w - 30;
  const iy = y + 4;
  const icon = `style="fill:${SURFACE};stroke:${LINE_K};stroke-width:1.3" vector-effect="non-scaling-stroke"`;
  out += box(ix, iy, 18, 22, 2.5, icon) + box(ix - 5, iy + 4, 10, 5, 1, icon) + box(ix - 5, iy + 13, 10, 5, 1, icon);
  const stereo = (el.stereotype || "").trim();
  if (holdsChildren) {
    // A container keeps its name (and stereotype) in the header band, clear of the icon.
    const cx = x + (w - 34) / 2;
    let by = y + 20;
    if (stereo) {
      out += keyword(cx, y + 11, 9, stereo);
      by = y + 24;
    }
    return out + textLines(nameLines(el, w - 54, 13, 1), cx, by, 16, { size: 13, weight: 700 });
  }
  const attrs = (el.attributes || []).map((s) => String(s).trim()).filter(Boolean);
  if (attrs.length) return out + componentDetailsMarkup(el, stereo, attrs);
  const lines = nameLines(el, w - 54, 13.5, 2);
  let base = y + 30 + (h - 30) / 2 + 4.5 - (Math.max(lines.length, 1) - 1) * 8.5;
  if (stereo) {
    base += 7;
    out += keyword(x + w / 2, base - 16, 10.5, stereo);
  }
  return out + textLines(lines, x + w / 2, base, 17.2, { size: 13.5, weight: 700 });
}

// Component with a details compartment. Geometry mirrors
// text.rs `content_height` and svg.rs `render_component_details`.
const COMPONENT_DETAILS = { stereoOffset: 12, nameFirst: 19, nameLineH: 17, gap: 8, lineH: 15, font: 11.5 };

function componentDetailsMarkup(el, stereo, attrs) {
  const { x, y, width: w, height: h } = el;
  let out = "";
  let top = 30;
  if (stereo) {
    out += keyword(x + w / 2, y + top + 14, 10.5, stereo);
    top += COMPONENT_DETAILS.stereoOffset;
  }
  const lines = nameLines(el, w - 24, 13.5, 2);
  const first = y + top + COMPONENT_DETAILS.nameFirst;
  out += textLines(lines, x + w / 2, first, COMPONENT_DETAILS.nameLineH, { size: 13.5, weight: 700 });
  const separator = first + (Math.max(lines.length, 1) - 1) * COMPONENT_DETAILS.nameLineH + COMPONENT_DETAILS.gap;
  out += rule(x, separator, w);
  const bottom = y + h - 6;
  let baseline = separator + COMPONENT_DETAILS.lineH;
  for (const attr of attrs) {
    if (baseline > bottom) break;
    out += plainLine(x + 13, baseline, COMPONENT_DETAILS.font, truncateWidth(attr, w - 26, COMPONENT_DETAILS.font));
    baseline += COMPONENT_DETAILS.lineH;
  }
  return out;
}

function interfaceCircleMarkup(el, required) {
  const { x, y, width: w, height: h } = el;
  const cx = x + w / 2;
  const rad = Math.min(18, w / 4, h / 4);
  const cy = y + Math.min(30, h * 0.36);
  // A required interface is a full dashed circle, as the routes assume.
  const dash = required ? ` stroke-dasharray="5 4"` : "";
  let out = ellipseShadow(cx, cy, rad, rad);
  out += `<circle cx="${r(cx)}" cy="${r(cy)}" r="${r(rad)}" style="fill:${SOFT};stroke:${LINE_K}" stroke-width="2"${dash} vector-effect="non-scaling-stroke"/>`;
  // Label under the circle: same font, pitch and wrap as svg.rs (text.rs INTERFACE_LABEL_*).
  out += textLines(nameLines(el, w - 8, 12.5, 3), cx, cy + rad + 15, 15, { size: 12.5, weight: 600 });
  return out;
}

function portMarkup(el) {
  const { x, y, width: w, height: h } = el;
  const size = Math.max(8, Math.min(22, w - 8, h - 20));
  const px = x + w / 2 - size / 2;
  const py = y + 7;
  let out = box(px, py, size, size, 4, symbol(1.6));
  out += box(px + size * 0.3, py + size * 0.3, size * 0.4, size * 0.4, 1.5, detail());
  // The halo keeps the owner's border from striking through the name.
  out += `<g class="port-name">${textLines(nameLines(el, w - 4, 11, 2), x + w / 2, py + size + 13, 13.8, { size: 11, weight: 600 })}</g>`;
  return out;
}

function artifactMarkup(el) {
  const { x, y, width: w, height: h } = el;
  const fold = Math.min(16, w / 4, h / 4);
  const d = `M ${r(x)} ${r(y + 8)} Q ${r(x)} ${r(y)} ${r(x + 8)} ${r(y)} H ${r(x + w - fold)} L ${r(x + w)} ${r(y + fold)} V ${r(y + h - 8)} Q ${r(x + w)} ${r(y + h)} ${r(x + w - 8)} ${r(y + h)} H ${r(x + 8)} Q ${r(x)} ${r(y + h)} ${r(x)} ${r(y + h - 8)} Z`;
  let out = pathShadow(d);
  out += `<path class="shape-card" d="${d}"/>`;
  out += `<path d="M ${r(x + w - fold)} ${r(y)} V ${r(y + fold)} H ${r(x + w)}" fill="none" style="stroke:${EDGE_K}" stroke-width="1.3" vector-effect="non-scaling-stroke"/>`;
  out += keyword(x + w / 2, y + 21, 10.5, (el.stereotype || "artifact").trim());
  const lines = nameLines(el, w - 22, 13, 2);
  const base = y + 28 + (h - 28) / 2 - (Math.max(lines.length, 1) - 1) * 8;
  out += textLines(lines, x + w / 2, base, 16.2, { size: 13, weight: 700 });
  return out;
}

function nodeMarkup(el, holdsChildren = false) {
  const { x, y, width: w, height: h } = el;
  const d = Math.min(13, w / 6, h / 6);
  const silhouette = `M ${r(x)} ${r(y + d)} L ${r(x + d)} ${r(y)} H ${r(x + w)} V ${r(y + h - d)} L ${r(x + w - d)} ${r(y + h)} H ${r(x)} Z`;
  const face = `class="uml-shape" style="fill:${SOFT};stroke:${EDGE_K}" stroke-width="1.3" stroke-linejoin="round"`;
  let out = pathShadow(silhouette);
  out += `<path d="M ${r(x)} ${r(y + d)} L ${r(x + d)} ${r(y)} H ${r(x + w)} L ${r(x + w - d)} ${r(y + d)} Z" ${face}/>`;
  out += `<path d="M ${r(x + w - d)} ${r(y + d)} L ${r(x + w)} ${r(y)} V ${r(y + h - d)} L ${r(x + w - d)} ${r(y + h)} Z" ${face}/>`;
  out += box(x, y + d, w - d, h - d, 2, `class="shape-card"`);
  const stereo = (el.stereotype || "").trim() || (el.kind === "device" ? "device" : el.kind === "execution_environment" ? "executionEnvironment" : el.kind === "container" ? "container" : el.kind === "process" ? "process" : "");
  const lines = nameLines(el, w - d - 22, 13.5, 2);
  let base = y + d + (h - d) / 2 + (stereo ? 9 : 5) - (Math.max(lines.length, 1) - 1) * 8.5;
  // A container keeps its name in the header, above its children.
  if (holdsChildren) base = y + d + (stereo ? 35 : 20);
  if (stereo) {
    base = Math.max(base, y + d + 33);
    out += keyword(x + (w - d) / 2, y + d + 18, 10.5, stereo);
  }
  out += textLines(lines, x + (w - d) / 2, base, 17, { size: 13.5, weight: 700 });
  return out;
}

// Stick figure. Same proportions as `figure` in svg.rs.
function figureMarkup(cx, top, small, color) {
  const [radius, neck, hips, arm, span, feet, leg, width] = small
    ? [8, 17, 38, 25, 14, 52, 11, 2]
    : [10.5, 27.5, 51, 37, 18, 69, 13, 2.1];
  const head = small ? 9 : 17;
  const stroke = color ? LINE_K : "var(--c-actor)";
  return `<g fill="none" style="stroke:${stroke}" stroke-width="${width}" stroke-linecap="round" stroke-linejoin="round" vector-effect="non-scaling-stroke">
    <circle cx="${r(cx)}" cy="${r(top + head)}" r="${radius}"/>
    <line x1="${r(cx)}" y1="${r(top + neck)}" x2="${r(cx)}" y2="${r(top + hips)}"/>
    <line x1="${r(cx - span)}" y1="${r(top + arm)}" x2="${r(cx + span)}" y2="${r(top + arm)}"/>
    <line x1="${r(cx)}" y1="${r(top + hips)}" x2="${r(cx - leg)}" y2="${r(top + feet)}"/>
    <line x1="${r(cx)}" y1="${r(top + hips)}" x2="${r(cx + leg)}" y2="${r(top + feet)}"/>
  </g>`;
}

function actorMarkup(el) {
  const { x, y, width: w } = el;
  const cx = x + w / 2;
  return figureMarkup(cx, y, false, safeColor(el.color))
    + textLines(nameLines(el, w - 4, 12.5, 2), cx, y + 84, 15.6, { size: 12.5, weight: 600 });
}

function ellipseMarkup(el, maxWidth) {
  const { x, y, width: w, height: h } = el;
  const cx = x + w / 2, cy = y + h / 2;
  return ellipseShadow(cx, cy, w / 2, h / 2)
    + `<ellipse cx="${r(cx)}" cy="${r(cy)}" rx="${r(w / 2)}" ry="${r(h / 2)}" ${symbol(1.5)}${dashAttr(el)}/>`
    + centredName(el, cx, cy, maxWidth, 12.5, 3, 16.2);
}

function useCaseMarkup(el) {
  return ellipseMarkup(el, el.width * 0.72);
}

// Tinted background of a container, its title at the top left.
function areaMarkup(el, { rx = 14, opacity = 0.45, fill = 0.04, dash = "", size = 14.5, top = 24, pitch = 18.5 }) {
  const { x, y, width: w, height: h } = el;
  let out = box(x, y, w, h, rx, `class="uml-shape" style="fill:${LINE_K};fill-opacity:${fill};stroke:${LINE_K};stroke-opacity:${opacity}" stroke-width="1.3"${dash}`);
  const lines = nameLines(el, Math.min(w - 32, 420), size, 2);
  out += textLines(lines, x + 16, y + top, pitch, { size, weight: 700, anchor: "start" });
  return out;
}

function systemBoundaryMarkup(el) {
  return areaMarkup(el, { size: 15, top: 22, pitch: 19 });
}

function actionMarkup(el, variant) {
  const { x, y, width: w, height: h } = el;
  let d = "";
  if (variant === "send_signal") {
    d = `M ${r(x + 6)} ${r(y)} H ${r(x + w - 18)} L ${r(x + w)} ${r(y + h / 2)} L ${r(x + w - 18)} ${r(y + h)} H ${r(x + 6)} Z`;
  } else if (variant === "accept_event") {
    d = `M ${r(x)} ${r(y)} H ${r(x + w)} V ${r(y + h)} H ${r(x)} L ${r(x + 16)} ${r(y + h / 2)} Z`;
  }
  const rx = Math.min(18, h / 2);
  let out = d
    ? pathShadow(d) + `<path d="${d}" ${symbol(1.4)} stroke-linejoin="round"/>`
    : shadow(x, y, w, h, rx) + box(x, y, w, h, rx, symbol(1.4));
  const stereo = variant === "send_signal" ? (el.stereotype || "sendSignal") : variant === "accept_event" ? (el.stereotype || "acceptEvent") : (el.stereotype || "");
  const lines = nameLines(el, w - 26, 12.5, 3);
  let base = y + h / 2 + 4.5 - (Math.max(lines.length, 1) - 1) * 8.1;
  if (stereo.trim()) {
    base += 6;
    out += keyword(x + w / 2, base - 14, 9.5, stereo);
  }
  return out + textLines(lines, x + w / 2, base, 16.2, { size: 12.5, weight: 600 });
}

function objectNodeMarkup(el) {
  const { x, y, width: w, height: h } = el;
  return shadow(x, y, w, h, 8) + box(x, y, w, h, 8, symbol(1.4))
    + centredName(el, x + w / 2, y + h / 2, w - 20, 12.5, 2, 16);
}

function interactionUseMarkup(el) {
  const { x, y, width: w, height: h } = el;
  let out = cardBox(el, 8);
  out += `<path d="M ${r(x)} ${r(y)} H ${r(x + 34)} V ${r(y + 19)} H ${r(x + 9)} L ${r(x)} ${r(y + 20)} Z" ${symbol(1.2)}/>`;
  out += txt(x + 17, y + 13.5, "ref", { size: 10.5, weight: 700 });
  return out + centredName(el, x + w / 2, y + h / 2 - 2.5, w - 22, 12.5, 2, 16);
}

function initialNodeMarkup(el) {
  const { x, y, width: w, height: h } = el;
  const rad = Math.max(4, Math.min(w, h) / 2 - 3);
  return `<circle class="uml-shape" cx="${r(x + w / 2)}" cy="${r(y + h / 2)}" r="${r(rad)}" style="fill:${INK};stroke:${INK}" stroke-width="1.5"/>`;
}

function ringMarkup(cx, cy, radius, width) {
  return `<circle cx="${r(cx)}" cy="${r(cy)}" r="${r(radius)}" style="fill:${SURFACE};stroke:${INK}" stroke-width="${width}" vector-effect="non-scaling-stroke"/>`;
}

function finalNodeMarkup(el) {
  const { x, y, width: w, height: h } = el;
  const cy = y + h / 2, cx = x + w / 2;
  const ro = Math.max(6, Math.min(w, h) / 2 - 3);
  return ringMarkup(cx, cy, ro, 2) + `<circle cx="${r(cx)}" cy="${r(cy)}" r="${r(ro * 0.56)}" style="fill:${INK}"/>`;
}

function flowFinalMarkup(el) {
  const { x, y, width: w, height: h } = el;
  const cx = x + w / 2, cy = y + h / 2;
  const ro = Math.max(6, Math.min(w, h) / 2 - 3);
  const k = ro * 0.7 / 1.4;
  return ringMarkup(cx, cy, ro, 2)
    + `<path d="M ${r(cx - k)} ${r(cy - k)} L ${r(cx + k)} ${r(cy + k)} M ${r(cx + k)} ${r(cy - k)} L ${r(cx - k)} ${r(cy + k)}" style="stroke:${INK}" stroke-width="1.9" stroke-linecap="round" vector-effect="non-scaling-stroke"/>`;
}

function diamondMarkup(el) {
  const { x, y, width: w, height: h } = el;
  const cx = x + w / 2, cy = y + h / 2;
  const pts = [[cx, y + 2], [x + w - 2, cy], [cx, y + h - 2], [x + 2, cy]];
  const d = pts.map(([px, py], i) => `${i ? "L" : "M"} ${r(px)} ${r(py)}`).join(" ") + " Z";
  let out = pathShadow(d);
  out += `<polygon points="${pts.map(([px, py]) => `${r(px)},${r(py)}`).join(" ")}" ${symbol(1.6)} stroke-linejoin="round"/>`;
  if (el.name && el.name.trim()) out += centredName(el, cx, cy - 1, w * 0.55, 11, 2, 13.2);
  return out;
}

function barMarkup(el) {
  const { x, y, width: w, height: h } = el;
  return box(x, y, w, Math.max(h, 8), Math.min(6, h / 2), `style="fill:${INK}"`);
}

function historyMarkup(el) {
  const { x, y, width: w, height: h } = el;
  const cx = x + w / 2, cy = y + h / 2;
  const rad = Math.max(6, Math.min(w, h) / 2 - 3);
  return ringMarkup(cx, cy, rad, 1.8) + txt(cx, cy + 5, "H", { size: 13, weight: 700 });
}

function stateMarkup(el, composite) {
  const { x, y, width: w, height: h } = el;
  const attrs = (el.attributes || []).map((s) => String(s).trim()).filter(Boolean);
  const stereo = (el.stereotype || "").trim();
  const rx = Math.min(composite ? 18 : 16, h / 2);
  if (!(composite || attrs.length || stereo)) {
    return shadow(x, y, w, h, rx) + box(x, y, w, h, rx, symbol(1.4))
      + centredName(el, x + w / 2, y + h / 2 - 0.5, w - 22, 13, 2, 16.6);
  }
  let out = cardBox(el, rx) + headerMarkup(el, Math.min(composite ? 30 : 32, h), rx);
  const lines = nameLines(el, w - (composite ? 24 : 22), 13, 1);
  if (stereo && !composite) out += keyword(x + w / 2, y + 12, 9.5, stereo);
  const nameY = composite ? y + 20 : stereo ? y + 25.5 : y + 21;
  out += textLines(lines, composite ? x + 14 : x + w / 2, nameY, 16, {
    size: 13, weight: 700, anchor: composite ? "start" : "middle",
  });
  let cursor = y + 48;
  for (const attr of attrs) {
    if (cursor > y + h - 6) break;
    out += plainLine(x + 12, cursor, 11.5, truncateWidth(attr, w - 24, 11.5));
    cursor += 16;
  }
  return out;
}

function partitionMarkup(el) {
  const { x, y, width: w, height: h } = el;
  const color = safeColor(el.color);
  const horizontal = !!el.props && el.props.orientation === "horizontal";
  const rx = Math.min(14, h / 2);
  // A user colour tints the title, mixed with the ink so it reads in both themes.
  const titleInk = color ? `color-mix(in srgb, ${color} 70%, var(--c-ink))` : INK;
  let out = box(x, y, w, h, 14, `class="uml-shape" style="fill:none;stroke:${LINE_K};stroke-opacity:0.55" stroke-width="1.3" stroke-dasharray="6 5"`);
  if (horizontal) {
    // horizontal swimlane: the lane title sits in a band on the left edge
    const label = String(el.name ?? "").trim();
    const bandW = 30;
    out += `<path d="M ${r(x)} ${r(y + rx)} Q ${r(x)} ${r(y)} ${r(x + rx)} ${r(y)} H ${r(x + bandW)} V ${r(y + h)} H ${r(x + rx)} Q ${r(x)} ${r(y + h)} ${r(x)} ${r(y + h - rx)} Z" style="fill:${SOFT};fill-opacity:0.6;stroke:${EDGE_K}" stroke-width="1.2" vector-effect="non-scaling-stroke"/>`;
    if (label) {
      out += `<text transform="translate(${r(x + 20)}, ${r(y + h / 2)}) rotate(-90)" text-anchor="middle" font-size="12.5" font-weight="700" style="fill:${titleInk}">${esc(truncateWidth(label, h - 16, 12.5, true))}</text>`;
    }
    return out;
  }
  const label = wrapLines(el.name, Math.min(w - 48, 380), 12.5, 1, true)[0] || "";
  if (label) {
    const tw = Math.min(w - 24, Math.max(64, textWidth(label, 12.5, true) + 24));
    out += `<path d="M ${r(x + 12)} ${r(y + 10)} H ${r(x + 12 + tw - 10)} L ${r(x + 12 + tw)} ${r(y + 20)} V ${r(y + 38)} H ${r(x + 12)} Z" style="fill:${SOFT};fill-opacity:0.6;stroke:${EDGE_K}" stroke-width="1.2" vector-effect="non-scaling-stroke"/>`;
    out += txt(x + 23, y + 28, label, { size: 12.5, weight: 700, anchor: "start", fill: titleInk });
  }
  return out;
}

function fragmentMarkup(el) {
  const { x, y, width: w, height: h } = el;
  const op = String((el.props && el.props.operator) || "alt").toUpperCase();
  const tabW = Math.max(46, textWidth(op, 11, true) + 20);
  let out = box(x, y, w, h, 10, `class="uml-shape" style="fill:${SURFACE};fill-opacity:0.55;stroke:${LINE_K};stroke-opacity:var(--k-line-op)" stroke-width="1.3"${dashAttr(el)}`);
  out += `<path d="M ${r(x)} ${r(y)} H ${r(x + tabW)} V ${r(y + 16)} L ${r(x + tabW - 8)} ${r(y + 24)} H ${r(x)} Z" ${symbol(1.2)}/>`;
  out += txt(x + (tabW - 6) / 2, y + 16, op, { size: 11, weight: 700 });
  // the fragment name is the guard/condition; nested fragments show theirs too
  const guard = wrapLines(el.name, w - 80, 11, 1, true)[0] || "";
  if (guard) out += txt(x + tabW + 10, y + 16, guard, { size: 11, weight: 600, anchor: "start" });
  // Operand guards (alt/else operands, par threads, ...) are listed under the
  // header, one per line, exactly as in the SVG export.
  const branches = (el.attributes || []).map((v) => String(v).trim()).filter(Boolean);
  let cursor = y + 38;
  for (const label of branches) {
    if (cursor > y + h - 8) break;
    out += txt(x + 12, cursor, truncateWidth(label, w - 20, 10.5, true), { size: 10.5, weight: 600, anchor: "start", fill: MUTED });
    cursor += 15;
  }
  return out;
}

function lifelineHeaderMarkup(el) {
  const { x, y, width: w } = el;
  const hh = lifelineHeaderHeight(el);
  const cx = x + w / 2;
  if (el.kind === "actor_lifeline") {
    return figureMarkup(cx, y, true, safeColor(el.color))
      + textLines(nameLines(el, w - 4, 12.5, 2), cx, y + 66, 15.5, { size: 12.5, weight: 700 });
  }
  const stereo = (el.stereotype || "").trim() || LIFELINE_STEREOTYPES[el.kind] || "";
  let out = shadow(x, y, w, hh, 10) + box(x, y, w, hh, 10, `class="shape-card shape-head"`);
  if (stereo) {
    out += keyword(cx, y + 17, 9.5, stereo);
    out += textLines(nameLines(el, w - 14, 12.5, 1), cx, y + 36, 16, { size: 12.5, weight: 700 });
  } else {
    const lines = nameLines(el, w - 14, 13, 2);
    out += textLines(lines, cx, y + 27 - (Math.max(lines.length, 1) - 1) * 7.5, 15.8, { size: 13, weight: 700 });
  }
  return out;
}

function timingLifelineMarkup(el) {
  const { x, y, width: w, height: h } = el;
  const labelW = Math.min(140, Math.max(84, w * 0.26));
  let out = box(x, y, w, h, 13, `class="uml-shape" style="fill:${SOFT};fill-opacity:0.5;stroke:${EDGE_K}" stroke-width="1.3"`);
  // ticks
  for (let tx = x + labelW + 16; tx < x + w - 10; tx += 48) {
    out += `<line x1="${r(tx)}" y1="${r(y + h - 7)}" x2="${r(tx)}" y2="${r(y + h - 1)}" style="stroke:${MUTED}" stroke-width="1" stroke-opacity="0.55" vector-effect="non-scaling-stroke"/>`;
  }
  // label block
  out += box(x + 6, y + 6, labelW - 12, h - 12, 9, `class="shape-card"`);
  const lines = nameLines(el, labelW - 24, 12.5, 2);
  out += textLines(lines, x + labelW / 2, y + h / 2 + 4.5 - (Math.max(lines.length, 1) - 1) * 7.8, 15.5, { size: 12.5, weight: 700 });
  return out;
}

function timingStateMarkup(el) {
  const { x, y, width: w, height: h } = el;
  const rx = Math.min(10, h / 2);
  return shadow(x, y, w, h, rx) + box(x, y, w, h, rx, symbol(1.4))
    + centredName(el, x + w / 2, y + h / 2 - 0.5, w - 14, 12, 2, 14.6);
}

// --- boundaries, regions, activations, DAG / DFD / graph nodes -------------

function dashAttr(el) {
  return el.props && el.props.style === "dashed" ? ` stroke-dasharray="7 5"` : "";
}

function boundaryMarkup(el) {
  const group = el.kind === "graph_group";
  return areaMarkup(el, { opacity: 0.55, dash: group ? "" : ` stroke-dasharray="8 5"` });
}

function stateRegionMarkup(el) {
  const { x, y, width: w, height: h } = el;
  let out = box(x, y, w, h, 8, `class="uml-shape" style="fill:none;stroke:${BORDER}" stroke-width="1.1" stroke-dasharray="6 5"`);
  const name = String(el.name ?? "").trim();
  if (name) out += txt(x + 10, y + 15, truncateWidth(`region: ${name}`, w - 16, 10.5, true), { size: 10.5, weight: 600, anchor: "start", fill: MUTED });
  return out;
}

function activationMarkup(el) {
  const { x, y, width: w, height: h } = el;
  return box(x, y, Math.max(w, 10), h, 2, symbol(1.3));
}

// Box of DAG nodes, inputs/outputs and DFD external entities.
function flatBoxMarkup(el, stereotype, rx) {
  const { x, y, width: w, height: h } = el;
  let out = shadow(x, y, w, h, rx) + box(x, y, w, h, rx, `${symbol(1.4)}${dashAttr(el)}`);
  const lines = nameLines(el, w - 20, 12.5, 2);
  let base = y + h / 2 + 4 - (Math.max(lines.length, 1) - 1) * 7.8;
  if (stereotype) {
    base += 7;
    out += keyword(x + w / 2, base - 15, 9.5, stereotype);
  }
  return out + textLines(lines, x + w / 2, base, 15.8, { size: 12.5, weight: 700 });
}

function dagMarkup(el) {
  if (el.kind === "dag_input") return flatBoxMarkup(el, "input", Math.min(el.height / 2, 24));
  if (el.kind === "dag_output") return flatBoxMarkup(el, "output", Math.min(el.height / 2, 24));
  return flatBoxMarkup(el, "", 6);
}

const AI_KEYWORDS = {
  ai_agent: "agent",
  ai_model: "model",
  ai_tool: "tool",
  ai_knowledge_store: "knowledge store",
  ai_data_source: "data source",
  ai_memory: "memory",
  ai_guardrail: "guardrail",
};

// AI architecture shapes: each kind has its own outline (readable without
// colour) and a keyword above the name. Mirrors `render_ai` in svg.rs.
function aiMarkup(el, holdsChildren) {
  const { x, y, width: w, height: h } = el;
  const paint = symbol(1.5);
  const line = detail();
  // Centre of the free area that holds the keyword and the name.
  let cx = x + w / 2;
  let cy = y + h / 2;
  let out = "";
  switch (el.kind) {
    case "ai_agent": {
      const c = Math.min(16, h / 4, w / 4);
      const d = `M ${r(x + c)} ${r(y)} H ${r(x + w - c)} L ${r(x + w)} ${r(y + c)} V ${r(y + h - c)} L ${r(x + w - c)} ${r(y + h)} H ${r(x + c)} L ${r(x)} ${r(y + h - c)} V ${r(y + c)} Z`;
      out += pathShadow(d) + `<path d="${d}" ${paint}/>`;
      break;
    }
    case "ai_model":
      out += shadow(x, y, w, h, 10) + box(x, y, w, h, 10, paint) + box(x + 4, y + 4, w - 8, h - 8, 7, line);
      break;
    case "ai_tool":
      out += shadow(x, y, w, h, 2) + box(x, y, w, h, 2, paint);
      out += `<path d="M ${r(x + 10)} ${r(y)} V ${r(y + h)} M ${r(x + w - 10)} ${r(y)} V ${r(y + h)}" ${line}/>`;
      break;
    case "ai_knowledge_store": {
      const ry = Math.min(12, h / 8);
      const d = `M ${r(x)} ${r(y + ry)} A ${r(w / 2)} ${r(ry)} 0 0 1 ${r(x + w)} ${r(y + ry)} V ${r(y + h - ry)} A ${r(w / 2)} ${r(ry)} 0 0 1 ${r(x)} ${r(y + h - ry)} Z`;
      out += pathShadow(d) + `<path d="${d}" ${paint}/>`;
      out += `<path d="M ${r(x)} ${r(y + ry)} A ${r(w / 2)} ${r(ry)} 0 0 0 ${r(x + w)} ${r(y + ry)}" ${line}/>`;
      cy += ry / 2;
      break;
    }
    case "ai_data_source": {
      const d = `M ${r(x)} ${r(y)} H ${r(x + w)} V ${r(y + h - 8)} Q ${r(x + w * 0.75)} ${r(y + h - 20)} ${r(x + w / 2)} ${r(y + h - 8)} Q ${r(x + w / 4)} ${r(y + h + 4)} ${r(x)} ${r(y + h - 8)} Z`;
      out += pathShadow(d) + `<path d="${d}" ${paint}/>`;
      cy -= 6;
      break;
    }
    case "ai_memory":
      out += shadow(x, y + 8, w - 8, h - 8, 8);
      out += box(x + 8, y, w - 8, h - 8, 8, paint) + box(x, y + 8, w - 8, h - 8, 8, paint);
      cx -= 4;
      cy += 4;
      break;
    default: {
      // Hatched barrier band on the left.
      const band = 14;
      out += shadow(x, y, w, h, 2) + box(x, y, w, h, 2, paint);
      let path = `M ${r(x + band)} ${r(y)} V ${r(y + h)}`;
      for (let top = y + 4; top + 10 <= y + h - 2; top += 9) {
        path += ` M ${r(x)} ${r(top + 10)} L ${r(x + band)} ${r(top)}`;
      }
      out += `<path d="${path}" ${line}/>`;
      cx += band / 2;
    }
  }
  const stereo = (el.stereotype || "").trim() || AI_KEYWORDS[el.kind];
  const lines = nameLines(el, w - 40, 13, 2);
  // A container shows its title at the top, above its children.
  const keyY = holdsChildren ? y + 20 : cy - (14 + Math.max(lines.length, 1) * 16) / 2 + 10;
  out += keyword(cx, keyY, 10.5, stereo);
  out += textLines(lines, cx, keyY + 17, 16, { size: 13, weight: 700 });
  return out;
}

function dfdProcessMarkup(el) {
  return ellipseMarkup(el, el.width * 0.68);
}

function dfdDataStoreMarkup(el) {
  const { x, y, width: w, height: h } = el;
  // Open-ended on the right (data store notation). The tint, from the notch,
  // ends where routes from that side arrive. Mirrors svg.rs.
  let out = box(x + 22, y, w - 22, h, 0, `style="fill:${SOFT}"`);
  out += `<path d="M ${r(x + w)} ${r(y)} H ${r(x + 22)} V ${r(y + h)} H ${r(x + w)}" class="uml-shape" style="fill:none;stroke:${LINE_K};stroke-opacity:var(--k-line-op)" stroke-width="1.6"/>`;
  return out + centredName(el, x + (w + 22) / 2, y + h / 2 - 0.5, w - 40, 12.5, 2, 15.8);
}

function graphNodeMarkup(el) {
  const { x, y, width: w, height: h } = el;
  const shape = (el.props && el.props.shape) || "box";
  const cx = x + w / 2, cy = y + h / 2;
  const paint = `${symbol(1.5)} stroke-linejoin="round"${dashAttr(el)}`;
  let points = null;
  if (shape === "hexagon") {
    const inset = Math.min(h * 0.28, w * 0.22);
    points = [[x + inset, y], [x + w - inset, y], [x + w, cy], [x + w - inset, y + h], [x + inset, y + h], [x, cy]];
  } else if (shape === "diamond") {
    points = [[cx, y], [x + w, cy], [cx, y + h], [x, cy]];
  } else if (shape === "parallelogram") {
    const skew = Math.min(h * 0.32, w * 0.2);
    points = [[x + skew, y], [x + w, y], [x + w - skew, y + h], [x, y + h]];
  }
  let out;
  if (points) {
    const d = points.map(([px, py], i) => `${i ? "L" : "M"} ${r(px)} ${r(py)}`).join(" ") + " Z";
    out = pathShadow(d) + `<polygon points="${points.map(([px, py]) => `${r(px)},${r(py)}`).join(" ")}" ${paint}/>`;
  } else if (shape === "ellipse" || shape === "circle") {
    out = ellipseShadow(cx, cy, w / 2, h / 2) + `<ellipse cx="${r(cx)}" cy="${r(cy)}" rx="${r(w / 2)}" ry="${r(h / 2)}" ${paint}/>`;
  } else {
    const rx = shape === "rounded" || shape === "pill" ? Math.min(h / 2, 30) : 10;
    out = shadow(x, y, w, h, rx) + box(x, y, w, h, rx, paint);
  }
  return out + centredName(el, cx, cy - 0.5, w * 0.68, 12.5, 3, 15.8);
}

// ---------------------------------------------------------------------------
// Palette glyphs
// ---------------------------------------------------------------------------

export function paletteGlyph(kind) {
  const s = 'fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"';
  switch (kind) {
    case "class": case "abstract_class": case "structured_classifier": case "part": case "stereotype": case "metaclass":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><rect ${s} x="4" y="3" width="16" height="18" rx="2.5"/><path ${s} d="M4 9h16M4 14h16"/></svg>`;
    case "interface": case "provided_interface":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><circle ${s} cx="12" cy="12" r="7.5"/><path ${s} d="M8 12h8"/></svg>`;
    case "object":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><rect ${s} x="4" y="5" width="16" height="14" rx="2.5"/><path ${s} d="M8 15h8"/></svg>`;
    case "required_interface": case "use_case":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><ellipse ${s} cx="12" cy="12" rx="9" ry="6"/></svg>`;
    case "enum":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><rect ${s} x="4" y="3" width="16" height="18" rx="2.5"/><path ${s} d="M4 9h16M8 13h5M8 17h7"/></svg>`;
    case "package": case "profile":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><path ${s} d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/></svg>`;
    case "component":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><rect ${s} x="5" y="4" width="14" height="16" rx="2"/><path ${s} d="M9 8H3M9 12H3M9 16H3"/></svg>`;
    case "port":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><rect ${s} x="7" y="7" width="10" height="10" rx="2"/><path ${s} d="M3 12h4M17 12h4"/></svg>`;
    case "artifact":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><path ${s} d="M6 3h9l4 4v14H6z"/><path ${s} d="M15 3v4h4"/></svg>`;
    case "node":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><path ${s} d="M12 3l8 4v10l-8 4-8-4V7z"/><path ${s} d="M12 3v8m0 0 8-4m-8 4-8-4m8 4v10"/></svg>`;
    case "device":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><rect ${s} x="3" y="4" width="18" height="12" rx="2"/><path ${s} d="M8 20h8M12 16v4"/></svg>`;
    case "execution_environment":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><rect ${s} x="4" y="4" width="16" height="16" rx="2"/><path ${s} d="M8 9h8M8 13h8M8 17h4"/></svg>`;
    case "actor": case "actor_lifeline":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><circle ${s} cx="12" cy="5" r="2.6"/><path ${s} d="M12 8v7M6 11h12M12 15l-4 5M12 15l4 5"/></svg>`;
    case "system_boundary":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><rect ${s} x="3" y="4" width="18" height="16" rx="2.5" stroke-dasharray="3 2.5"/></svg>`;
    case "action": case "object_node": case "send_signal": case "accept_event":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><rect ${s} x="3" y="6" width="18" height="12" rx="4"/></svg>`;
    case "initial_node": case "initial_pseudo":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><circle cx="12" cy="12" r="6" fill="currentColor"/></svg>`;
    case "final_node": case "final_state":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><circle ${s} cx="12" cy="12" r="8"/><circle cx="12" cy="12" r="4" fill="currentColor"/></svg>`;
    case "flow_final_node":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><circle ${s} cx="12" cy="12" r="8"/><path ${s} d="m9 9 6 6m0-6-6 6"/></svg>`;
    case "decision_node": case "merge_node": case "choice_pseudo":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><path ${s} d="m12 3 9 9-9 9-9-9z"/></svg>`;
    case "fork_node": case "join_node": case "fork_bar": case "join_bar":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><rect x="4" y="10" width="16" height="4" rx="2" fill="currentColor"/></svg>`;
    case "partition": case "fragment":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><rect ${s} x="3" y="4" width="18" height="16" rx="2"/><path ${s} d="M3 9h7v0"/></svg>`;
    case "state": case "composite_state":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><rect ${s} x="3" y="5" width="18" height="14" rx="5"/><path ${s} d="M7 10h10"/></svg>`;
    case "history_pseudo":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><circle ${s} cx="12" cy="12" r="8"/><path ${s} d="M9 8v8m0-4h5m0-4v8"/></svg>`;
    case "lifeline":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><rect ${s} x="5" y="3" width="14" height="7" rx="2"/><path ${s} d="M12 10v11" stroke-dasharray="3 2.5"/></svg>`;
    case "boundary_lifeline": case "control_lifeline": case "entity_lifeline":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><circle ${s} cx="12" cy="5" r="2.5"/><path ${s} d="M5 10h14l-3.5 4M12 10v10" /></svg>`;
    case "interaction_use":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><rect ${s} x="3" y="5" width="18" height="14" rx="2"/><path ${s} d="M3 11h7V5"/></svg>`;
    case "timing_lifeline":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><rect ${s} x="3" y="5" width="18" height="14" rx="2"/><path ${s} d="M3 12h18"/></svg>`;
    case "timing_state":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><path ${s} d="M3 15h5l3-6h6l3 6h1"/></svg>`;
    case "note":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><path ${s} d="M5 3h10l4 4v14H5z"/><path ${s} d="M15 3v4h4"/></svg>`;
    case "architecture_boundary": case "graph_group":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><rect ${s} x="3" y="4" width="18" height="16" rx="5" stroke-dasharray="3 2.5"/></svg>`;
    case "state_region":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><rect ${s} x="3" y="4" width="18" height="16" rx="3" stroke-dasharray="4 3"/></svg>`;
    case "activation":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><rect x="9" y="3" width="6" height="18" rx="1.5" fill="currentColor"/></svg>`;
    case "container": case "process":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><path ${s} d="M12 3l8 4v10l-8 4-8-4V7z"/><path ${s} d="M12 3v8m0 0 8-4m-8 4-8-4m8 4v10"/></svg>`;
    case "c4_person":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><circle ${s} cx="12" cy="7" r="3.2"/><path ${s} d="M6 20v-4a6 6 0 0 1 12 0v4"/></svg>`;
    case "c4_database":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><ellipse ${s} cx="12" cy="6" rx="7" ry="2.6"/><path ${s} d="M5 6v12c0 1.4 3.1 2.6 7 2.6s7-1.2 7-2.6V6"/></svg>`;
    case "c4_system": case "c4_external_system": case "c4_container": case "c4_component": case "c4_code":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><rect ${s} x="4" y="3" width="16" height="18" rx="2.5"/><path ${s} d="M4 9h16"/></svg>`;
    case "dag_node": case "dag_input": case "dag_output": case "dfd_external_entity":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><rect ${s} x="3" y="6" width="18" height="12" rx="3"/></svg>`;
    case "dfd_process":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><ellipse ${s} cx="12" cy="12" rx="9" ry="6"/></svg>`;
    case "dfd_data_store":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><path ${s} d="M7 6h12M7 18h12M7 6v12"/></svg>`;
    case "graph_node":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><circle ${s} cx="12" cy="12" r="8"/></svg>`;
    case "ai_agent":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><path ${s} d="M8 4h8l5 5v6l-5 5H8l-5-5V9z"/></svg>`;
    case "ai_model":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><rect ${s} x="3" y="5" width="18" height="14" rx="3"/><rect ${s} x="6" y="8" width="12" height="8" rx="1.5"/></svg>`;
    case "ai_tool":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><rect ${s} x="3" y="6" width="18" height="12" rx="1"/><path ${s} d="M7 6v12M17 6v12"/></svg>`;
    case "ai_knowledge_store":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><ellipse ${s} cx="12" cy="6" rx="7" ry="2.6"/><path ${s} d="M5 6v12c0 1.4 3.1 2.6 7 2.6s7-1.2 7-2.6V6"/></svg>`;
    case "ai_data_source":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><path ${s} d="M4 4h16v14q-4-3-8 0t-8 0z"/></svg>`;
    case "ai_memory":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><rect ${s} x="3" y="8" width="15" height="12" rx="2"/><path ${s} d="M6 8V6a2 2 0 0 1 2-2h11a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-1"/></svg>`;
    case "ai_guardrail":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><rect ${s} x="3" y="5" width="18" height="14" rx="1"/><path ${s} d="M8 5v14M3 10l5-4M3 15l5-4M3 19l5-4"/></svg>`;
    default:
      return `<svg width="22" height="22" viewBox="0 0 24 24"><rect ${s} x="4" y="4" width="16" height="16" rx="3"/></svg>`;
  }
}

export function relationshipGlyph(kind) {
  const colors = "currentColor";
  const s = `fill="none" stroke="${colors}" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"`;
  const dash = (d) => (d ? ` stroke-dasharray="4 3"` : "");
  let line = `<line x1="3" y1="8" x2="29" y2="8" ${s}/>`;
  let extra = "";
  let start = "";
  switch (kind) {
    case "association": case "link": case "connector": case "communication_path": case "timing_transition":
      if (kind === "timing_transition") extra = `<path d="M24 4l5 4-5 4" ${s}/>`;
      break;
    case "directed_association": case "extension": case "control_flow": case "flow": case "object_flow": case "transition":
      extra = `<path d="M24 4l5 4-5 4" ${s}/>`;
      break;
    case "generalization": case "realization":
      line = `<line x1="3" y1="8" x2="24" y2="8" ${s}${dash(kind === "realization")}/>`;
      extra = `<path d="M24 3.5L31 8l-7 4.5z" fill="var(--bg-elevated)" ${s}/>`;
      break;
    case "dependency": case "usage": case "import": case "access": case "merge": case "include": case "extend": case "deployment": case "manifest":
      line = `<line x1="3" y1="8" x2="29" y2="8" ${s} stroke-dasharray="4 3"/>`;
      extra = `<path d="M24 4l5 4-5 4" ${s}/>`;
      break;
    case "aggregation":
      start = `<path d="M4 8l5-3.5L14 8l-5 3.5z" fill="var(--bg-elevated)" ${s}/>`;
      line = `<line x1="13" y1="8" x2="31" y2="8" ${s}/>`;
      break;
    case "composition":
      start = `<path d="M4 8l5-3.5L14 8l-5 3.5z" fill="currentColor" ${s}/>`;
      line = `<line x1="13" y1="8" x2="31" y2="8" ${s}/>`;
      break;
    case "message_sync": case "message_async": case "message_create": case "message_destroy":
      extra = `<path d="M24 4l5 4-5 4" ${s}/>`;
      break;
    case "message_reply":
      line = `<line x1="3" y1="8" x2="29" y2="8" ${s} stroke-dasharray="4 3"/>`;
      extra = `<path d="M24 4l5 4-5 4" ${s}/>`;
      break;
    case "interface_provided":
      extra = `<circle cx="28" cy="8" r="3.5" ${s}/>`;
      break;
    case "interface_required":
      line = `<line x1="3" y1="8" x2="29" y2="8" ${s} stroke-dasharray="4 3"/>`;
      extra = `<path d="M24 4l5 4-5 4" ${s}/>`;
      break;
    case "ai_guards":
      line = `<line x1="3" y1="8" x2="29" y2="8" ${s} stroke-dasharray="1 3"/>`;
      extra = `<path d="M24 4l5 4-5 4" ${s}/>`;
      break;
    case "ai_retrieves":
      line = `<line x1="3" y1="8" x2="29" y2="8" ${s} stroke-dasharray="4 3"/>`;
      extra = `<path d="M24 4l5 4-5 4" ${s}/>`;
      break;
    case "ai_invokes":
      extra = `<path d="M24 4l5 4-5 4" ${s}/>`;
      break;
    case "ai_delegates":
    case "exception_handler": case "c4_uses": case "c4_contains":
      line = `<line x1="3" y1="8" x2="29" y2="8" ${s} stroke-dasharray="4 3"/>`;
      extra = `<path d="M24 4l5 4-5 4z" fill="currentColor"/>`;
      break;
    case "dag_dependency": case "data_flow": case "graph_edge":
      extra = `<path d="M24 4l5 4-5 4z" fill="currentColor"/>`;
      break;
    case "graph_link":
      extra = `<path d="M24 4l5 4-5 4" ${s}/>`;
      break;
    default:
      extra = `<path d="M24 4l5 4-5 4" ${s}/>`;
  }
  return `<svg class="rel-glyph" width="34" height="16" viewBox="0 0 34 16">${start}${line}${extra}</svg>`;
}

// ---------------------------------------------------------------------------
// Relationships
// ---------------------------------------------------------------------------

const REL_STYLE = {
  association: {},
  directed_association: { end: "open" },
  aggregation: { start: "diamond-hollow" },
  composition: { start: "diamond-filled" },
  generalization: { end: "triangle" },
  realization: { end: "triangle", dash: true },
  dependency: { end: "open", dash: true },
  usage: { end: "open", dash: true },
  import: { end: "open", dash: true },
  access: { end: "open", dash: true },
  merge: { end: "open", dash: true },
  include: { end: "open", dash: true },
  extend: { end: "open", dash: true },
  link: {},
  flow: { end: "filled" },
  object_flow: { end: "filled" },
  transition: { end: "filled" },
  connector: {},
  interface_provided: {},
  interface_required: { end: "open", dash: true },
  exception_handler: { end: "filled", dash: true },
  ai_invokes: { end: "open" },
  ai_retrieves: { end: "open", dash: true },
  ai_delegates: { end: "filled", dash: true },
  ai_guards: { end: "open", dash: true, pattern: "2 4" },
  c4_uses: { end: "filled", dash: true },
  c4_contains: { end: "filled", dash: true },
  dag_dependency: { end: "filled" },
  data_flow: { end: "filled" },
  graph_edge: { end: "filled" },
  graph_link: {},
  deployment: { end: "open", dash: true },
  communication_path: {},
  manifest: { end: "open", dash: true },
  extension: { end: "triangle" },
  control_flow: { end: "filled" },
  timing_transition: { end: "filled" },
};

export function sequenceLayout(diagram) {
  const lifelines = diagram.elements.filter(isLifeline);
  const headerBottom = lifelines.reduce((m, el) => Math.max(m, el.y + lifelineHeaderHeight(el)), 0);
  const messages = diagram.relationships
    .map((rel, idx) => ({ rel, idx }))
    .filter(({ rel }) => isMessage(rel))
    .sort((a, b) => {
      const ao = a.rel.order ?? Number.MAX_SAFE_INTEGER;
      const bo = b.rel.order ?? Number.MAX_SAFE_INTEGER;
      return ao - bo || a.idx - b.idx;
    });
  const baseY = headerBottom + 72;
  const spacing = 58;
  const positions = new Map();
  messages.forEach(({ rel }, i) => {
    positions.set(rel.id, baseY + i * spacing);
  });
  return { lifelines, messages, positions, baseY, spacing };
}

function edgeLabelText(rel, ctx) {
  const defaultLabels = ctx.defaultLabels || {};
  let label = (rel.label ?? "").trim();
  if (!label && !isMessage(rel)) label = (defaultLabels[rel.kind] || FALLBACK_REL_LABELS[rel.kind] || "").trim();
  if (!label && isMessage(rel)) label = MESSAGES_DEFAULT_LABELS[rel.kind] || "";
  const technology = String((rel.props && rel.props.technology) || "").trim();
  if (technology && rel.kind === "c4_uses") label = label ? `${label} [${technology}]` : `[${technology}]`;
  const protocol = String((rel.props && rel.props.protocol) || "").trim();
  if (protocol && !label.includes(protocol)) label = label ? `${label} [${protocol}]` : protocol;
  const direction = String((rel.props && rel.props.direction) || "").trim();
  if (direction === "bidirectional" && !label.toLowerCase().includes("bidirectional")) {
    label = label ? `${label} [bidirectional]` : "bidirectional";
  }
  return label;
}

function edgeGeometry(rel, from, to, diagram, ctx = {}) {
  const routedLoop = Array.isArray(rel.waypoints) && rel.waypoints.some((p) => p && Number.isFinite(Number(p.x)) && Number.isFinite(Number(p.y)));
  const self = rel.from === rel.to && !routedLoop;
  let points;
  let labelPos;
  let multStart = null, multEnd = null;
  if (self) {
    const c = selectionRect(from);
    const x0 = c.x + c.w;
    const y0 = c.y + c.h * 0.32;
    const out = 42;
    const topY = c.y - 6;
    points = [
      { x: x0, y: y0 },
      { x: x0 + out, y: y0 },
      { x: x0 + out, y: topY },
      { x: c.x + c.w * 0.62, y: topY },
    ];
    labelPos = { x: x0 + out + 8, y: (y0 + topY) / 2 + 4, anchor: "start" };
  } else {
    // Same polyline as the domain (`relationship_points`), so the canvas, the
    // SVG export and the layout checks always agree.
    points = relationshipPoints(diagram, rel);
    labelPos = labelAnchorFor(rel, diagram, points, ctx);
    multStart = multiplicityAnchor(points, rel.sourceMultiplicity, true, rel.from === rel.to);
    multEnd = multiplicityAnchor(points, rel.targetMultiplicity, false, rel.from === rel.to);
  }
  return { self, points, labelPos, multStart, multEnd };
}

// Returns the polyline used to draw a relationship (world coordinates).
export function relationshipPolyline(rel, diagram) {
  if (!rel || !diagram) return [];
  const from = elementById(diagram, rel.from);
  const to = elementById(diagram, rel.to);
  if (!from || !to) return [];
  return edgeGeometry(rel, from, to, diagram).points;
}

export function relationshipMarkup(rel, diagram, ctx = {}) {
  const selected = ctx.selected && ctx.selected.type === "relationship" && ctx.selected.id === rel.id;
  const cls = `uml-edge${selected ? " is-selected" : ""}`;
  const label = edgeLabelText(rel, ctx);
  if (isMessage(rel) && diagram.kind === "sequence") {
    return sequenceMessageMarkup(rel, diagram, ctx, cls, label);
  }
  const from = elementById(diagram, rel.from);
  const to = elementById(diagram, rel.to);
  if (!from || !to) return "";
  const style = REL_STYLE[rel.kind] || { end: "open" };
  const { self, points } = edgeGeometry(rel, from, to, diagram, ctx);
  const spec = lineWeightSpec(diagram, rel);
  const sw = spec.stroke + (selected ? 0.8 : 0);
  const ms = spec.scale;

  // Trim line ends for markers
  const startTrim = !self && style.start && style.start.startsWith("diamond") ? 17 * ms : 0;
  const endTrim = style.end ? (style.end === "triangle" ? 13 : 10) * ms : 0;
  let linePoints = points.map((p) => ({ ...p }));
  if (startTrim) linePoints = trimStart(linePoints, startTrim);
  if (endTrim) linePoints = trimEnd(linePoints, endTrim);
  // Marker lengths as in the SVG export.
  const startMarker = !self && style.start ? 16 * ms : 0;
  const endMarker = style.end ? { triangle: 14, open: 12, filled: 12 }[style.end] * ms : 0;
  const rest = (marker, trim) => (marker ? Math.max(marker - trim, 0.1) : 0);

  let out = `<g class="${cls}" data-rel-id="${esc(rel.id)}"${edgeColorStyle(rel, diagram)}>`;
  out += `<path class="edge-line${style.dash ? " is-dashed" : ""}" d="${pathFrom(linePoints, rest(startMarker, startTrim), rest(endMarker, endTrim))}"${style.dash ? ` stroke-dasharray="${style.pattern || "7 5"}"` : ""} style="stroke-width:${sw}"/>`;
  out += `<path class="edge-halo" d="${pathFrom(points, startMarker, endMarker)}"/>`;

  // markers at target
  const tip = points[points.length - 1];
  const prev = points[points.length - 2];
  const angle = Math.atan2(tip.y - prev.y, tip.x - prev.x);
  if (style.end === "open") out += openArrow(tip, angle, 12 * ms, 6.8 * ms, sw);
  else if (style.end === "filled") out += filledArrow(tip, angle, 12 * ms, 5.6 * ms);
  else if (style.end === "triangle") out += hollowTriangle(tip, angle, 14 * ms, 7.2 * ms, sw);
  // start marker
  if (!self && style.start) {
    const sp = points[0];
    const sn = points[1];
    const sa = Math.atan2(sn.y - sp.y, sn.x - sp.x);
    out += diamondMarker(sp, sa, 16 * ms, 6 * ms, style.start === "diamond-filled", sw);
  }

  if (!ctx.skipLabels) out += edgeLabelLayer(rel, from, to, label, selected, style, diagram, ctx);
  out += `</g>`;
  return out;
}

// Rendered in a layer above the nodes so labels stay readable over shapes.
export function relationshipLabelMarkup(rel, diagram, ctx = {}) {
  const from = elementById(diagram, rel.from);
  const to = elementById(diagram, rel.to);
  if (!from || !to) return "";
  const selected = ctx.selected && ctx.selected.type === "relationship" && ctx.selected.id === rel.id;
  const label = edgeLabelText(rel, ctx);
  if (isMessage(rel)) {
    if (diagram.kind !== "sequence") return "";
    const cls = `uml-edge${selected ? " is-selected" : ""}`;
    return `<g class="${cls}"${edgeColorStyle(rel, diagram)}>${sequenceMessageMarkup(rel, diagram, ctx, cls, label, true)}</g>`;
  }
  return edgeLabelLayer(rel, from, to, label, selected, REL_STYLE[rel.kind] || { end: "open" }, diagram, ctx);
}

function edgeLabelLayer(rel, from, to, label, selected, style, diagram, ctx = {}) {
  const { self, labelPos, multStart, multEnd } = edgeGeometry(rel, from, to, diagram, ctx);
  const sm = (rel.sourceMultiplicity ?? "").trim();
  const tm = (rel.targetMultiplicity ?? "").trim();
  const hasMult = !self && (sm || tm);
  if (!label && !hasMult) return "";
  let out = `<g class="uml-edge edge-labels${selected ? " is-selected" : ""}" data-label-rel="${esc(rel.id)}"${edgeColorStyle(rel, diagram)}>`;
  if (label) {
    out += `<text class="edge-label" x="${r(labelPos.x)}" y="${r(labelPos.y)}" text-anchor="${labelPos.anchor}">${esc(label)}</text>`;
  }
  if (!self) {
    if (sm && multStart) out += `<text class="edge-mult" x="${r(multStart.x)}" y="${r(multStart.y)}" text-anchor="middle">${esc(sm)}</text>`;
    if (tm && multEnd) out += `<text class="edge-mult" x="${r(multEnd.x)}" y="${r(multEnd.y)}" text-anchor="middle">${esc(tm)}</text>`;
  }
  out += `</g>`;
  return out;
}

function sequenceMessageMarkup(rel, diagram, ctx, cls, label, labelsOnly = false) {
  const layout = ctx.sequenceLayout || sequenceLayout(diagram);
  const from = elementById(diagram, rel.from);
  const to = elementById(diagram, rel.to);
  if (!from || !to) return "";
  const y = layout.positions.get(rel.id) ?? layout.baseY;
  const x1 = from.x + from.width / 2;
  const x2 = to.x + to.width / 2;
  const self = rel.from === rel.to;
  const style = REL_STYLE[rel.kind] || { end: "filled" };
  const dash = rel.kind === "message_reply";
  const spec = lineWeightSpec(diagram, rel);
  const lineStyle = ` style="stroke-width:${spec.stroke}"`;
  let line = "", extra = "", labelX, labelY, anchor = "middle";
  if (self) {
    const w = 46, h = 26;
    const path = `M ${r(x1)} ${r(y - 4)} H ${r(x1 + w)} V ${r(y - 4 + h)} H ${r(x1 + 6)}`;
    line = `<path class="edge-line" d="${path}"${dash ? ' stroke-dasharray="7 5"' : ""}${lineStyle}/><path class="edge-halo" d="${path}"/>`;
    const tip = { x: x1 + 6, y: y - 4 + h };
    extra = arrowFor(rel.kind, tip, Math.PI, spec);
    if (rel.kind === "message_destroy") extra += destroyMark(tip);
    labelX = x1 + w + 8; labelY = y + h - 1; anchor = "start";
  } else {
    const rightward = x2 > x1;
    const tip = { x: x2, y };
    const lineStart = { x: x1, y };
    line = `<line class="edge-line" x1="${r(lineStart.x)}" y1="${r(y)}" x2="${r(tip.x)}" y2="${r(y)}"${dash ? ' stroke-dasharray="7 5"' : ""}${lineStyle}/>
      <line class="edge-halo" x1="${r(lineStart.x)}" y1="${r(y)}" x2="${r(tip.x)}" y2="${r(y)}"/>`;
    extra = arrowFor(rel.kind, tip, rightward ? 0 : Math.PI, spec);
    if (rel.kind === "message_destroy") extra += destroyMark(tip);
    labelX = (x1 + x2) / 2;
    labelY = y - 9;
  }
  let out = `<g class="${cls}" data-rel-id="${esc(rel.id)}"${edgeColorStyle(rel, diagram)}>${line}`;
  out += extra;
  // Labels are drawn in the label layer (above activation bars), see relationshipLabelMarkup.
  let labelOut = "";
  // UML writes a message guard before the name: `[guard] name()`.
  const guard = String((rel.props && rel.props.guard) || "").trim();
  const guardText = guard ? `[${guard}]` : "";
  const plain = [guardText, label].filter(Boolean).join(" ");
  if (plain) {
    // Opaque backing so lifelines and activation bars do not cut through the label.
    const labelW = textWidth(plain, 12) + 10;
    const bgX = anchor === "start" ? labelX - 5 : labelX - labelW / 2;
    labelOut += `<rect class="edge-label-bg" x="${r(bgX)}" y="${r(labelY - 10)}" width="${r(labelW)}" height="16" rx="3"/>`;
    const guardSpan = guardText ? `<tspan class="edge-guard">${esc(guardText)}</tspan> ` : "";
    labelOut += `<text class="edge-label" x="${r(labelX)}" y="${r(labelY)}" text-anchor="${anchor}">${guardSpan}${esc(label)}</text>`;
  }
  if (labelsOnly) return labelOut;
  if (!ctx.skipLabels) out += labelOut;
  out += `</g>`;
  return out;
}

function arrowFor(kind, tip, angle, spec = { stroke: 1.6, scale: 1 }) {
  const { stroke: sw, scale: ms } = spec;
  if (kind === "message_reply" || kind === "message_async" || kind === "message_create" || kind === "message_destroy") {
    return openArrow(tip, angle, 12 * ms, 6.5 * ms, sw);
  }
  return filledArrow(tip, angle, 12 * ms, 5.6 * ms);
}

function destroyMark(tip) {
  const s = 7;
  return `<path d="M ${r(tip.x - s)} ${r(tip.y - s)} L ${r(tip.x + s)} ${r(tip.y + s)} M ${r(tip.x + s)} ${r(tip.y - s)} L ${r(tip.x - s)} ${r(tip.y + s)}" fill="none" stroke="var(--c-edge)" stroke-width="2" stroke-linecap="round" vector-effect="non-scaling-stroke"/>`;
}

const BEND_RADIUS = 9;

// The polyline with rounded bends. Mirrors `rounded_path` in svg.rs. `start`
// and `end` are what the markers still need of the end segments (0: no
// marker), so a line stays straight under them and where it meets a shape.
function pathFrom(points, start = 0, end = 0) {
  const pts = [];
  for (const point of points) {
    const prev = pts[pts.length - 1];
    if (prev && Math.hypot(point.x - prev.x, point.y - prev.y) <= 0.5) continue;
    if (pts.length >= 2) {
      const a = pts[pts.length - 2];
      const cross = (prev.x - a.x) * (point.y - prev.y) - (prev.y - a.y) * (point.x - prev.x);
      const dot = (prev.x - a.x) * (point.x - prev.x) + (prev.y - a.y) * (point.y - prev.y);
      if (Math.abs(cross) < 0.01 && dot >= 0) pts.pop();
    }
    pts.push(point);
  }
  if (pts.length < 2) return "";
  const last = pts.length - 1;
  const room = (length, atEnd, marker) => (atEnd && marker > 0 ? Math.max(length - marker, 0) : length / 2);
  let d = `M ${r(pts[0].x)} ${r(pts[0].y)}`;
  for (let i = 1; i < last; i++) {
    const prev = pts[i - 1], cur = pts[i], next = pts[i + 1];
    const v1 = norm(sub(prev, cur)), v2 = norm(sub(next, cur));
    const radius = Math.min(BEND_RADIUS, room(dist(prev, cur), i === 1, start), room(dist(cur, next), i + 1 === last, end));
    if (radius < 1) {
      d += ` L ${r(cur.x)} ${r(cur.y)}`;
      continue;
    }
    const p1 = { x: cur.x + v1.x * radius, y: cur.y + v1.y * radius };
    const p2 = { x: cur.x + v2.x * radius, y: cur.y + v2.y * radius };
    d += ` L ${r(p1.x)} ${r(p1.y)} Q ${r(cur.x)} ${r(cur.y)} ${r(p2.x)} ${r(p2.y)}`;
  }
  d += ` L ${r(pts[last].x)} ${r(pts[last].y)}`;
  return d;
}

// Baseline of a non-message relationship label: the anchor the domain chose
// (`relationship_label_anchors`, fetched from the backend and passed in through
// ctx.labelAnchors as a Map), centred on its x. Until the backend answers (or
// in the browser mock) the label sits on the midpoint of the route, below a
// horizontal run (the multiplicities are above it).
function labelAnchorFor(rel, diagram, points, ctx = {}) {
  const anchor = ctx.labelAnchors ? ctx.labelAnchors.get(rel.id) : null;
  // An anchor computed for an older route (the edge moved since) is stale: use the fallback.
  if (anchor && (anchor.sig === undefined || anchor.sig === polylineSignature(points))) {
    return { x: anchor.x, y: anchor.y, anchor: "middle" };
  }
  const hasMult = Boolean(String(rel.sourceMultiplicity ?? "").trim() || String(rel.targetMultiplicity ?? "").trim());
  return labelAnchor(points, hasMult);
}

// Compact identity of a route, to tell whether a backend label anchor still applies.
export function polylineSignature(points) {
  return points.map((p) => `${Math.round(p.x)},${Math.round(p.y)}`).join(";");
}

function labelAnchor(points, hasMult = false) {
  let total = 0;
  const lens = [];
  for (let i = 1; i < points.length; i++) {
    const l = dist(points[i - 1], points[i]);
    lens.push(l);
    total += l;
  }
  if (!total) return { x: points[0].x + 8, y: points[0].y - 8, anchor: "start" };
  let remaining = total / 2;
  for (let i = 0; i < lens.length; i++) {
    if (remaining <= lens[i] || i === lens.length - 1) {
      const t = lens[i] ? Math.min(1, remaining / lens[i]) : 0;
      const a = points[i], b = points[i + 1];
      const mx = a.x + (b.x - a.x) * t;
      const my = a.y + (b.y - a.y) * t;
      if (Math.abs(b.y - a.y) < Math.abs(b.x - a.x)) {
        // Below the line: multiplicities sit above a horizontal end segment
        // (see multiplicityAnchor), so the two never collide.
        return { x: mx, y: my + 16, anchor: "middle" };
      }
      // Multiplicities sit to the right of a vertical end segment, so with
      // multiplicities the label goes to the left of the line.
      if (hasMult) return { x: mx - 9, y: my + 4, anchor: "end" };
      return { x: mx + 9, y: my + 4, anchor: "start" };
    }
    remaining -= lens[i];
  }
  return { x: points[0].x, y: points[0].y, anchor: "middle" };
}

// Mirror of `multiplicity_anchor` in the domain (texts.rs): next to the end
// point, above a horizontal end segment, right of a vertical one, past the
// arrowhead. The SVG export uses the same rule.
function multiplicityAnchor(points, text, atStart, selfLoop) {
  const t = String(text ?? "").trim();
  if (!t || points.length < 2) return null;
  const p0 = atStart ? points[0] : points[points.length - 1];
  const p1 = atStart ? points[1] : points[points.length - 2];
  const len = dist(p0, p1);
  if (!len) return null;
  const dx = (p1.x - p0.x) / len, dy = (p1.y - p0.y) / len;
  const w = [...String(text ?? "")].length * 11 * 0.56;
  const horizontal = Math.abs(dx) >= Math.abs(dy);
  const wanted = horizontal ? 18 + w / 2 : 20;
  const along = Math.min(wanted, Math.max(len - 4, len / 2));
  // Where the route goes after the end segment: a turn toward the text's side
  // too close to it would run the own line through the text.
  const next = points.length > 2 ? points[atStart ? 2 : points.length - 3] : null;
  if (horizontal) {
    const below = next && next.y < p1.y - 0.5 && len < along + w / 2 + 2;
    return { x: p0.x + dx * along, y: p0.y + dy * along + (below ? 14 : -6) };
  }
  let side = selfLoop && atStart ? -1 : 1;
  if (!selfLoop && len < 30 && next && next.x > p1.x + 0.5) side = -1;
  return { x: p0.x + side * (w / 2 + 6), y: p0.y + dy * along + 4 };
}

function trimEnd(points, amount) {
  const pts = points.map((p) => ({ ...p }));
  let remaining = amount;
  while (pts.length >= 2 && remaining > 0) {
    const a = pts[pts.length - 2], b = pts[pts.length - 1];
    const l = dist(a, b);
    if (l <= remaining) {
      pts.pop();
      remaining -= l;
    } else {
      const t = (l - remaining) / l;
      pts[pts.length - 1] = { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t };
      remaining = 0;
    }
  }
  return pts;
}

function trimStart(points, amount) {
  if (!amount) return points;
  const pts = points.map((p) => ({ ...p }));
  let remaining = amount;
  while (pts.length >= 2 && remaining > 0) {
    const a = pts[0], b = pts[1];
    const l = dist(a, b);
    if (l <= remaining) {
      pts.shift();
      remaining -= l;
    } else {
      const t = remaining / l;
      pts[0] = { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t };
      remaining = 0;
    }
  }
  return pts;
}

function sub(a, b) { return { x: a.x - b.x, y: a.y - b.y }; }
function norm(v) { const l = Math.hypot(v.x, v.y) || 1; return { x: v.x / l, y: v.y / l }; }
function dist(a, b) { return Math.hypot(b.x - a.x, b.y - a.y); }

function openArrow(tip, angle, len, half, sw) {
  const a1 = angle + Math.PI - 0.48;
  const a2 = angle + Math.PI + 0.48;
  const p1 = { x: tip.x + Math.cos(a1) * len, y: tip.y + Math.sin(a1) * len };
  const p2 = { x: tip.x + Math.cos(a2) * len, y: tip.y + Math.sin(a2) * len };
  const style = sw ? ` style="stroke-width:${sw}"` : "";
  return `<path class="edge-line" d="M ${r(p1.x)} ${r(p1.y)} L ${r(tip.x)} ${r(tip.y)} L ${r(p2.x)} ${r(p2.y)}"${style}/>`;
}

function filledArrow(tip, angle, len, half) {
  const back = { x: tip.x - Math.cos(angle) * len, y: tip.y - Math.sin(angle) * len };
  const nx = -Math.sin(angle), ny = Math.cos(angle);
  const p1 = { x: back.x + nx * half, y: back.y + ny * half };
  const p2 = { x: back.x - nx * half, y: back.y - ny * half };
  return `<polygon class="edge-arrow-fill" points="${r(tip.x)},${r(tip.y)} ${r(p1.x)},${r(p1.y)} ${r(p2.x)},${r(p2.y)}" fill="var(--c-edge)" stroke="none"/>`;
}

function hollowTriangle(tip, angle, len, half, sw = 1.6) {
  const back = { x: tip.x - Math.cos(angle) * len, y: tip.y - Math.sin(angle) * len };
  const nx = -Math.sin(angle), ny = Math.cos(angle);
  const p1 = { x: back.x + nx * half, y: back.y + ny * half };
  const p2 = { x: back.x - nx * half, y: back.y - ny * half };
  return `<polygon points="${r(tip.x)},${r(tip.y)} ${r(p1.x)},${r(p1.y)} ${r(p2.x)},${r(p2.y)}" fill="var(--c-surface)" stroke="var(--c-edge)" stroke-width="${sw}" stroke-linejoin="round" vector-effect="non-scaling-stroke"/>`;
}

function diamondMarker(point, angle, len, half, filled, sw = 1.6) {
  const nx = -Math.sin(angle), ny = Math.cos(angle);
  const mid = { x: point.x + Math.cos(angle) * (len / 2), y: point.y + Math.sin(angle) * (len / 2) };
  const tip = { x: point.x + Math.cos(angle) * len, y: point.y + Math.sin(angle) * len };
  const p1 = { x: mid.x + nx * half, y: mid.y + ny * half };
  const p2 = { x: mid.x - nx * half, y: mid.y - ny * half };
  return `<polygon points="${r(point.x)},${r(point.y)} ${r(p1.x)},${r(p1.y)} ${r(tip.x)},${r(tip.y)} ${r(p2.x)},${r(p2.y)}" fill="${filled ? "var(--c-edge)" : "var(--c-surface)"}" stroke="var(--c-edge)" stroke-width="${sw}" stroke-linejoin="round" vector-effect="non-scaling-stroke"/>`;
}
