// SVG rendering of UML elements and relationships.
// Pure presentation: every function receives domain-shaped data and returns
// SVG markup strings in world coordinates.

import { escapeHtml as esc } from "./icons.js";
import { relationshipPoints, anchorPoint as shapeAnchor } from "./geometry.js";
import { encode, richContent, textWidth, truncateWidth, wrapLines } from "./metrics.js";
import { familyOf, userPaint } from "./theme.js";
import {
  elementStyle, relationshipStyle, DASHES, NN_LAYER_KINDS, shapeOf, shapeRadius, shapePolygon, cornerRadius,
  cuboidDepth, numberProp,
} from "./style.js";
import { NN_FIGURES, prop, figureArea, tensorLook, sheetsOf, tokenCells, neuronsOf, matrixOf } from "./nn.js";
import { pictureOf } from "./images.js";


export const BACK_LAYER_KINDS = new Set([
  "architecture_boundary",
  "system_boundary",
  "partition",
  "fragment",
  "timing_lifeline",
  "graph_group",
  "state_region",
  "nn_group",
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
  const ink = relationshipStyle(rel).textColor || color;
  const vars = [];
  if (color) vars.push(`--c-edge:${color}`, `--c-edge-soft:${color}`);
  if (ink) vars.push(`--c-ink:${ink}`);
  return vars.length ? ` style="${vars.join(";")}"` : "";
}

// Opening tag of an element group: its family colours, or the user's colour.
function nodeGroup(el) {
  const color = safeColor(el.color);
  const own = elementStyleAttrs(el);
  const paint = [color ? userPaint(color) : "", ...own.vars].filter(Boolean).join(";");
  const style = paint ? ` style="${paint}"` : "";
  const classes = own.classes.map((name) => ` ${name}`).join("");
  return `<g class="uml-node k-${familyOf(el, isAbstractElement(el))}${classes}" data-el-id="${esc(el.id)}"${style}>`;
}

// Classes and custom properties of the style keys (see the rules in styles.css).
function elementStyleAttrs(el) {
  const st = elementStyle(el);
  const classes = [];
  const vars = [];
  const add = (name, ...values) => {
    if (name) classes.push(name);
    vars.push(...values);
  };
  if (st.fill) add("has-fill", `--st-fill:${st.fill}`);
  if (st.fillOpacity !== null) add(st.fill ? "" : "has-fill-op", `--st-fill-op:${st.fillOpacity}`);
  if (st.stroke) add("has-stroke", `--st-stroke:${st.stroke}`);
  if (st.strokeWidth !== null) add("has-sw", `--st-sw:${st.strokeWidth}`);
  if (st.strokeStyle) add("has-dash", `--st-dash:${DASHES[st.strokeStyle]}`);
  if (st.textColor) add("has-text", `--st-text:${st.textColor}`);
  // A shadow would show through a body that is not painted.
  if (st.shadow === "none" || st.fill === "none") add("no-shadow");
  else if (st.shadow === "strong") add("strong-shadow");
  return { classes, vars };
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
  const shape = shapeOf(el);
  let inner = "";
  if (kind.startsWith("nn_") || kind === "image") return `${nodeGroup(el)}${nnMarkup(el, ctx.diagram)}</g>`;
  // A shape chosen for another shapeable kind replaces its own outline.
  if (shape && kind !== "graph_node") return `${nodeGroup(el)}${shapedMarkup(el, shape)}</g>`;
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
    else if (el.kind === "nn_group") inner = nnGroupMarkup(el);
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
  return `<text x="${r(x)}" y="${r(y)}" text-anchor="${anchor}" font-size="${size}" font-weight="${weight}"${style}${it}${dec}>${richContent(content, size)}</text>`;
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
  const type = trimmed ? `<tspan style="fill:${MUTED}">${richContent(trimmed, size)}</tspan>` : "";
  return `<text x="${r(x)}" y="${r(y)}" font-size="${size}" font-weight="450" xml:space="preserve">${mark}${richContent(body + gap, size, Boolean(type))}${type}</text>`;
}

function plainLine(x, y, size, text) {
  return `<text x="${r(x)}" y="${r(y)}" font-size="${size}" font-weight="450">${richContent(text, size)}</text>`;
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
  return `class="uml-shape st-body st-line" style="fill:${SOFT};stroke:${LINE_K};stroke-opacity:var(--k-line-op);stroke-width:${width}"`;
}

function detail() {
  return `class="uml-shape st-detail" style="fill:none;stroke:${LINE_K};stroke-opacity:var(--k-line-op);stroke-width:1.2"`;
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
  let top = `M ${r(x)} ${r(y + rx)} Q ${r(x)} ${r(y)} ${r(x + rx)} ${r(y)} H ${r(x + w - rx)} Q ${r(x + w)} ${r(y)} ${r(x + w)} ${r(y + rx)} V ${r(y + height)} H ${r(x)} Z`;
  if (elementStyle(el).radius !== null) {
    // A chosen radius needs true arcs, and may be larger than the header.
    const inset = height < rx ? rx - Math.sqrt(rx * rx - (rx - height) * (rx - height)) : 0;
    const side = Math.min(rx, height);
    top = `M ${r(x + inset)} ${r(y + side)} A ${r(rx)} ${r(rx)} 0 0 1 ${r(x + rx)} ${r(y)} H ${r(x + w - rx)} A ${r(rx)} ${r(rx)} 0 0 1 ${r(x + w - inset)} ${r(y + side)} V ${r(y + height)} H ${r(x + inset)} Z`;
  }
  return `<path d="${top}" style="fill:${SOFT}"/>`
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
  const rx = cornerRadius(el, Math.min(12, h / 2));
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
  out += `<path class="uml-shape st-body st-line" d="${d}" fill="var(--c-note)" stroke="var(--c-note-border)" stroke-width="1.3"/>`;
  out += `<path d="M ${r(x + w - fold)} ${r(y)} V ${r(y + fold)} H ${r(x + w)}" class="st-detail" fill="none" stroke="var(--c-note-border)" stroke-width="1.2" vector-effect="non-scaling-stroke"/>`;
  // A note with a body shows all of it (the height grows); otherwise the name, 4 lines at most.
  out += textLines(noteLines(el, w), x + 11, y + 21, 16.5, { size: 12, anchor: "start", fill: "var(--st-text, var(--c-note-ink))" });
  return out;
}

const PACKAGE_ATTR = { font: 11, lineH: 14.5 };

function packageMarkup(el, isProfile) {
  const { x, y, width: w, height: h } = el;
  const tabW = Math.min(w * 0.46, 118);
  const tabH = 17;
  const edge = `stroke-width="1.3" vector-effect="non-scaling-stroke"`;
  let out = shadow(x, y + tabH, w, h - tabH, 10);
  out += `<path d="M ${r(x)} ${r(y + 8)} V ${r(y + tabH - 6)} Q ${r(x)} ${r(y)} ${r(x + 8)} ${r(y)} H ${r(x + tabW - 8)} Q ${r(x + tabW)} ${r(y)} ${r(x + tabW + 5)} ${r(y + 7)} L ${r(x + tabW + 8)} ${r(y + tabH)} H ${r(x)} Z" class="uml-shape st-line" style="fill:${SOFT};stroke:${EDGE_K}" ${edge}/>`;
  out += `<path class="uml-shape st-body st-line" d="M ${r(x)} ${r(y + tabH)} H ${r(x + w)} V ${r(y + h - 12)} Q ${r(x + w)} ${r(y + h)} ${r(x + w - 12)} ${r(y + h)} H ${r(x + 12)} Q ${r(x)} ${r(y + h)} ${r(x)} ${r(y + h - 12)} Z" style="fill:${SURFACE};stroke:${EDGE_K}" ${edge}/>`;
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
  const rx = cornerRadius(el, Math.min(12, h / 2));
  let out = cardBox(el, rx) + headerMarkup(el, Math.min(30, h), rx);
  const ix = x + w - 30;
  const iy = y + 4;
  const icon = `class="st-detail" style="fill:${SURFACE};stroke:${LINE_K};stroke-width:1.3" vector-effect="non-scaling-stroke"`;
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
  out += `<circle class="st-body st-line" cx="${r(cx)}" cy="${r(cy)}" r="${r(rad)}" style="fill:${SOFT};stroke:${LINE_K}" stroke-width="2"${dash} vector-effect="non-scaling-stroke"/>`;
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
  out += `<path d="M ${r(x + w - fold)} ${r(y)} V ${r(y + fold)} H ${r(x + w)}" class="st-detail" fill="none" style="stroke:${EDGE_K}" stroke-width="1.3" vector-effect="non-scaling-stroke"/>`;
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
  const face = `class="uml-shape st-line" style="fill:${SOFT};stroke:${EDGE_K}" stroke-width="1.3" stroke-linejoin="round"`;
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
  return `<g class="st-line" fill="none" style="stroke:${stroke}" stroke-width="${width}" stroke-linecap="round" stroke-linejoin="round" vector-effect="non-scaling-stroke">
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
function areaMarkup(el, { rx = cornerRadius(el, 14), opacity = 0.45, fill = 0.04, dash = "", size = 14.5, top = 24, pitch = 18.5 }) {
  const { x, y, width: w, height: h } = el;
  let out = box(x, y, w, h, rx, `class="uml-shape st-body st-line" style="fill:${LINE_K};fill-opacity:${fill};stroke:${LINE_K};stroke-opacity:${opacity}" stroke-width="1.3"${dash}`);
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
  const rx = cornerRadius(el, Math.min(18, h / 2));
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
  const rx = cornerRadius(el, 8);
  return shadow(x, y, w, h, rx) + box(x, y, w, h, rx, symbol(1.4))
    + centredName(el, x + w / 2, y + h / 2, w - 20, 12.5, 2, 16);
}

function interactionUseMarkup(el) {
  const { x, y, width: w, height: h } = el;
  let out = cardBox(el, cornerRadius(el, 8));
  out += `<path d="M ${r(x)} ${r(y)} H ${r(x + 34)} V ${r(y + 19)} H ${r(x + 9)} L ${r(x)} ${r(y + 20)} Z" ${symbol(1.2)}/>`;
  out += txt(x + 17, y + 13.5, "ref", { size: 10.5, weight: 700 });
  return out + centredName(el, x + w / 2, y + h / 2 - 2.5, w - 22, 12.5, 2, 16);
}

function initialNodeMarkup(el) {
  const { x, y, width: w, height: h } = el;
  const rad = Math.max(4, Math.min(w, h) / 2 - 3);
  return `<circle class="uml-shape st-body st-line" cx="${r(x + w / 2)}" cy="${r(y + h / 2)}" r="${r(rad)}" style="fill:${INK};stroke:${INK}" stroke-width="1.5"/>`;
}

function ringMarkup(cx, cy, radius, width) {
  return `<circle class="st-body st-line" cx="${r(cx)}" cy="${r(cy)}" r="${r(radius)}" style="fill:${SURFACE};stroke:${INK}" stroke-width="${width}" vector-effect="non-scaling-stroke"/>`;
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
  return box(x, y, w, Math.max(h, 8), Math.min(6, h / 2), `class="st-body" style="fill:${INK}"`);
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
  const rx = cornerRadius(el, Math.min(composite ? 18 : 16, h / 2));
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
  const rx = cornerRadius(el, Math.min(14, h / 2));
  // A user colour tints the title, mixed with the ink so it reads in both themes.
  const titleInk = elementStyle(el).textColor || (color ? `color-mix(in srgb, ${color} 70%, var(--c-ink))` : INK);
  let out = box(x, y, w, h, cornerRadius(el, 14), `class="uml-shape st-body st-line" style="fill:none;stroke:${LINE_K};stroke-opacity:0.55" stroke-width="1.3" stroke-dasharray="6 5"`);
  if (horizontal) {
    // horizontal swimlane: the lane title sits in a band on the left edge
    const label = String(el.name ?? "").trim();
    const bandW = 30;
    out += `<path d="M ${r(x)} ${r(y + rx)} Q ${r(x)} ${r(y)} ${r(x + rx)} ${r(y)} H ${r(x + bandW)} V ${r(y + h)} H ${r(x + rx)} Q ${r(x)} ${r(y + h)} ${r(x)} ${r(y + h - rx)} Z" class="st-detail" style="fill:${SOFT};fill-opacity:0.6;stroke:${EDGE_K}" stroke-width="1.2" vector-effect="non-scaling-stroke"/>`;
    if (label) {
      out += `<text transform="translate(${r(x + 20)}, ${r(y + h / 2)}) rotate(-90)" text-anchor="middle" font-size="12.5" font-weight="700" style="fill:${titleInk}">${richContent(truncateWidth(label, h - 16, 12.5, true), 12.5)}</text>`;
    }
    return out;
  }
  const label = wrapLines(el.name, Math.min(w - 48, 380), 12.5, 1, true)[0] || "";
  if (label) {
    const tw = Math.min(w - 24, Math.max(64, textWidth(label, 12.5, true) + 24));
    out += `<path d="M ${r(x + 12)} ${r(y + 10)} H ${r(x + 12 + tw - 10)} L ${r(x + 12 + tw)} ${r(y + 20)} V ${r(y + 38)} H ${r(x + 12)} Z" class="st-detail" style="fill:${SOFT};fill-opacity:0.6;stroke:${EDGE_K}" stroke-width="1.2" vector-effect="non-scaling-stroke"/>`;
    out += txt(x + 23, y + 28, label, { size: 12.5, weight: 700, anchor: "start", fill: titleInk });
  }
  return out;
}

function fragmentMarkup(el) {
  const { x, y, width: w, height: h } = el;
  const op = String((el.props && el.props.operator) || "alt").toUpperCase();
  const tabW = Math.max(46, textWidth(op, 11, true) + 20);
  let out = box(x, y, w, h, cornerRadius(el, 10), `class="uml-shape st-body st-line" style="fill:${SURFACE};fill-opacity:0.55;stroke:${LINE_K};stroke-opacity:var(--k-line-op)" stroke-width="1.3"${dashAttr(el)}`);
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
  const head = cornerRadius(el, 10);
  let out = shadow(x, y, w, hh, head) + box(x, y, w, hh, head, `class="shape-card shape-head"`);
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
  let out = box(x, y, w, h, cornerRadius(el, 13), `class="uml-shape st-body st-line" style="fill:${SOFT};fill-opacity:0.5;stroke:${EDGE_K}" stroke-width="1.3"`);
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
  const rx = cornerRadius(el, Math.min(10, h / 2));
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
  let out = box(x, y, w, h, cornerRadius(el, 8), `class="uml-shape st-body st-line" style="fill:none;stroke:${BORDER}" stroke-width="1.1" stroke-dasharray="6 5"`);
  const name = String(el.name ?? "").trim();
  if (name) out += txt(x + 10, y + 15, truncateWidth(`region: ${name}`, w - 16, 10.5, true), { size: 10.5, weight: 600, anchor: "start", fill: MUTED });
  return out;
}

function activationMarkup(el) {
  const { x, y, width: w, height: h } = el;
  return box(x, y, Math.max(w, 10), h, cornerRadius(el, 2), symbol(1.3));
}

// Box of DAG nodes, inputs/outputs and DFD external entities.
function flatBoxMarkup(el, stereotype, fallback) {
  const { x, y, width: w, height: h } = el;
  const rx = cornerRadius(el, fallback);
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
    {
      const rx = cornerRadius(el, 10);
      out += shadow(x, y, w, h, rx) + box(x, y, w, h, rx, paint) + box(x + 4, y + 4, w - 8, h - 8, Math.max(0, rx - 3), line);
    }
      break;
    case "ai_tool":
      out += shadow(x, y, w, h, cornerRadius(el, 2)) + box(x, y, w, h, cornerRadius(el, 2), paint);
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
    case "ai_memory": {
      const rx = cornerRadius(el, 8);
      out += shadow(x, y + 8, w - 8, h - 8, rx);
      out += box(x + 8, y, w - 8, h - 8, rx, paint) + box(x, y + 8, w - 8, h - 8, rx, paint);
      cx -= 4;
      cy += 4;
      break;
    }
    default: {
      // Hatched barrier band on the left.
      const band = 14;
      out += shadow(x, y, w, h, cornerRadius(el, 2)) + box(x, y, w, h, cornerRadius(el, 2), paint);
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
  let out = box(x + 22, y, w - 22, h, 0, `class="st-body" style="fill:${SOFT}"`);
  out += `<path d="M ${r(x + w)} ${r(y)} H ${r(x + 22)} V ${r(y + h)} H ${r(x + w)}" class="uml-shape st-line" style="fill:none;stroke:${LINE_K};stroke-opacity:var(--k-line-op)" stroke-width="1.6"/>`;
  return out + centredName(el, x + (w + 22) / 2, y + h / 2 - 0.5, w - 40, 12.5, 2, 15.8);
}

// --- shape library (mirrored by svg.rs) -------------------------------------

// Shapes with a narrow text width, and the ones a graph node keeps it for.
const WIDE_SHAPES = new Set(["box", "rounded", "pill", "cylinder", "octagon", "cuboid"]);
const GRAPH_NARROW_SHAPES = new Set(["box", "rounded", "pill"]);

function pointsPath(points) {
  return points.map(([px, py], i) => `${i ? "L" : "M"} ${r(px)} ${r(py)}`).join(" ") + " Z";
}

// Width available to the text of `shape` in a box `width` wide.
function shapeTextWidth(shape, width) {
  return WIDE_SHAPES.has(shape) ? width - 20 : width * 0.68;
}

// Centre and width of the name inside `shape`: the front face of a cuboid,
// else the box. Mirrors `text_blocks`.
function shapeText(el, shape) {
  const { x, y, width: w, height: h } = el;
  const d = shape === "cuboid" ? cuboidDepth(el) : 0;
  const front = w - d;
  let width = shapeTextWidth(shape, front);
  if (el.kind === "graph_node" && GRAPH_NARROW_SHAPES.has(shape)) width = front * 0.68;
  else if (el.kind === "action" && shape === "rounded") width = w - 26;
  return { cx: x + front / 2, cy: y + d + (h - d) / 2, width };
}

// Cuboid: silhouette, lit top, shaded right face, then the edges.
function cuboidMarkup(x, y, w, h, d, width = 1.5, dash = "") {
  const silhouette = pointsPath([[x, y + d], [x + d, y], [x + w, y], [x + w, y + h - d], [x + w - d, y + h], [x, y + h]]);
  let out = pathShadow(silhouette);
  out += `<path class="uml-shape st-body" d="${silhouette}" style="fill:${SOFT}"/>`;
  out += `<path class="cube-top" d="${pointsPath([[x, y + d], [x + d, y], [x + w, y], [x + w - d, y + d]])}"/>`;
  out += `<path class="cube-side" d="${pointsPath([[x + w - d, y + d], [x + w, y], [x + w, y + h - d], [x + w - d, y + h]])}"/>`;
  const edges = `M ${r(x)} ${r(y + d)} H ${r(x + w - d)} L ${r(x + w)} ${r(y)} M ${r(x + w - d)} ${r(y + d)} V ${r(y + h)}`;
  out += `<path class="uml-shape st-line" d="${silhouette} ${edges}" style="fill:none;stroke:${LINE_K};stroke-opacity:var(--k-line-op);stroke-width:${width}" stroke-linejoin="round"${dash}/>`;
  return out;
}

// Outline, body and shadow of an element drawn with a library shape.
function shapeBody(el, shape, width = 1.5) {
  const { x, y, width: w, height: h } = el;
  const cx = x + w / 2, cy = y + h / 2;
  const paint = `${symbol(width)} stroke-linejoin="round"${dashAttr(el)}`;
  const points = shapePolygon(el, shape);
  if (points) {
    const corners = points.map(([px, py]) => `${r(px)},${r(py)}`).join(" ");
    return pathShadow(pointsPath(points)) + `<polygon points="${corners}" ${paint}/>`;
  }
  if (shape === "ellipse" || shape === "circle") {
    return ellipseShadow(cx, cy, w / 2, h / 2) + `<ellipse cx="${r(cx)}" cy="${r(cy)}" rx="${r(w / 2)}" ry="${r(h / 2)}" ${paint}/>`;
  }
  if (shape === "cuboid") return cuboidMarkup(x, y, w, h, cuboidDepth(el), width, dashAttr(el));
  if (shape === "cylinder") {
    const ry = Math.min(12, h / 8);
    const d = `M ${r(x)} ${r(y + ry)} A ${r(w / 2)} ${r(ry)} 0 0 1 ${r(x + w)} ${r(y + ry)} V ${r(y + h - ry)} A ${r(w / 2)} ${r(ry)} 0 0 1 ${r(x)} ${r(y + h - ry)} Z`;
    return pathShadow(d) + `<path d="${d}" ${paint}/>`
      + `<path d="M ${r(x)} ${r(y + ry)} A ${r(w / 2)} ${r(ry)} 0 0 0 ${r(x + w)} ${r(y + ry)}" ${detail()}/>`;
  }
  if (shape === "octagon") {
    const c = Math.min(16, h / 4, w / 4);
    const d = pointsPath([[x + c, y], [x + w - c, y], [x + w, y + c], [x + w, y + h - c], [x + w - c, y + h],
      [x + c, y + h], [x, y + h - c], [x, y + c]]);
    return pathShadow(d) + `<path d="${d}" ${paint}/>`;
  }
  const rx = shapeRadius(el, shape);
  return shadow(x, y, w, h, rx) + box(x, y, w, h, rx, paint);
}

function graphNodeMarkup(el) {
  const shape = shapeOf(el);
  const text = shapeText(el, shape);
  return shapeBody(el, shape) + centredName(el, text.cx, text.cy - 0.5, text.width, 12.5, 3, 15.8);
}

// A DAG node, object node or action with a chosen shape: its keyword and name.
function shapedMarkup(el, shape) {
  const text = shapeText(el, shape);
  let stereo = (el.stereotype || "").trim();
  if (el.kind === "dag_input") stereo = "input";
  else if (el.kind === "dag_output") stereo = "output";
  else if (el.kind.startsWith("dag_")) stereo = "";
  const action = el.kind === "action";
  const lines = nameLines(el, text.width, 12.5, action ? 3 : 2);
  let base = text.cy + 4.5 - (Math.max(lines.length, 1) - 1) * 7.9;
  let out = shapeBody(el, shape, 1.4);
  if (stereo) {
    base += 6;
    out += keyword(text.cx, base - 14.5, 9.5, stereo);
  }
  return out + textLines(lines, text.cx, base, 15.8, { size: 12.5, weight: action ? 600 : 700 });
}

// --- neural architecture -----------------------------------------------------

function nnMarkup(el, diagram) {
  if (NN_FIGURES.has(el.kind)) return nnFigureMarkup(el, diagram);
  if (el.kind === "nn_op") return nnOpMarkup(el);
  if (NN_LAYER_KINDS.has(el.kind) || el.kind === "nn_data" || el.kind === "nn_loss") return nnBoxMarkup(el);
  return cardMarkup(el, { kind: "class" });
}

// A layer: name, params and dims centred in its shape.
function nnBoxMarkup(el) {
  const shape = shapeOf(el);
  const text = shapeText(el, shape);
  const vertical = prop(el, "text_orientation") === "vertical";
  let width = text.width;
  if (vertical) {
    // The text runs along the height.
    const long = el.height - (shape === "cuboid" ? cuboidDepth(el, el.height, el.width) : 0);
    width = shapeTextWidth(shape, long);
  }
  const name = wrapLines(el.name, width, 13, 2, true);
  // `params` holds up to 4 lines separated by ` | `.
  const extras = prop(el, "params").split(" | ").map((line) => line.trim()).filter(Boolean).slice(0, 4)
    .map((line) => [truncateWidth(line, width, 11), 11]);
  if (prop(el, "dims")) extras.push([truncateWidth(prop(el, "dims"), width, 10.5), 10.5]);
  const own = (el.stereotype || "").trim();
  const height = name.length * 16 + extras.length * 14 + (own ? 14 : 0);
  let first = text.cy - height / 2 + 12;
  let label = "";
  if (own) {
    label += keyword(text.cx, first - 1, 10.5, truncateWidth(own, width - 16, 10.5));
    first += 14;
  }
  label += textLines(name, text.cx, first, 16, { size: 13, weight: 700 });
  let baseline = name.length ? first + (name.length - 1) * 16 + 14.5 : first;
  for (const [line, size] of extras) {
    label += txt(text.cx, baseline, line, { size, fill: MUTED });
    baseline += 14;
  }
  if (vertical) label = `<g transform="rotate(-90 ${r(text.cx)} ${r(text.cy)})">${label}</g>`;
  return shapeBody(el, shape) + label + stateBadge(el, el.x + el.width - 11, el.y + 11);
}

// `state`: a snowflake for frozen weights, a dot for trainable ones.
function stateBadge(el, cx, cy) {
  const state = prop(el, "state");
  if (state === "trainable") return `<circle cx="${r(cx)}" cy="${r(cy)}" r="3.2" style="fill:${MUTED}"/>`;
  if (state !== "frozen") return "";
  const ray = (angle) => {
    const dx = 5 * Math.cos(angle), dy = 5 * Math.sin(angle);
    return `M ${r(cx - dx)} ${r(cy - dy)} L ${r(cx + dx)} ${r(cy + dy)}`;
  };
  return `<path class="nn-frozen" d="${[Math.PI / 2, Math.PI / 6, -Math.PI / 6].map(ray).join(" ")}" style="fill:none;stroke:${MUTED}" stroke-width="1.4" stroke-linecap="round"/>`;
}

function nnOpMarkup(el) {
  const { x, y, width: w, height: h } = el;
  const cx = x + w / 2, cy = y + h / 2;
  let out = shapeBody(el, "circle");
  if (el.name && el.name.trim()) {
    return out + txt(cx, cy + 4.3, truncateWidth(el.name.trim(), w - 6, 12, true), { size: 12, weight: 700 });
  }
  const op = prop(el, "op") || "add";
  const a = Math.min(w, h) * 0.24;
  const stroke = (d) => `<path d="${d}" fill="none" style="stroke:var(--st-text, var(--c-ink))" stroke-width="1.8" stroke-linecap="round"/>`;
  if (op === "concat") return out + txt(cx, cy + 5.5, "C", { size: 16, weight: 700 });
  if (op === "mean") return out + txt(cx, cy + 4.5, "μ", { size: 17, weight: 600 });
  if (op === "sample") return out + txt(cx, cy + 5.5, "~", { size: 19, weight: 600 });
  if (op === "dot") return out + `<circle cx="${r(cx)}" cy="${r(cy)}" r="${r(a * 0.3)}" style="fill:var(--st-text, var(--c-ink))"/>`;
  if (op === "subtract") return out + stroke(`M ${r(cx - a)} ${r(cy)} H ${r(cx + a)}`);
  const circle = (radius) => `<circle cx="${r(cx)}" cy="${r(cy)}" r="${r(radius)}" fill="none" style="stroke:var(--st-text, var(--c-ink))" stroke-width="1.8"/>`;
  if (op === "wave") {
    return out + stroke(`M ${r(cx - a * 1.2)} ${r(cy)} C ${r(cx - a * 0.7)} ${r(cy - a * 1.3)} ${r(cx - a * 0.5)} ${r(cy - a * 1.3)} ${r(cx)} ${r(cy)} S ${r(cx + a * 0.7)} ${r(cy + a * 1.3)} ${r(cx + a * 1.2)} ${r(cy)}`);
  }
  if (op === "split") return out + stroke(`M ${r(cx - a)} ${r(cy)} H ${r(cx)} L ${r(cx + a)} ${r(cy - a * 0.8)} M ${r(cx)} ${r(cy)} L ${r(cx + a)} ${r(cy + a * 0.8)}`);
  if (op === "hadamard") return out + circle(a) + `<circle cx="${r(cx)}" cy="${r(cy)}" r="${r(a * 0.22)}" style="fill:var(--st-text, var(--c-ink))"/>`;
  if (op === "sigmoid") return out + txt(cx, cy + 4.5, "σ", { size: 17, weight: 600 });
  if (op === "softmax") return out + txt(cx, cy + 5.5, "S", { size: 16, weight: 700 });
  if (op === "max") return out + txt(cx, cy + 5.5, "M", { size: 16, weight: 700 });
  // Any other text of up to 3 characters is drawn as it is.
  if (op !== "add" && op !== "multiply" && [...op].length <= 3) return out + txt(cx, cy + 5, op, { size: 15, weight: 600 });
  if (op === "multiply") {
    const k = a * 0.75;
    return out + stroke(`M ${r(cx - k)} ${r(cy - k)} L ${r(cx + k)} ${r(cy + k)} M ${r(cx + k)} ${r(cy - k)} L ${r(cx - k)} ${r(cy + k)}`);
  }
  return out + stroke(`M ${r(cx - a)} ${r(cy)} H ${r(cx + a)} M ${r(cx)} ${r(cy - a)} V ${r(cy + a)}`);
}

// Feature map, token sequence or neuron layer with its caption below.
function nnFigureMarkup(el, diagram) {
  const area = figureArea(el);
  // The gaps between neurons, cells and caption lines also select the element.
  let out = `<rect x="${r(el.x)}" y="${r(el.y)}" width="${r(el.width)}" height="${r(el.height)}" style="fill:transparent;stroke:none"/>`;
  if (el.kind === "nn_tensor") out += tensorMarkup(el, area) + tensorPicture(el, area, diagram);
  else if (el.kind === "nn_tokens") out += tokensMarkup(el, area);
  else if (el.kind === "nn_matrix") out += matrixMarkup(el, area);
  else if (el.kind === "image") out += imageMarkup(el, area, diagram);
  else out += neuronsMarkup(el, area);
  if (el.kind === "nn_tensor" || el.kind === "nn_tokens") out += stateBadge(el, el.x + el.width - 11, el.y + 11);
  const { name, dims } = area.caption;
  const top = area.y + area.h;
  const cx = el.x + el.width / 2;
  out += textLines(name, cx, top + 16, 15.6, { size: 12.5, weight: 700 });
  if (dims) out += txt(cx, top + (name.length ? 16 + 15.6 * name.length - 1 : 15), dims, { size: 11, fill: MUTED });
  return out;
}

function matrixMarkup(el, area) {
  const { grid, cells } = matrixOf(el, area);
  const rect = (x, y, w, h, attrs) => `<rect x="${r(x)}" y="${r(y)}" width="${r(w)}" height="${r(h)}" ${attrs}/>`;
  let out = shadow(grid.x, grid.y, grid.w, grid.h, 0) + rect(grid.x, grid.y, grid.w, grid.h, `class="uml-shape st-body" style="fill:${SOFT}"`);
  for (const cell of cells) {
    if (cell.level) out += rect(cell.x, cell.y, cell.size, cell.size, `style="fill:${LINE_K};fill-opacity:${r(cell.level)}"`);
  }
  let lines = "";
  for (const cell of cells) lines += `M ${r(cell.x)} ${r(cell.y)} h ${r(cell.size)} v ${r(cell.size)} h ${r(-cell.size)} Z `;
  out += `<path class="st-detail" d="${lines}" style="fill:none;stroke:${LINE_K};stroke-opacity:var(--k-line-op)" stroke-width="0.6"/>`;
  return out + rect(grid.x, grid.y, grid.w, grid.h, `class="uml-shape st-line" style="fill:none;stroke:${LINE_K};stroke-opacity:var(--k-line-op)" stroke-width="1.4"${dashAttr(el)}`);
}

// --- pictures ----------------------------------------------------------------

const FIT = { contain: "xMidYMid meet", cover: "xMidYMid slice", stretch: "none" };

// The picture inside `frame`, clipped to it.
function pictureMarkup(el, uri, frame, radius) {
  const opacity = numberProp(el, "opacity");
  const alt = prop(el, "alt");
  const id = `pic-${el.id.replace(/[^A-Za-z0-9_-]/g, "_")}`;
  const box = `x="${r(frame.x)}" y="${r(frame.y)}" width="${r(frame.w)}" height="${r(frame.h)}"`;
  return `<clipPath id="${id}"><rect ${box} rx="${r(radius)}"/></clipPath>`
    + `<image ${box} href="${esc(uri)}" preserveAspectRatio="${FIT[prop(el, "fit")] || FIT.contain}" clip-path="url(#${id})"`
    + `${opacity !== null && opacity >= 0 && opacity <= 1 ? ` opacity="${r(opacity)}"` : ""}>${alt ? `<title>${esc(alt)}</title>` : ""}</image>`;
}

// The picture on the front face of a feature map.
function tensorPicture(el, area, diagram) {
  const uri = pictureOf(el, diagram);
  const look = tensorLook(el);
  if (!uri || look === "flat") return "";
  let front = sheetsOf(el, area).sheets[0];
  if (look === "volume") {
    const d = cuboidDepth(el, area.w, area.h);
    front = { x: area.x, y: area.y + d, w: area.w - d, h: area.h - d };
  }
  return pictureMarkup(el, uri, front, look === "volume" ? 0 : 2)
    + `<rect x="${r(front.x)}" y="${r(front.y)}" width="${r(front.w)}" height="${r(front.h)}" rx="${look === "volume" ? 0 : 2}" style="fill:none;stroke:${LINE_K};stroke-opacity:var(--k-line-op)" stroke-width="1.2"/>`;
}

// A picture element: no border and no shadow unless a style key asks for them.
function imageMarkup(el, area, diagram) {
  const style = elementStyle(el);
  const radius = cornerRadius({ ...el, height: area.h }, 0);
  const box = `x="${r(area.x)}" y="${r(area.y)}" width="${r(area.w)}" height="${r(area.h)}" rx="${r(radius)}"`;
  const uri = pictureOf(el, diagram);
  if (!uri) {
    const cx = area.x + area.w / 2, cy = area.y + area.h / 2;
    return `<rect ${box} class="uml-shape st-body st-line" style="fill:${SOFT};stroke:${LINE_K}" stroke-width="1.3" stroke-dasharray="6 4"/>`
      + `<path class="picture-missing" d="M ${r(cx - 16)} ${r(cy - 12)} h 32 v 24 h -32 Z M ${r(cx - 16)} ${r(cy + 7)} l 9 -9 l 8 8 l 5 -5 l 10 10" fill="none" style="stroke:${MUTED}" stroke-width="1.5" stroke-linejoin="round"/>`
      + `<circle cx="${r(cx + 7)}" cy="${r(cy - 5)}" r="2.5" style="fill:${MUTED}"/>`;
  }
  let out = "";
  const shadowed = style.shadow === "soft" || style.shadow === "strong";
  if (shadowed) out += shadow(area.x, area.y, area.w, area.h, radius);
  // The classes take `fill` and `stroke` from the style keys.
  if (style.fill && style.fill !== "none") out += `<rect ${box} class="uml-shape st-body" style="fill:${style.fill}"/>`;
  out += pictureMarkup(el, uri, area, radius);
  if (style.stroke && style.stroke !== "none") out += `<rect ${box} class="uml-shape st-line" style="fill:none;stroke:${style.stroke}" stroke-width="1.5"${dashAttr(el)}/>`;
  return out;
}

// The stair outline of stacked sheets.
function sheetsPath({ n, s, sheets }) {
  const front = sheets[0];
  const back = sheets[n - 1];
  const points = [[front.x, front.y]];
  for (let i = 1; i < n; i += 1) points.push([sheets[i].x, sheets[i - 1].y], [sheets[i].x, sheets[i].y]);
  points.push([back.x + back.w, back.y], [back.x + back.w, back.y + back.h]);
  for (let i = n - 2; i >= 0; i -= 1) points.push([sheets[i].x + sheets[i].w, sheets[i + 1].y + sheets[i + 1].h], [sheets[i].x + sheets[i].w, sheets[i].y + sheets[i].h]);
  points.push([front.x, front.y + front.h]);
  return s > 0 ? pointsPath(points) : pointsPath([[front.x, front.y], [front.x + front.w, front.y], [front.x + front.w, front.y + front.h], [front.x, front.y + front.h]]);
}

function tensorMarkup(el, area) {
  const look = tensorLook(el);
  if (look === "volume") {
    return cuboidMarkup(area.x, area.y, area.w, area.h, cuboidDepth(el, area.w, area.h), 1.4, dashAttr(el));
  }
  const paint = `${symbol(1.4)}${dashAttr(el)}`;
  if (look === "flat") {
    const rx = cornerRadius(el, 3);
    return shadow(area.x, area.y, area.w, area.h, rx) + box(area.x, area.y, area.w, area.h, rx, paint);
  }
  const stack = sheetsOf(el, area);
  let out = pathShadow(sheetsPath(stack));
  for (let i = stack.n - 1; i >= 0; i -= 1) {
    const sheet = stack.sheets[i];
    out += box(sheet.x, sheet.y, sheet.w, sheet.h, 2, paint);
  }
  return out;
}

function tokensMarkup(el, area) {
  let out = "";
  for (const cell of tokenCells(el, area)) {
    out += shadow(cell.x, cell.y, cell.w, cell.h, 3) + box(cell.x, cell.y, cell.w, cell.h, 3, `${symbol(1.4)}${dashAttr(el)}`);
    if (cell.text) out += txt(cell.x + cell.w / 2, cell.y + cell.h / 2 + 4, truncateWidth(cell.text, cell.w - 4, 11), { size: 11 });
  }
  return out;
}

function neuronsMarkup(el, area) {
  const { slots, capsule, horizontal } = neuronsOf(el, area);
  let out = box(capsule.x, capsule.y, capsule.w, capsule.h, capsule.rx,
    `class="uml-shape st-body st-line" style="fill:none;stroke:${EDGE_K}" stroke-width="1.3"${dashAttr(el)}`);
  for (const slot of slots) {
    if (slot.dots) {
      const gap = slot.r * 0.6;
      for (let k = -1; k <= 1; k += 1) {
        out += `<circle cx="${r(slot.x + (horizontal ? k * gap : 0))}" cy="${r(slot.y + (horizontal ? 0 : k * gap))}" r="${r(Math.max(1.5, slot.r * 0.18))}" style="fill:${MUTED}"/>`;
      }
      continue;
    }
    out += `<circle cx="${r(slot.x)}" cy="${r(slot.y)}" r="${r(slot.r)}" ${symbol(1.4).replace(" st-body", "")}/>`;
  }
  return out;
}

// A stage or repeated block, with the repeat count in a pill.
function nnGroupMarkup(el) {
  const { x, y, width: w } = el;
  const repeat = prop(el, "repeat");
  let out = areaMarkup({ ...el, name: "" }, { opacity: 0.55 });
  let room = w - 32;
  let badge = x + w - 11;
  if (repeat) {
    const single = /^\p{Alphabetic}$/u.test(repeat) || Number.isFinite(Number(repeat));
    const label = single ? `×${repeat}` : repeat;
    const pill = Math.min(Math.max(30, textWidth(label, 12, true) + 16), Math.max(0, w - 20));
    const px = x + w - pill - 10;
    out += box(px, y + 8, pill, 20, 10, `class="st-detail" style="fill:${SURFACE};stroke:${LINE_K};stroke-opacity:var(--k-line-op)" stroke-width="1.2"`);
    out += txt(px + pill / 2, y + 22, label, { size: 12, weight: 700 });
    room -= pill + 8;
    badge = px - 12;
  }
  if (prop(el, "state")) {
    out += stateBadge(el, badge, y + (repeat ? 18 : 11));
    room -= 16;
  }
  out += textLines(wrapLines(el.name, Math.min(room, 420), 13.5, 2, true), x + 16, y + 23, 17, { size: 13.5, weight: 700, anchor: "start" });
  return out;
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
    case "nn_data":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><rect ${s} x="3" y="7" width="18" height="10" rx="5"/></svg>`;
    case "nn_tensor":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><path ${s} d="M4 9l5-5h11v11l-5 5H4zM4 9h11v11M15 9l5-5"/></svg>`;
    case "nn_tokens":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><rect ${s} x="2.5" y="8.5" width="5" height="7" rx="1"/><rect ${s} x="9.5" y="8.5" width="5" height="7" rx="1"/><rect ${s} x="16.5" y="8.5" width="5" height="7" rx="1"/></svg>`;
    case "nn_neurons":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><rect ${s} x="7" y="2.5" width="10" height="19" rx="5"/><g fill="currentColor"><circle cx="12" cy="7" r="1.8"/><circle cx="12" cy="12" r="1.8"/><circle cx="12" cy="17" r="1.8"/></g></svg>`;
    case "nn_conv":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><rect ${s} x="3" y="6" width="18" height="12" rx="3"/><path ${s} d="M7 9h6v6H7zM10 9v6M7 12h6"/></svg>`;
    case "nn_pool":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><path ${s} d="M4 4l16 5v6L4 20z"/></svg>`;
    case "nn_upsample":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><path ${s} d="M4 9l16-5v16L4 15z"/></svg>`;
    case "nn_linear":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><rect ${s} x="3" y="6" width="18" height="12" rx="3"/><path ${s} d="M7 15l10-6"/></svg>`;
    case "nn_attention":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><rect ${s} x="3" y="5" width="18" height="14" rx="3"/><path ${s} d="M7 9l10 6M17 9L7 15M7 9h10"/></svg>`;
    case "nn_recurrent":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><rect ${s} x="3" y="8" width="14" height="11" rx="3"/><path ${s} d="M17 13.5h4V4H10v3.5M8 5.5l2 2 2-2"/></svg>`;
    case "nn_norm":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><rect ${s} x="3" y="7" width="18" height="10" rx="3"/><path ${s} d="M7 14c2.5 0 2.5-4 5-4s2.5 4 5 4"/></svg>`;
    case "nn_activation":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><rect ${s} x="3" y="5" width="18" height="14" rx="3"/><path ${s} d="M7 15h5l5-7"/></svg>`;
    case "nn_embedding":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><rect ${s} x="3" y="5" width="18" height="14" rx="3"/><path ${s} d="M7 9h10M7 12h10M7 15h10M10 9v6"/></svg>`;
    case "nn_module":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><rect ${s} x="3" y="5" width="18" height="14" rx="3"/><rect ${s} x="7" y="9" width="10" height="6" rx="1.5"/></svg>`;
    case "nn_op":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><circle ${s} cx="12" cy="12" r="8"/><path ${s} d="M12 8v8M8 12h8"/></svg>`;
    case "nn_loss":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><path ${s} d="M7 5h10l5 7-5 7H7l-5-7z"/></svg>`;
    case "nn_matrix":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><rect ${s} x="4" y="4" width="16" height="16"/><path ${s} d="M4 9.3h16M4 14.6h16M9.3 4v16M14.6 4v16"/></svg>`;
    case "image":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><rect ${s} x="3" y="5" width="18" height="14" rx="2"/><path ${s} d="M3 16l5-5 5 5 3-3 5 5"/><circle ${s} cx="16" cy="9" r="1.5"/></svg>`;
    case "nn_group":
      return `<svg width="22" height="22" viewBox="0 0 24 24"><rect ${s} x="3" y="4" width="18" height="16" rx="4" stroke-dasharray="3 2.5"/><path ${s} d="M13 8h5"/></svg>`;
    default:
      return `<svg width="22" height="22" viewBox="0 0 24 24"><rect ${s} x="4" y="4" width="16" height="16" rx="3"/></svg>`;
  }
}

// Small picture of a library shape, for the shape picker.
export function shapeGlyph(shape) {
  const el = { x: 3, y: 5, width: 18, height: 14, props: { points: "0,0.15 0.5,0 1,0.4 0.75,1 0.15,0.85" }, kind: "graph_node" };
  const s = 'fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round"';
  const points = shapePolygon(el, shape);
  let body;
  if (points) body = `<path ${s} d="${pointsPath(points)}"/>`;
  else if (shape === "ellipse" || shape === "circle") body = `<ellipse ${s} cx="12" cy="12" rx="${shape === "circle" ? 7.5 : 9.5}" ry="${shape === "circle" ? 7.5 : 6}"/>`;
  else if (shape === "cylinder") body = `<path ${s} d="M5 7a7 2.5 0 0 1 14 0v10a7 2.5 0 0 1-14 0zM5 7a7 2.5 0 0 0 14 0"/>`;
  else if (shape === "octagon") body = `<path ${s} d="M7 5h10l4 4v6l-4 4H7l-4-4V9z"/>`;
  else if (shape === "cuboid") body = `<path ${s} d="M3 9l4-4h14v10l-4 4H3zM3 9h14v10M17 9l4-4"/>`;
  else body = `<rect ${s} x="3" y="6" width="18" height="12" rx="${shape === "pill" ? 6 : shape === "rounded" ? 3.5 : 0.5}"/>`;
  return `<svg width="22" height="22" viewBox="0 0 24 24" aria-hidden="true">${body}</svg>`;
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
    case "nn_flow":
      extra = `<path d="M24 4l5 4-5 4z" fill="currentColor"/>`;
      break;
    case "nn_dense":
      line = `<path d="M5 3L29 3M5 3L29 13M5 13L29 3M5 13L29 13" ${s} stroke-width="1"/>`;
      extra = `<g fill="currentColor"><circle cx="5" cy="3" r="2"/><circle cx="5" cy="13" r="2"/><circle cx="29" cy="3" r="2"/><circle cx="29" cy="13" r="2"/></g>`;
      break;
    case "nn_skip":
      line = `<path d="M3 12V4H29V11" ${s} stroke-dasharray="4 3"/>`;
      extra = `<path d="M25.5 9l3.5 5 3.5-5z" fill="currentColor"/>`;
      break;
    case "nn_condition":
      extra = `<path d="M24 4l5 4-5 4" ${s}/>`;
      break;
    case "nn_shared":
      line = `<line x1="3" y1="8" x2="29" y2="8" ${s} stroke-dasharray="1 3"/>`;
      break;
    case "nn_gradient":
      line = `<line x1="3" y1="8" x2="29" y2="8" ${s} stroke-dasharray="4 3"/>`;
      extra = `<path d="M24 4l5 4-5 4" ${s}/>`;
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
  nn_flow: { end: "filled" },
  nn_skip: { end: "filled", dash: true },
  nn_condition: { end: "open" },
  nn_dense: { end: "filled" },
  nn_shared: { dash: true, pattern: "2 4" },
  nn_gradient: { end: "open", dash: true },
};

// Lengths of each end marker at scale 1: what the line is shortened by and
// what stays straight under it.
const MARKERS = {
  open: { trim: 10, length: 12 },
  filled: { trim: 10, length: 12 },
  triangle: { trim: 13, length: 14 },
  diamond: { trim: 17, length: 16 },
  diamond_filled: { trim: 17, length: 16 },
  circle: { trim: 8, length: 8 },
  bar: { trim: 0, length: 9 },
};

// Markers and dash of a relationship: those of its kind, or the style keys.
function relLook(rel, fallback) {
  const own = relationshipStyle(rel);
  const base = REL_STYLE[rel.kind] || fallback;
  const marker = (name) => (name ? name.replace("diamond-hollow", "diamond").replace("diamond-filled", "diamond_filled") : "none");
  let dash = base.dash ? base.pattern || "7 5" : null;
  if (own.strokeStyle) dash = own.strokeStyle === "solid" ? null : DASHES[own.strokeStyle];
  return { ...own, start: own.arrowStart || marker(base.start), end: own.arrowEnd || marker(base.end), dash };
}

// The marker `name` with its point at `tip`, for a line arriving at `angle`.
function markerMarkup(name, tip, angle, ms, sw) {
  if (name === "open") return openArrow(tip, angle, 12 * ms, 6.8 * ms, sw);
  if (name === "filled") return filledArrow(tip, angle, 12 * ms, 5.6 * ms);
  if (name === "triangle") return hollowTriangle(tip, angle, 14 * ms, 7.2 * ms, sw);
  if (name === "diamond" || name === "diamond_filled") {
    return diamondMarker(tip, angle + Math.PI, 16 * ms, 6 * ms, name === "diamond_filled", sw);
  }
  const back = (by) => ({ x: tip.x - Math.cos(angle) * by, y: tip.y - Math.sin(angle) * by });
  if (name === "circle") {
    const c = back(4 * ms);
    return `<circle cx="${r(c.x)}" cy="${r(c.y)}" r="${r(4 * ms)}" fill="var(--c-surface)" stroke="var(--c-edge)" stroke-width="${sw}" vector-effect="non-scaling-stroke"/>`;
  }
  if (name === "bar") {
    const c = back(5 * ms);
    const nx = -Math.sin(angle) * 6 * ms, ny = Math.cos(angle) * 6 * ms;
    return `<path class="edge-line" d="M ${r(c.x + nx)} ${r(c.y + ny)} L ${r(c.x - nx)} ${r(c.y - ny)}" style="stroke-width:${sw}"/>`;
  }
  return "";
}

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
  const look = relLook(rel, { end: "open" });
  if (isDense(diagram, rel)) return denseMarkup(rel, diagram, from, to, look, cls, selected, label, ctx);
  const { self, points } = edgeGeometry(rel, from, to, diagram, ctx);
  const spec = lineWeightSpec(diagram, rel);
  const sw = (look.strokeWidth ?? spec.stroke) + (selected ? 0.8 : 0);
  const ms = spec.scale;
  const startName = self ? "none" : look.start;
  const endName = look.end;

  // Trim line ends for markers
  const startTrim = (MARKERS[startName]?.trim || 0) * ms;
  const endTrim = (MARKERS[endName]?.trim || 0) * ms;
  let linePoints = points.map((p) => ({ ...p }));
  if (startTrim) linePoints = trimStart(linePoints, startTrim);
  if (endTrim) linePoints = trimEnd(linePoints, endTrim);
  // Marker lengths as in the SVG export.
  const startMarker = (MARKERS[startName]?.length || 0) * ms;
  const endMarker = (MARKERS[endName]?.length || 0) * ms;
  const rest = (marker, trim) => (marker ? Math.max(marker - trim, 0.1) : 0);
  const radius = look.radius ?? BEND_RADIUS;

  let out = `<g class="${cls}" data-rel-id="${esc(rel.id)}"${edgeColorStyle(rel, diagram)}>`;
  out += `<path class="edge-line${look.dash ? " is-dashed" : ""}" d="${pathFrom(linePoints, rest(startMarker, startTrim), rest(endMarker, endTrim), radius)}"${look.dash ? ` stroke-dasharray="${look.dash}"` : ""} style="stroke-width:${sw}"/>`;
  out += `<path class="edge-halo" d="${pathFrom(points, startMarker, endMarker, radius)}"/>`;
  if (rel.kind === "nn_gradient" && String(rel.props?.stop ?? "").trim() === "true") out += stopMarks(points, sw);

  // markers at target and start
  const angleTo = (a, b) => Math.atan2(b.y - a.y, b.x - a.x);
  out += markerMarkup(endName, points[points.length - 1], angleTo(points[points.length - 2], points[points.length - 1]), ms, sw);
  if (startName !== "none") out += markerMarkup(startName, points[0], angleTo(points[1], points[0]), ms, sw);

  if (!ctx.skipLabels) out += edgeLabelLayer(rel, from, to, label, selected, diagram, ctx);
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
  return edgeLabelLayer(rel, from, to, label, selected, diagram, ctx);
}

// A fully connected relationship between two neuron layers is drawn as one
// line from every circle to every circle.
export function isDense(diagram, rel) {
  if (rel.kind !== "nn_dense" || rel.from === rel.to) return false;
  return [rel.from, rel.to].every((id) => elementById(diagram, id)?.kind === "nn_neurons");
}

function denseMarkup(rel, diagram, from, to, look, cls, selected, label, ctx) {
  const circles = (el) => neuronsOf(el).slots.filter((slot) => !slot.dots);
  const targets = circles(to);
  const d = circles(from)
    .flatMap((a) => targets.map((b) => `M ${r(a.x)} ${r(a.y)} L ${r(b.x)} ${r(b.y)}`))
    .join(" ");
  const sw = (look.strokeWidth ?? 0.8) + (selected ? 0.4 : 0);
  const dash = look.dash ? ` stroke-dasharray="${look.dash}"` : "";
  let out = `<g class="${cls}" data-rel-id="${esc(rel.id)}"${edgeColorStyle(rel, diagram)}>`;
  out += `<path class="edge-line" d="${d}"${dash} style="stroke-width:${sw};stroke-opacity:${selected ? 0.8 : 0.4}"/>`;
  out += `<path class="edge-halo" d="${d}" style="stroke-width:5"/>`;
  if (!ctx.skipLabels) out += edgeLabelLayer(rel, from, to, label, selected, diagram, ctx);
  return `${out}</g>`;
}

// Stopped gradient: two short slanted bars at the middle of the longest segment.
function stopMarks(points, sw) {
  let best = 1;
  for (let i = 2; i < points.length; i += 1) {
    if (dist(points[i - 1], points[i]) > dist(points[best - 1], points[best])) best = i;
  }
  const a = points[best - 1], b = points[best];
  const u = norm(sub(b, a));
  const n = { x: -u.y, y: u.x };
  const mid = { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
  const bar = (at) => {
    const cx = mid.x + u.x * at, cy = mid.y + u.y * at;
    return `M ${r(cx + n.x * 6 + u.x * 2.5)} ${r(cy + n.y * 6 + u.y * 2.5)} L ${r(cx - n.x * 6 - u.x * 2.5)} ${r(cy - n.y * 6 - u.y * 2.5)}`;
  };
  return `<path class="edge-line" d="${bar(-3)} ${bar(3)}" style="stroke-width:${sw}"/>`;
}

function edgeLabelLayer(rel, from, to, label, selected, diagram, ctx = {}) {
  const { self, labelPos, multStart, multEnd } = edgeGeometry(rel, from, to, diagram, ctx);
  const sm = (rel.sourceMultiplicity ?? "").trim();
  const tm = (rel.targetMultiplicity ?? "").trim();
  const hasMult = !self && (sm || tm);
  if (!label && !hasMult) return "";
  let out = `<g class="uml-edge edge-labels${selected ? " is-selected" : ""}" data-label-rel="${esc(rel.id)}"${edgeColorStyle(rel, diagram)}>`;
  if (label) {
    out += `<text class="edge-label" x="${r(labelPos.x)}" y="${r(labelPos.y)}" text-anchor="${labelPos.anchor}">${richContent(label, 12)}</text>`;
  }
  if (!self) {
    if (sm && multStart) out += `<text class="edge-mult" x="${r(multStart.x)}" y="${r(multStart.y)}" text-anchor="middle">${richContent(sm, 11)}</text>`;
    if (tm && multEnd) out += `<text class="edge-mult" x="${r(multEnd.x)}" y="${r(multEnd.y)}" text-anchor="middle">${richContent(tm, 11)}</text>`;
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
  const look = relationshipStyle(rel);
  let dash = rel.kind === "message_reply" ? "7 5" : null;
  if (look.strokeStyle) dash = look.strokeStyle === "solid" ? null : DASHES[look.strokeStyle];
  const dashAttribute = dash ? ` stroke-dasharray="${dash}"` : "";
  const weight = lineWeightSpec(diagram, rel);
  const spec = look.strokeWidth === null ? weight : { ...weight, stroke: look.strokeWidth };
  const lineStyle = ` style="stroke-width:${spec.stroke}"`;
  let line = "", extra = "", labelX, labelY, anchor = "middle";
  if (self) {
    const w = 46, h = 26;
    const path = `M ${r(x1)} ${r(y - 4)} H ${r(x1 + w)} V ${r(y - 4 + h)} H ${r(x1 + 6)}`;
    line = `<path class="edge-line" d="${path}"${dashAttribute}${lineStyle}/><path class="edge-halo" d="${path}"/>`;
    const tip = { x: x1 + 6, y: y - 4 + h };
    extra = arrowFor(rel.kind, tip, Math.PI, spec, look.arrowEnd);
    if (look.arrowStart) extra += markerMarkup(look.arrowStart, { x: x1, y: y - 4 }, Math.PI, spec.scale, spec.stroke);
    if (rel.kind === "message_destroy") extra += destroyMark(tip);
    labelX = x1 + w + 8; labelY = y + h - 1; anchor = "start";
  } else {
    const rightward = x2 > x1;
    const tip = { x: x2, y };
    const lineStart = { x: x1, y };
    line = `<line class="edge-line" x1="${r(lineStart.x)}" y1="${r(y)}" x2="${r(tip.x)}" y2="${r(y)}"${dashAttribute}${lineStyle}/>
      <line class="edge-halo" x1="${r(lineStart.x)}" y1="${r(y)}" x2="${r(tip.x)}" y2="${r(y)}"/>`;
    extra = arrowFor(rel.kind, tip, rightward ? 0 : Math.PI, spec, look.arrowEnd);
    if (look.arrowStart) extra += markerMarkup(look.arrowStart, lineStart, rightward ? Math.PI : 0, spec.scale, spec.stroke);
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
    const guardSpan = guardText ? `<tspan class="edge-guard">${richContent(guardText, 12, true)}</tspan> ` : "";
    labelOut += `<text class="edge-label" x="${r(labelX)}" y="${r(labelY)}" text-anchor="${anchor}">${guardSpan}${richContent(label, 12)}</text>`;
  }
  if (labelsOnly) return labelOut;
  if (!ctx.skipLabels) out += labelOut;
  out += `</g>`;
  return out;
}

function arrowFor(kind, tip, angle, spec = { stroke: 1.6, scale: 1 }, own = null) {
  const { stroke: sw, scale: ms } = spec;
  if (own) return markerMarkup(own, tip, angle, ms, sw);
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
function pathFrom(points, start = 0, end = 0, bend = BEND_RADIUS) {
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
    const radius = Math.min(bend, room(dist(prev, cur), i === 1, start), room(dist(cur, next), i + 1 === last, end));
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
  const w = [...encode(text)].length * 11 * 0.56;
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
