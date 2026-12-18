// SVG rendering of UML elements and relationships.
// Pure presentation: every function receives domain-shaped data and returns
// SVG markup strings in world coordinates.

import { escapeHtml as esc } from "./icons.js";
import { relationshipPoints, wrapLines, truncateChars } from "./geometry.js";

const TAU = Math.PI * 2;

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

export function isBackElement(el) {
  return BACK_LAYER_KINDS.has(el.kind) || LIFELINE_KINDS.has(el.kind);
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

export function centerOf(el) {
  if (isLifeline(el)) {
    const h = lifelineHeaderHeight(el);
    return { x: el.x + el.width / 2, y: el.y + h / 2 };
  }
  return { x: el.x + el.width / 2, y: el.y + el.height / 2 };
}

function isEllipseLike(el) {
  return el.kind === "use_case";
}

export function anchorPoint(el, target) {
  const c = centerOf(el);
  const dx = target.x - c.x;
  const dy = target.y - c.y;
  if (Math.abs(dx) < 0.001 && Math.abs(dy) < 0.001) return { x: c.x, y: c.y };
  const hw = Math.max(1, el.width / 2);
  const hh = Math.max(1, el.height / 2);
  if (isLifeline(el)) {
    const h = lifelineHeaderHeight(el);
    const box = { x: el.x, y: el.y, w: el.width, h };
    return rectBoundary(c, box.w / 2, box.h / 2, dx, dy);
  }
  if (isEllipseLike(el)) {
    const t = 1 / Math.sqrt((dx * dx) / (hw * hw) + (dy * dy) / (hh * hh));
    return { x: c.x + dx * t, y: c.y + dy * t };
  }
  if (el.kind === "actor") {
    // aim at the torso region
    const boxY = el.y + 12;
    const boxH = Math.min(el.height, 72);
    const c2 = { x: el.x + hw, y: boxY + boxH / 2 };
    const dx2 = target.x - c2.x;
    const dy2 = target.y - c2.y;
    if (Math.abs(dx2) < 0.001 && Math.abs(dy2) < 0.001) return c2;
    return rectBoundary(c2, hw, boxH / 2, dx2, dy2);
  }
  if (["decision_node", "merge_node"].includes(el.kind)) {
    // diamond intersection
    const t = 1 / (Math.abs(dx) / hw + Math.abs(dy) / hh);
    return { x: c.x + dx * t, y: c.y + dy * t };
  }
  return rectBoundary(c, hw, hh, dx, dy);
}

function rectBoundary(c, hw, hh, dx, dy) {
  const sx = dx === 0 ? Infinity : hw / Math.abs(dx);
  const sy = dy === 0 ? Infinity : hh / Math.abs(dy);
  const t = Math.min(sx, sy);
  return { x: c.x + dx * t, y: c.y + dy * t };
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

// Element text is wrapped exactly as the SVG export wraps it (text.rs).
function wrapText(text, maxWidth, fontSize, maxLines = 3) {
  return wrapLines(text, maxWidth, fontSize, maxLines);
}

// Character budget of a compartment line (text.rs `per_char`).
function perChar(width, px) {
  return Math.max(Math.floor(width / px), 4);
}

function textBlock(lines, cx, y, { size = 12, weight = 500, cls = "", lineHeight = 1.3, anchor = "middle", italic = false, underline = false, fill = "" } = {}) {
  if (!lines.length) return "";
  const lh = size * lineHeight;
  const style = fill ? ` style="fill:${fill}"` : "";
  return lines
    .map((line, i) => {
      const yy = y + i * lh;
      const dec = underline ? ` text-decoration="underline"` : "";
      const it = italic ? ` font-style="italic"` : "";
      return `<text x="${r(cx)}" y="${r(yy)}" text-anchor="${anchor}" font-size="${size}" font-weight="${weight}" class="${cls}"${fill ? ` style="fill:${fill}"` : ""}${it}${dec}>${esc(line)}</text>`;
    })
    .join("");
}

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
  ["thin", { stroke: 1.0, scale: 0.85 }],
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
  return color ? ` style="--c-edge:${color};--c-ink:${color}"` : "";
}

function strokeStyle(el) {
  const c = safeColor(el.color);
  return c ? ` style="stroke:${c}"` : "";
}

function textAccentStyle(el) {
  const c = safeColor(el.color);
  return c ? ` style="fill:${c}"` : "";
}

// ---------------------------------------------------------------------------
// Element rendering
// ---------------------------------------------------------------------------

export function elementFrontMarkup(source, ctx = {}) {
  const el = withEffectiveColor(source, ctx);
  if (BACK_LAYER_KINDS.has(el.kind)) return "";
  if (isLifeline(el)) {
    return `<g class="uml-node" data-el-id="${esc(el.id)}">${lifelineHeaderMarkup(el, ctx)}</g>`;
  }
  const common = `data-el-id="${esc(el.id)}"`;
  const kind = el.kind;
  let inner = "";
  switch (kind) {
    case "note": inner = noteMarkup(el); break;
    case "package":
    case "profile": inner = packageMarkup(el, kind === "profile"); break;
    case "component": inner = componentMarkup(el); break;
    case "provided_interface":
    case "required_interface": inner = interfaceCircleMarkup(el, kind === "required_interface"); break;
    case "port": inner = portMarkup(el); break;
    case "artifact": inner = artifactMarkup(el); break;
    case "node":
    case "device":
    case "container":
    case "process":
    case "execution_environment": inner = nodeMarkup(el); break;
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
    case "merge_node": inner = diamondMarkup(el, true); break;
    case "fork_node":
    case "join_node": inner = barMarkup(el); break;
    case "partition": inner = ""; break;
    case "fragment": inner = ""; break;
    case "state": inner = stateMarkup(el, false); break;
    case "composite_state": inner = stateMarkup(el, true); break;
    case "initial_pseudo": inner = initialNodeMarkup(el); break;
    case "final_state": inner = finalNodeMarkup(el); break;
    case "choice_pseudo": inner = diamondMarkup(el, false); break;
    case "fork_bar":
    case "join_bar": inner = barMarkup(el); break;
    case "history_pseudo": inner = historyMarkup(el); break;
    case "timing_lifeline": inner = ""; break;
    case "timing_state": inner = timingStateMarkup(el); break;
    default: inner = cardMarkup(el, { kind: "class" });
  }
  return `<g class="uml-node" ${common}>${inner}</g>`;
}

export function elementBackMarkup(source, ctx = {}) {
  const el = withEffectiveColor(source, ctx);
  if (BACK_LAYER_KINDS.has(el.kind) && !isLifeline(el)) {
    let inner = "";
    if (el.kind === "system_boundary") inner = systemBoundaryMarkup(el);
    else if (el.kind === "architecture_boundary" || el.kind === "graph_group") inner = boundaryMarkup(el);
    else if (el.kind === "partition") inner = partitionMarkup(el);
    else if (el.kind === "fragment") inner = fragmentMarkup(el, ctx);
    else if (el.kind === "state_region") inner = stateRegionMarkup(el);
    else if (el.kind === "timing_lifeline") inner = timingLifelineMarkup(el);
    return `<g class="uml-node" data-el-id="${esc(el.id)}">${inner}</g>`;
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

// --- cards (class / interface / enum / object / stereotype / state ...) ----

function cardMarkup(el, { kind }) {
  const { x, y, width: w, height: h } = el;
  const rx = kind === "object" || kind === "class" ? 12 : 12;
  const color = safeColor(el.color);
  let stereotype = (el.stereotype || "").trim() || DEFAULT_STEREOTYPES[kind] || "";
  const isEnum = kind === "enum";
  const showComp = kind !== "enum" && kind !== "object" ? true : kind === "enum";
  const hasStereo = !!stereotype;
  const headerH = Math.min(h, hasStereo ? 46 : 36);
  const attrs = (el.attributes || []).map((s) => String(s).trim()).filter(Boolean);
  const methods = kind === "enum" ? [] : (el.methods || []).map((s) => String(s).trim()).filter(Boolean);
  let out = "";

  // card body
  out += `<rect class="shape-card" x="${r(x)}" y="${r(y)}" width="${r(w)}" height="${r(h)}" rx="${rx}"${strokeStyle(el)}/>`;
  // header tint
  const headerPath = `M ${r(x)} ${r(y + rx)} Q ${r(x)} ${r(y)} ${r(x + rx)} ${r(y)} H ${r(x + w - rx)} Q ${r(x + w)} ${r(y)} ${r(x + w)} ${r(y + rx)} V ${r(y + headerH)} H ${r(x)} Z`;
  if (color) {
    out += `<path d="${headerPath}" fill="${color}" fill-opacity="0.14"/>`;
  } else {
    out += `<path d="${headerPath}" class="shape-header-fill"/>`;
  }
  // header separator
  out += `<line class="shape-line" x1="${r(x)}" y1="${r(y + headerH)}" x2="${r(x + w)}" y2="${r(y + headerH)}"/>`;

  if (hasStereo) {
    out += textBlock([`«${stereotype}»`], x + w / 2, y + 15.5, {
      size: 10.5, weight: 600, italic: true, cls: "t-accent", fill: color || "",
    });
  }
  const name = String(el.name ?? "");
  const nameY = hasStereo ? y + 34 : y + 24;
  const nameLines = wrapText(name, w - 22, 13.5, 1);
  if (nameLines.length) {
    if (isAbstractElement(el)) {
      out += `<text x="${r(x + w / 2)}" y="${r(nameY)}" text-anchor="middle" font-size="13.5" font-weight="700" font-style="italic"${textAccentStyle(el)}>${esc(nameLines[0])}</text>`;
    } else {
      out += textBlock(nameLines, x + w / 2, nameY, {
        size: 13.5, weight: 700, underline: kind === "object", fill: color || "",
      });
    }
  }

  // compartments
  let cursor = y + headerH + 16;
  const bottomLimit = y + h - 6;
  const lineStep = 16.5;
  const technology = String((el.props && el.props.technology) || "").trim();
  if (technology) {
    out += textBlock([`[${technology}]`], x + w / 2, cursor, { size: 11, weight: 500, italic: true, cls: "t-muted" });
    cursor += lineStep;
  }
  if (attrs.length) {
    for (const attr of attrs) {
      if (cursor > bottomLimit) break;
      out += `<text x="${r(x + 13)}" y="${r(cursor)}" font-size="12" font-weight="450">${esc(truncate(attr, perChar(w - 24, 6.6)))}</text>`;
      cursor += lineStep;
    }
    if (methods.length && cursor + 2 < bottomLimit) {
      cursor += 1;
      out += `<line class="shape-line" x1="${r(x)}" y1="${r(cursor - 8)}" x2="${r(x + w)}" y2="${r(cursor - 8)}"/>`;
      cursor += 9;
      for (const method of methods) {
        if (cursor > bottomLimit) break;
        out += `<text x="${r(x + 13)}" y="${r(cursor)}" font-size="12" font-weight="450">${esc(truncate(method, perChar(w - 24, 6.6)))}</text>`;
        cursor += lineStep;
      }
    }
  } else if (methods.length) {
    for (const method of methods) {
      if (cursor > bottomLimit) break;
      out += `<text x="${r(x + 13)}" y="${r(cursor)}" font-size="12" font-weight="450">${esc(truncate(method, perChar(w - 24, 6.6)))}</text>`;
      cursor += lineStep;
    }
  }
  return out;
}

function truncate(text, maxChars) {
  return truncateChars(String(text ?? ""), maxChars);
}

// Text a note shows: its body, or its name when the body is empty.
export function noteText(el) {
  return String(el.text || "").trim() ? el.text : el.name;
}

// Wrapped note lines at width `w`. Mirrors the note rows of `text::text_blocks`.
export function noteLines(el, w) {
  const hasText = String(el.text || "").trim() !== "";
  return wrapText(noteText(el), w - NOTE_PAD_X, NOTE_FONT, hasText ? 10000 : 4);
}

// Width and height that show `text` in full. Mirrors `text::note_size`.
export function noteSize(text) {
  const lines = wrapText(text, NOTE_MAX_WIDTH - NOTE_PAD_X, NOTE_FONT, 10000);
  const longest = Math.max(0, ...lines.map((line) => [...line].length * NOTE_FONT * 0.56));
  const width = Math.min(NOTE_MAX_WIDTH, Math.max(NOTE_MIN_WIDTH, Math.ceil(longest + NOTE_PAD_X)));
  const count = Math.max(1, wrapText(text, width - NOTE_PAD_X, NOTE_FONT, 10000).length);
  return { width, height: Math.ceil(NOTE_PAD_Y + NOTE_LINE_H * count) };
}

function noteMarkup(el) {
  const { x, y, width: w, height: h } = el;
  const fold = Math.min(16, w / 4, h / 4);
  const d = `M ${r(x)} ${r(y)} H ${r(x + w - fold)} L ${r(x + w)} ${r(y + fold)} V ${r(y + h)} H ${r(x)} Z`;
  let out = `<path class="uml-shape" d="${d}" fill="var(--c-note)" stroke="var(--c-note-border)" stroke-width="1.4" filter="url(#el-shadow)"/>`;
  out += `<path d="M ${r(x + w - fold)} ${r(y)} V ${r(y + fold)} H ${r(x + w)}" fill="none" stroke="var(--c-note-border)" stroke-width="1.2" vector-effect="non-scaling-stroke"/>`;
  // A note with a body shows all of it (the height grows); otherwise the name, 4 lines at most.
  const lines = noteLines(el, w);
  out += textBlock(lines, x + 11, y + 21, { size: 12, weight: 500, cls: "t-note", anchor: "start", lineHeight: 1.375 });
  return out;
}

const PACKAGE_ATTR = { font: 11, lineH: 14.5 };

function packageMarkup(el, isProfile) {
  const { x, y, width: w, height: h } = el;
  const tabW = Math.min(w * 0.46, 118);
  const tabH = 17;
  let out = "";
  // tab
  out += `<path class="uml-shape" d="M ${r(x)} ${r(y + 8)} V ${r(y + tabH - 6)} Q ${r(x)} ${r(y)} ${r(x + 8)} ${r(y)} H ${r(x + tabW - 8)} Q ${r(x + tabW)} ${r(y)} ${r(x + tabW + 5)} ${r(y + 7)} L ${r(x + tabW + 8)} ${r(y + tabH)} H ${r(x)} Z" fill="var(--c-accent-soft)" stroke="var(--c-border)" stroke-width="1.5" vector-effect="non-scaling-stroke"${strokeStyle(el)}/>`;
  // body
  out += `<path class="uml-shape" d="M ${r(x)} ${r(y + tabH)} H ${r(x + w)} V ${r(y + h - 12)} Q ${r(x + w)} ${r(y + h)} ${r(x + w - 12)} ${r(y + h)} H ${r(x + 12)} Q ${r(x)} ${r(y + h)} ${r(x)} ${r(y + h - 12)} Z" fill="var(--c-surface)" stroke="var(--c-border)" stroke-width="1.5" vector-effect="non-scaling-stroke" filter="url(#el-shadow)"${strokeStyle(el)}/>`;
  const color = safeColor(el.color);
  const hasStereoS = isProfile || !!el.stereotype;
  const stereo = isProfile ? (el.stereotype || "profile") : el.stereotype;
  if (hasStereoS) {
    out += textBlock([`«${stereo}»`], x + w / 2, y + tabH + 19, {
      size: 10.5, weight: 600, italic: true, cls: "t-accent", fill: color || "",
    });
  }
  const nameY = y + tabH + (hasStereoS ? 38 : 30);
  const lines = wrapText(el.name, w - 24, 13.5, 2);
  out += textBlock(lines, x + w / 2, nameY, { size: 13.5, weight: 700, lineHeight: 1.28, fill: color || "" });
  // Attribute lines under the name (text.rs PACKAGE_ATTR_*, svg.rs package arm).
  const attrs = (el.attributes || []).map((s) => String(s).trim()).filter(Boolean);
  const maxChars = perChar(w - 24, PACKAGE_ATTR.font * 0.56);
  let baseline = nameY + (lines.length - 1) * 17.3 + 15;
  for (const attr of attrs) {
    if (baseline > y + h - 4) break;
    out += `<text x="${r(x + 12)}" y="${r(baseline)}" font-size="${PACKAGE_ATTR.font}" font-weight="450">${esc(truncate(attr, maxChars))}</text>`;
    baseline += PACKAGE_ATTR.lineH;
  }
  return out;
}

function componentMarkup(el) {
  const { x, y, width: w, height: h } = el;
  const color = safeColor(el.color);
  let out = `<rect class="shape-card" x="${r(x)}" y="${r(y)}" width="${r(w)}" height="${r(h)}" rx="12"${strokeStyle(el)}/>`;
  // top accent strip
  out += `<path d="M ${r(x)} ${r(y + 12)} Q ${r(x)} ${r(y)} ${r(x + 12)} ${r(y)} H ${r(x + w - 12)} Q ${r(x + w)} ${r(y)} ${r(x + w)} ${r(y + 12)} V ${r(y + 30)} H ${r(x)} Z" fill="${color || "var(--c-accent-soft)"}" fill-opacity="${color ? 0.16 : 1}"/>`;
  out += `<line class="shape-line" x1="${r(x)}" y1="${r(y + 30)}" x2="${r(x + w)}" y2="${r(y + 30)}"/>`;
  // component icon (top-right)
  const ix = x + w - 34;
  const iy = y + 8;
  out += `<g fill="var(--c-surface)" stroke="var(--c-accent)" stroke-width="1.5" vector-effect="non-scaling-stroke">
    <rect x="${r(ix)}" y="${r(iy)}" width="20" height="24" rx="2.5" fill="var(--c-surface)"/>
    <rect x="${r(ix - 6)}" y="${r(iy + 4)}" width="12" height="6" rx="1.5" fill="var(--c-accent-soft)"/>
    <rect x="${r(ix - 6)}" y="${r(iy + 14)}" width="12" height="6" rx="1.5" fill="var(--c-accent-soft)"/>
  </g>`;
  const stereo = (el.stereotype || "").trim();
  const attrs = (el.attributes || []).map((s) => String(s).trim()).filter(Boolean);
  if (attrs.length) return out + componentDetailsMarkup(el, color, stereo, attrs);
  const nameLines = wrapText(el.name, w - 54, 13.5, 2);
  const totalH = (nameLines.length - 1) * 17;
  const cy = y + 30 + (h - 30) / 2;
  let ty = cy - totalH / 2 + 4.5;
  if (stereo) {
    out += textBlock([`«${stereo}»`], x + (w - 24) / 2, ty - 12, { size: 10.5, weight: 600, italic: true, cls: "t-accent" });
    ty += 2;
  }
  out += textBlock(nameLines, x + (w - 24) / 2, ty, { size: 13.5, weight: 700, lineHeight: 1.27, fill: color || "" });
  return out;
}

// Component with a details compartment. Geometry mirrors
// text.rs `content_height` and svg.rs `render_component_details`.
const COMPONENT_DETAILS = { stereoOffset: 12, nameFirst: 19, nameLineH: 17, gap: 8, lineH: 15, font: 11.5 };

function componentDetailsMarkup(el, color, stereo, attrs) {
  const { x, y, width: w, height: h } = el;
  let out = "";
  let top = 30;
  if (stereo) {
    out += textBlock([`«${stereo}»`], x + w / 2, y + top + 14, { size: 10.5, weight: 600, italic: true, cls: "t-accent", fill: color || "" });
    top += COMPONENT_DETAILS.stereoOffset;
  }
  const nameLines = wrapText(el.name, w - 24, 13.5, 2);
  const first = y + top + COMPONENT_DETAILS.nameFirst;
  out += textBlock(nameLines, x + w / 2, first, { size: 13.5, weight: 700, lineHeight: COMPONENT_DETAILS.nameLineH / 13.5, fill: color || "" });
  const separator = first + (Math.max(nameLines.length, 1) - 1) * COMPONENT_DETAILS.nameLineH + COMPONENT_DETAILS.gap;
  out += `<line class="shape-line" x1="${r(x)}" y1="${r(separator)}" x2="${r(x + w)}" y2="${r(separator)}"/>`;
  const bottom = y + h - 6;
  const maxChars = perChar(w - 26, COMPONENT_DETAILS.font * 0.56);
  let baseline = separator + COMPONENT_DETAILS.lineH;
  for (const attr of attrs) {
    if (baseline > bottom) break;
    out += `<text x="${r(x + 13)}" y="${r(baseline)}" font-size="${COMPONENT_DETAILS.font}" font-weight="450">${esc(truncate(attr, maxChars))}</text>`;
    baseline += COMPONENT_DETAILS.lineH;
  }
  return out;
}

function interfaceCircleMarkup(el, required) {
  const { x, y, width: w, height: h } = el;
  const cx = x + w / 2;
  const rad = Math.min(18, w / 4, h / 4);
  const cy = y + Math.min(30, h * 0.36);
  const color = safeColor(el.color) || "var(--c-accent)";
  let out = "";
  if (required) {
    const a = 65 * Math.PI / 180;
    const ax = cx + rad * Math.cos(a);
    const ay = cy - rad * Math.sin(a);
    const bx = cx + rad * Math.cos(a);
    const by = cy + rad * Math.sin(a);
    out += `<path d="M ${r(ax)} ${r(ay)} A ${rad} ${rad} 0 1 0 ${r(bx)} ${r(by)}" fill="var(--c-surface)" stroke="${color}" stroke-width="2" vector-effect="non-scaling-stroke" filter="url(#el-shadow-soft)"/>`;
  } else {
    out += `<circle cx="${r(cx)}" cy="${r(cy)}" r="${r(rad)}" fill="var(--c-surface)" stroke="${color}" stroke-width="2" vector-effect="non-scaling-stroke" filter="url(#el-shadow-soft)"/>`;
  }
  // Label under the circle: same font, pitch and wrap as svg.rs (text.rs INTERFACE_LABEL_*).
  const labelLines = wrapText(el.name, w - 8, 12.5, 3);
  out += textBlock(labelLines, cx, cy + rad + 15, { size: 12.5, weight: 600, lineHeight: 15 / 12.5 });
  return out;
}

function portMarkup(el) {
  const { x, y, width: w, height: h } = el;
  const size = Math.min(24, w - 8, h - 20);
  const px = x + w / 2 - size / 2;
  const py = y + 7;
  let out = `<rect class="uml-shape" x="${r(px)}" y="${r(py)}" width="${r(size)}" height="${r(size)}" rx="4" fill="var(--c-accent-soft)" stroke="var(--c-accent)" stroke-width="1.7" filter="url(#el-shadow-soft)"${strokeStyle(el)}/>`;
  out += `<rect x="${r(px + size * 0.3)}" y="${r(py + size * 0.3)}" width="${r(size * 0.4)}" height="${r(size * 0.4)}" rx="1.5" fill="none" stroke="var(--c-accent)" stroke-width="1.3" vector-effect="non-scaling-stroke"/>`;
  const lines = wrapText(el.name, w - 4, 11, 2);
  out += textBlock(lines, x + w / 2, py + size + 15, { size: 11, weight: 600, lineHeight: 1.25 });
  return out;
}

function artifactMarkup(el) {
  const { x, y, width: w, height: h } = el;
  const fold = Math.min(16, w / 4, h / 4);
  const d = `M ${r(x)} ${r(y + 8)} Q ${r(x)} ${r(y)} ${r(x + 8)} ${r(y)} H ${r(x + w - fold)} L ${r(x + w)} ${r(y + fold)} V ${r(y + h - 8)} Q ${r(x + w)} ${r(y + h)} ${r(x + w - 8)} ${r(y + h)} H ${r(x + 8)} Q ${r(x)} ${r(y + h)} ${r(x)} ${r(y + h - 8)} Z`;
  let out = `<path class="uml-shape" d="${d}" fill="var(--c-surface)" stroke="var(--c-border)" stroke-width="1.5" filter="url(#el-shadow)"${strokeStyle(el)}/>`;
  out += `<path d="M ${r(x + w - fold)} ${r(y)} V ${r(y + fold)} H ${r(x + w)}" fill="none" stroke="var(--c-border)" stroke-width="1.2" vector-effect="non-scaling-stroke"/>`;
  const stereo = (el.stereotype || "artifact").trim();
  out += textBlock([`«${stereo}»`], x + w / 2, y + 21, { size: 10.5, weight: 600, italic: true, cls: "t-accent" });
  const lines = wrapText(el.name, w - 22, 13, 2);
  const cy = y + 22 + (h - 22) / 2;
  out += textBlock(lines, x + w / 2, cy + 4 - (lines.length - 1) * 8, { size: 13, weight: 700, lineHeight: 1.25, underline: false });
  return out;
}

function nodeMarkup(el) {
  const { x, y, width: w, height: h } = el;
  const d = Math.min(13, w / 6, h / 6);
  const color = safeColor(el.color);
  let out = "";
  // top face
  out += `<path class="uml-shape" d="M ${r(x)} ${r(y + d)} L ${r(x + d)} ${r(y)} H ${r(x + w)} L ${r(x + w - d)} ${r(y + d)} Z" fill="${color || "var(--c-accent-soft)"}" fill-opacity="${color ? 0.22 : 1}" stroke="var(--c-border)" stroke-width="1.5"${strokeStyle(el)}/>`;
  // side face
  out += `<path class="uml-shape" d="M ${r(x + w - d)} ${r(y + d)} L ${r(x + w)} ${r(y)} V ${r(y + h - d)} L ${r(x + w - d)} ${r(y + h)} Z" fill="var(--c-accent-soft)" stroke="var(--c-border)" stroke-width="1.5"${strokeStyle(el)}/>`;
  // front
  out += `<rect class="shape-card" x="${r(x)}" y="${r(y + d)}" width="${r(w - d)}" height="${r(h - d)}" rx="2"${strokeStyle(el)}/>`;
  const kind = el.kind;
  const stereo = (el.stereotype || "").trim() || (kind === "device" ? "device" : kind === "execution_environment" ? "executionEnvironment" : kind === "container" ? "container" : kind === "process" ? "process" : "");
  let ty = y + d + 18;
  if (stereo) {
    out += textBlock([`«${stereo}»`], x + (w - d) / 2, ty, { size: 10.5, weight: 600, italic: true, cls: "t-accent" });
    ty += 15;
  }
  const lines = wrapText(el.name, w - d - 22, 13.5, 2);
  const cy = y + d + (h - d) / 2 + (stereo ? 5 : 1);
  out += textBlock(lines, x + (w - d) / 2, cy - (lines.length - 1) * 8.5 + 4, { size: 13.5, weight: 700, lineHeight: 1.26, fill: color || "" });
  return out;
}

function actorMarkup(el) {
  const { x, y, width: w, height: h } = el;
  const cx = x + w / 2;
  const top = y + 6;
  const stroke = "var(--c-actor)";
  let out = `<g fill="none" stroke="${stroke}" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round" vector-effect="non-scaling-stroke" filter="url(#el-shadow-soft)">
    <circle cx="${r(cx)}" cy="${r(top + 11)}" r="10.5"/>
    <line x1="${r(cx)}" y1="${r(top + 21.5)}" x2="${r(cx)}" y2="${r(top + 48)}"/>
    <line x1="${r(cx - 18)}" y1="${r(top + 31)}" x2="${r(cx + 18)}" y2="${r(top + 31)}"/>
    <line x1="${r(cx)}" y1="${r(top + 48)}" x2="${r(cx - 14)}" y2="${r(top + 66)}"/>
    <line x1="${r(cx)}" y1="${r(top + 48)}" x2="${r(cx + 14)}" y2="${r(top + 66)}"/>
  </g>`;
  const lines = wrapText(el.name, w - 4, 12.5, 2);
  out += textBlock(lines, cx, y + 84, { size: 12.5, weight: 600, lineHeight: 1.25 });
  return out;
}

function useCaseMarkup(el) {
  const { x, y, width: w, height: h } = el;
  const cx = x + w / 2, cy = y + h / 2;
  const color = safeColor(el.color);
  let out = `<ellipse class="uml-shape" cx="${r(cx)}" cy="${r(cy)}" rx="${r(w / 2)}" ry="${r(h / 2)}" fill="var(--c-surface)" stroke="${color || "var(--c-accent)"}" stroke-width="1.6" filter="url(#el-shadow)"${color ? ` style="fill:${color}" fill-opacity="0.12"` : ""}/>`;
  const lines = wrapText(el.name, w * 0.72, 12.5, 3);
  out += textBlock(lines, cx, cy + 4.5 - (lines.length - 1) * 8.2, { size: 12.5, weight: 600, lineHeight: 1.3, fill: color || "" });
  return out;
}

function systemBoundaryMarkup(el) {
  const { x, y, width: w, height: h } = el;
  const color = safeColor(el.color);
  let out = `<rect class="uml-shape" x="${r(x)}" y="${r(y)}" width="${r(w)}" height="${r(h)}" rx="16" fill="${color || "var(--c-accent)"}" fill-opacity="0.055" stroke="${color || "var(--c-accent)"}" stroke-opacity="0.55" stroke-width="1.5" filter="url(#el-shadow-soft)"/>`;
  const lines = wrapText(el.name, Math.min(w - 32, 420), 15, 2);
  out += textBlock(lines, x + 16, y + 26, { size: 15, weight: 700, anchor: "start", lineHeight: 1.25, cls: "t-accent", fill: color || "" });
  // small corner glyph
  out += `<g transform="translate(${r(x + w - 26)}, ${r(y + 10)})" opacity="0.75" fill="none" stroke="${color || "var(--c-accent)"}" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <rect x="0" y="-2" width="12" height="9" rx="2"/>
    <rect x="-5" y="5" width="12" height="9" rx="2" fill="var(--c-surface)"/>
  </g>`;
  return out;
}

function actionMarkup(el, variant) {
  const { x, y, width: w, height: h } = el;
  const color = safeColor(el.color);
  const stroke = color || "var(--c-accent)";
  let shape = "";
  const p = 1;
  if (variant === "send_signal") {
    const d = `M ${r(x + 6)} ${r(y)} H ${r(x + w - 18)} L ${r(x + w)} ${r(y + h / 2)} L ${r(x + w - 18)} ${r(y + h)} H ${r(x + 6)} Q ${r(x)} ${r(y + h)} ${r(x)} ${r(y + h - 6)} V ${r(y + 6)} Q ${r(x)} ${r(y)} ${r(x + 6)} ${r(y)} Z`;
    shape = `<path class="uml-shape" d="${d}" fill="var(--c-surface)" stroke="${stroke}" stroke-width="1.6" filter="url(#el-shadow)"/>`;
  } else if (variant === "accept_event") {
    const d = `M ${r(x)} ${r(y)} H ${r(x + w)} V ${r(y + h)} H ${r(x)} L ${r(x + 16)} ${r(y + h / 2)} Z`;
    shape = `<path class="uml-shape" d="${d}" fill="var(--c-surface)" stroke="${stroke}" stroke-width="1.6" stroke-linejoin="round" filter="url(#el-shadow)"/>`;
  } else {
    shape = `<rect class="shape-card" x="${r(x)}" y="${r(y)}" width="${r(w)}" height="${r(h)}" rx="${Math.min(18, h / 2)}"${color ? ` style="stroke:${color}"` : ""}/>`;
  }
  const stereo = variant === "send_signal" ? (el.stereotype || "sendSignal") : variant === "accept_event" ? (el.stereotype || "acceptEvent") : (el.stereotype || "");
  let out = shape;
  const lines = wrapText(el.name, w - 26, 12.5, 3);
  const extra = stereo ? 12 : 0;
  const cy = y + h / 2 + 4.5 - ((lines.length - 1) * 8.2) / 2 - (stereo ? 4 : 0);
  if (stereo) {
    out += textBlock([`«${stereo}»`], x + w / 2 + (variant === "send_signal" ? -5 : 0), cy - 13, { size: 9.5, weight: 600, italic: true, cls: "t-accent" });
  }
  out += textBlock(lines, x + w / 2 + (variant === "send_signal" ? -5 : 0), cy + (stereo ? 0 : 1), { size: 12.5, weight: 600, lineHeight: 1.3, fill: color || "" });
  return out;
}

function objectNodeMarkup(el) {
  const { x, y, width: w, height: h } = el;
  const color = safeColor(el.color);
  let out = `<rect class="shape-card" x="${r(x)}" y="${r(y)}" width="${r(w)}" height="${r(h)}" rx="8"${strokeStyle(el)}/>`;
  const lines = wrapText(el.name, w - 20, 12.5, 2);
  out += textBlock(lines, x + w / 2, y + h / 2 + 4.5 - (lines.length - 1) * 8, {
    size: 12.5, weight: 600, underline: true, lineHeight: 1.28, fill: color || "",
  });
  return out;
}

function interactionUseMarkup(el) {
  const { x, y, width: w, height: h } = el;
  const color = safeColor(el.color);
  let out = `<rect class="shape-card" x="${r(x)}" y="${r(y)}" width="${r(w)}" height="${r(h)}" rx="8"${strokeStyle(el)}/>`;
  const tabW = 34, tabH = 19;
  out += `<path d="M ${r(x)} ${r(y + 8)} Q ${r(x)} ${r(y)} ${r(x + 8)} ${r(y)} H ${r(x + tabW)} V ${r(y + tabH)} H ${r(x + 9)} L ${r(x)} ${r(y + tabH + 1)} Z" fill="${color || "var(--c-accent-soft)"}" fill-opacity="0.9" stroke="${color || "var(--c-accent)"}" stroke-width="1.2" vector-effect="non-scaling-stroke"/>`;
  out += textBlock(["ref"], x + tabW / 2, y + 13.5, { size: 10.5, weight: 700, cls: "t-accent" });
  const lines = wrapText(el.name, w - 22, 12.5, 2);
  out += textBlock(lines, x + w / 2, y + h / 2 + 6 - (lines.length - 1) * 8, { size: 12.5, weight: 600, lineHeight: 1.28, fill: color || "" });
  return out;
}

function initialNodeMarkup(el) {
  const { x, y, width: w, height: h } = el;
  const rad = Math.max(4, Math.min(w, h) / 2 - 3);
  return `<circle class="uml-shape" cx="${r(x + w / 2)}" cy="${r(y + h / 2)}" r="${r(rad)}" fill="var(--c-ink)" stroke="var(--c-ink)" stroke-width="1.5"/>`;
}

function finalNodeMarkup(el) {
  const { x, y, width: w, height: h } = el;
  const cy = y + h / 2, cx = x + w / 2;
  const ro = Math.max(6, Math.min(w, h) / 2 - 3);
  const ri = ro * 0.56;
  return `<circle cx="${r(cx)}" cy="${r(cy)}" r="${r(ro)}" fill="var(--c-surface)" stroke="var(--c-ink)" stroke-width="2" vector-effect="non-scaling-stroke" filter="url(#el-shadow-soft)"/>
    <circle cx="${r(cx)}" cy="${r(cy)}" r="${r(ri)}" fill="var(--c-ink)"/>`;
}

function flowFinalMarkup(el) {
  const { x, y, width: w, height: h } = el;
  const cx = x + w / 2, cy = y + h / 2;
  const ro = Math.max(6, Math.min(w, h) / 2 - 3);
  const k = ro * 0.7;
  return `<circle cx="${r(cx)}" cy="${r(cy)}" r="${r(ro)}" fill="var(--c-surface)" stroke="var(--c-ink)" stroke-width="2" vector-effect="non-scaling-stroke" filter="url(#el-shadow-soft)"/>
    <path d="M ${r(cx - k / 1.4)} ${r(cy - k / 1.4)} L ${r(cx + k / 1.4)} ${r(cy + k / 1.4)} M ${r(cx + k / 1.4)} ${r(cy - k / 1.4)} L ${r(cx - k / 1.4)} ${r(cy + k / 1.4)}" stroke="var(--c-ink)" stroke-width="1.9" stroke-linecap="round" vector-effect="non-scaling-stroke"/>`;
}

function diamondMarkup(el, isActivity) {
  const { x, y, width: w, height: h } = el;
  const cx = x + w / 2, cy = y + h / 2;
  const pad = 2;
  const color = safeColor(el.color);
  const pts = `${r(cx)},${r(y + pad)} ${r(x + w - pad)},${r(cy)} ${r(cx)},${r(y + h - pad)} ${r(x + pad)},${r(cy)}`;
  let out = `<polygon class="uml-shape" points="${pts}" fill="var(--c-surface)" stroke="${color || (isActivity ? "var(--c-accent)" : "var(--c-border)")}" stroke-width="1.6" stroke-linejoin="round" filter="url(#el-shadow-soft)"/>`;
  if (el.name && el.name.trim()) {
    const lines = wrapText(el.name, w * 0.55, 11, 2);
    out += textBlock(lines, cx, cy + 4 - (lines.length - 1) * 6.5, { size: 11, weight: 600, lineHeight: 1.2, fill: color || "" });
  }
  return out;
}

function barMarkup(el) {
  const { x, y, width: w, height: h } = el;
  return `<rect x="${r(x)}" y="${r(y)}" width="${r(w)}" height="${r(Math.max(h, 8))}" rx="${Math.min(6, h / 2)}" fill="var(--c-ink)" filter="url(#el-shadow-soft)"/>`;
}

function historyMarkup(el) {
  const { x, y, width: w, height: h } = el;
  const cx = x + w / 2, cy = y + h / 2;
  const rad = Math.max(6, Math.min(w, h) / 2 - 3);
  return `<circle cx="${r(cx)}" cy="${r(cy)}" r="${r(rad)}" fill="var(--c-surface)" stroke="var(--c-ink)" stroke-width="1.8" vector-effect="non-scaling-stroke" filter="url(#el-shadow-soft)"/>
    <text x="${r(cx)}" y="${r(cy + 5)}" text-anchor="middle" font-size="13" font-weight="700" fill="var(--c-ink)">H</text>`;
}

function stateMarkup(el, composite) {
  const { x, y, width: w, height: h } = el;
  const color = safeColor(el.color);
  const rx = composite ? 18 : 16;
  const attrs = (el.attributes || []).map((s) => String(s).trim()).filter(Boolean);
  const stereo = (el.stereotype || "").trim();
  let out = "";
  if (composite) {
    out += `<rect class="shape-card" x="${r(x)}" y="${r(y)}" width="${r(w)}" height="${r(h)}" rx="${rx}"${strokeStyle(el)}/>`;
    out += `<path d="M ${r(x)} ${r(y + rx)} Q ${r(x)} ${r(y)} ${r(x + rx)} ${r(y)} H ${r(x + w - rx)} Q ${r(x + w)} ${r(y)} ${r(x + w)} ${r(y + rx)} V ${r(y + 30)} H ${r(x)} Z" fill="${color || "var(--c-accent)"}" fill-opacity="${color ? 0.16 : 0.1}"/>`;
    out += `<line class="shape-line" x1="${r(x)}" y1="${r(y + 30)}" x2="${r(x + w)}" y2="${r(y + 30)}"/>`;
    const lines = wrapText(el.name, w - 24, 13, 1);
    out += textBlock(lines, x + 14, y + 20, { size: 13, weight: 700, anchor: "start", fill: color || "" });
    return out;
  }
  out += `<rect class="shape-card" x="${r(x)}" y="${r(y)}" width="${r(w)}" height="${r(h)}" rx="${rx}"${strokeStyle(el)}/>`;
  const hasBody = attrs.length > 0 || stereo;
  if (hasBody) {
    out += `<path d="M ${r(x)} ${r(y + rx)} Q ${r(x)} ${r(y)} ${r(x + rx)} ${r(y)} H ${r(x + w - rx)} Q ${r(x + w)} ${r(y)} ${r(x + w)} ${r(y + rx)} V ${r(y + 32)} H ${r(x)} Z" fill="${color || "var(--c-accent)"}" fill-opacity="${color ? 0.16 : 0.1}"/>`;
    out += `<line class="shape-line" x1="${r(x)}" y1="${r(y + 32)}" x2="${r(x + w)}" y2="${r(y + 32)}"/>`;
    let ty = y + 21.5;
    if (stereo) {
      out += textBlock([`«${stereo}»`], x + w / 2, y + 14, { size: 9.5, weight: 600, italic: true, cls: "t-accent" });
      ty += 5;
    }
    const nameLines = wrapText(el.name, w - 22, 13, 1);
    out += textBlock(nameLines, x + w / 2, ty, { size: 13, weight: 700, fill: color || "" });
    let cursor = y + 48;
    for (const attr of attrs) {
      if (cursor > y + h - 6) break;
      out += `<text x="${r(x + 13)}" y="${r(cursor)}" font-size="11.5" font-weight="450">${esc(truncate(attr, perChar(w - 24, 6.4)))}</text>`;
      cursor += 16;
    }
  } else {
    const lines = wrapText(el.name, w - 22, 13, 2);
    out += textBlock(lines, x + w / 2, y + h / 2 + 4.5 - (lines.length - 1) * 8.2, { size: 13, weight: 700, lineHeight: 1.28, fill: color || "" });
  }
  return out;
}

function partitionMarkup(el) {
  const { x, y, width: w, height: h } = el;
  const color = safeColor(el.color);
  const horizontal = !!el.props && el.props.orientation === "horizontal";
  let out = `<rect class="uml-shape" x="${r(x)}" y="${r(y)}" width="${r(w)}" height="${r(h)}" rx="16" fill="${color || "var(--c-accent)"}" fill-opacity="0.035" stroke="${color || "var(--c-border-strong)"}" stroke-width="1.5" filter="url(#el-shadow-soft)"/>`;
  if (horizontal) {
    // horizontal swimlane: the lane title sits in a band on the left edge
    const label = wrapText(el.name, Math.min(h - 30, 380), 13, 1)[0] || "";
    const bandW = 30;
    out += `<path d="M ${r(x)} ${r(y)} H ${r(x + bandW)} V ${r(y + h)} H ${r(x)} Z" fill="${color || "var(--c-accent-soft)"}" fill-opacity="0.6" stroke="${color || "var(--c-border-strong)"}" stroke-width="1.2" vector-effect="non-scaling-stroke"/>`;
    if (label) {
      out += `<text transform="translate(${r(x + 20)}, ${r(y + h / 2)}) rotate(-90)" text-anchor="middle" font-size="12.5" font-weight="700" class="t-accent"${textAccentStyle(el)}>${esc(label)}</text>`;
    }
    return out;
  }
  const label = wrapText(el.name, Math.min(w - 30, 380), 13, 1)[0] || "";
  if (label) {
    const tw = Math.min(w - 24, Math.max(64, label.length * 7.4 + 24));
    out += `<path d="M ${r(x + 12)} ${r(y + 10)} H ${r(x + 12 + tw - 10)} L ${r(x + 12 + tw)} ${r(y + 20)} V ${r(y + 38)} H ${r(x + 12)} Z" fill="${color || "var(--c-accent-soft)"}" fill-opacity="0.85" stroke="${color || "var(--c-accent)"}" stroke-width="1.2" vector-effect="non-scaling-stroke"/>`;
    out += `<text x="${r(x + 23)}" y="${r(y + 28)}" font-size="12.5" font-weight="700" class="t-accent"${textAccentStyle(el)}>${esc(label)}</text>`;
  }
  return out;
}

function fragmentMarkup(el, ctx = {}) {
  const { x, y, width: w, height: h } = el;
  const color = safeColor(el.color);
  const op = (el.props && el.props.operator) || "alt";
  const opUpper = op.toUpperCase();
  const tabW = Math.max(46, opUpper.length * 8 + 20);
  const tabH = 24;
  let out = `<rect class="uml-shape" x="${r(x)}" y="${r(y)}" width="${r(w)}" height="${r(h)}" rx="10" fill="var(--c-surface)" fill-opacity="0.5" stroke="${color || "var(--c-border-strong)"}" stroke-width="1.4"${dashAttr(el)}/>`;
  out += `<path d="M ${r(x)} ${r(y + 8)} Q ${r(x)} ${r(y)} ${r(x + 8)} ${r(y)} H ${r(x + tabW)} V ${r(y + tabH - 8)} L ${r(x + tabW - 8)} ${r(y + tabH)} H ${r(x + 9)} Q ${r(x)} ${r(y + tabH)} ${r(x)} ${r(y + tabH - 9)} Z" fill="${color || "var(--c-accent-soft)"}" stroke="${color || "var(--c-accent)"}" stroke-width="1.3" vector-effect="non-scaling-stroke"/>`;
  out += textBlock([opUpper], x + (tabW - 6) / 2, y + 16, { size: 11, weight: 800, cls: "t-accent" });
  // the fragment name is the guard/condition; nested fragments show theirs too
  const guard = wrapText(el.name, w - tabW - 40, 11.5, 1)[0] || "";
  if (guard) {
    out += textBlock([guard], x + tabW + 10, y + 16, { size: 11, weight: 600, cls: "t-muted", anchor: "start" });
  }
  // branch labels (alt/else operands, par threads, ...). When the sequence
  // layout is known, each branch after the first starts below a dashed
  // separator placed just above its first message.
  const branches = (el.attributes || []).map((s) => String(s).trim()).filter(Boolean);
  const layout = ctx.sequenceLayout;
  branches.forEach((label, i) => {
    let ly = y + 38 + i * 15;
    if (i > 0 && layout) {
      const tops = layout.messages
        .filter(({ rel }) => rel.props && rel.props.fragment === el.id && String(rel.props.branch ?? "0") === String(i))
        .map(({ rel }) => layout.positions.get(rel.id))
        .filter((v) => v !== undefined);
      if (tops.length) {
        const sepY = Math.min(...tops) - 26;
        out += `<line x1="${r(x)}" y1="${r(sepY)}" x2="${r(x + w)}" y2="${r(sepY)}" stroke="var(--c-border-strong)" stroke-width="1" stroke-dasharray="6 4" vector-effect="non-scaling-stroke"/>`;
        ly = sepY + 14;
      }
    }
    out += textBlock([truncate(label, 48)], x + 12, ly, { size: 10.5, weight: 600, cls: "t-muted", anchor: "start" });
  });
  return out;
}

function lifelineHeaderMarkup(el, ctx) {
  const { x, y, width: w } = el;
  const hh = lifelineHeaderHeight(el);
  const color = safeColor(el.color);
  if (el.kind === "actor_lifeline") {
    const cx = x + w / 2;
    let out = `<g fill="none" stroke="var(--c-actor)" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" vector-effect="non-scaling-stroke">
      <circle cx="${r(cx)}" cy="${r(y + 9)}" r="8"/>
      <line x1="${r(cx)}" y1="${r(y + 17)}" x2="${r(cx)}" y2="${r(y + 38)}"/>
      <line x1="${r(cx - 14)}" y1="${r(y + 25)}" x2="${r(cx + 14)}" y2="${r(y + 25)}"/>
      <line x1="${r(cx)}" y1="${r(y + 38)}" x2="${r(cx - 11)}" y2="${r(y + 52)}"/>
      <line x1="${r(cx)}" y1="${r(y + 38)}" x2="${r(cx + 11)}" y2="${r(y + 52)}"/>
    </g>`;
    const lines = wrapText(el.name, w - 4, 12.5, 2);
    out += textBlock(lines, cx, y + 68, { size: 12.5, weight: 700, lineHeight: 1.2, fill: color || "" });
    return out;
  }
  const stereo = (el.stereotype || "").trim() || LIFELINE_STEREOTYPES[el.kind] || "";
  let out = `<rect class="shape-card" x="${r(x)}" y="${r(y)}" width="${r(w)}" height="${r(hh)}" rx="10"${strokeStyle(el)}/>`;
  if (stereo) {
    out += `<path d="M ${r(x)} ${r(y + 10)} Q ${r(x)} ${r(y)} ${r(x + 10)} ${r(y)} H ${r(x + w - 10)} Q ${r(x + w)} ${r(y)} ${r(x + w)} ${r(y + 10)} V ${r(y + 22)} H ${r(x)} Z" fill="${color || "var(--c-accent-soft)"}" fill-opacity="${color ? 0.18 : 1}"/>`;
    out += `<line class="shape-line" x1="${r(x)}" y1="${r(y + 22)}" x2="${r(x + w)}" y2="${r(y + 22)}"/>`;
    out += textBlock([`«${stereo}»`], x + w / 2, y + 15, { size: 9.5, weight: 600, italic: true, cls: "t-accent" });
    const lines = wrapText(el.name, w - 14, 12.5, 1);
    out += textBlock(lines, x + w / 2, y + 38, { size: 12.5, weight: 700, underline: true, fill: color || "" });
  } else {
    const lines = wrapText(el.name, w - 14, 13, 2);
    out += textBlock(lines, x + w / 2, y + 27 - (lines.length - 1) * 7.5, { size: 13, weight: 700, lineHeight: 1.22, underline: true, fill: color || "" });
  }
  return out;
}

function timingLifelineMarkup(el) {
  const { x, y, width: w, height: h } = el;
  const color = safeColor(el.color);
  const labelW = Math.min(140, Math.max(84, w * 0.26));
  let out = `<rect class="uml-shape" x="${r(x)}" y="${r(y)}" width="${r(w)}" height="${r(h)}" rx="13" fill="var(--c-accent-soft)" fill-opacity="0.38" stroke="var(--c-border)" stroke-width="1.3"/>`;
  // ticks
  const tickStart = x + labelW + 16;
  let ticks = "";
  for (let tx = tickStart; tx < x + w - 10; tx += 48) {
    ticks += `<line x1="${r(tx)}" y1="${r(y + h - 7)}" x2="${r(tx)}" y2="${r(y + h - 1)}" stroke="var(--c-muted)" stroke-width="1" stroke-opacity="0.55" vector-effect="non-scaling-stroke"/>`;
  }
  out += ticks;
  // label block
  out += `<rect x="${r(x + 6)}" y="${r(y + 6)}" width="${r(labelW - 12)}" height="${r(h - 12)}" rx="9" fill="var(--c-surface)" stroke="${color || "var(--c-border)"}" stroke-width="1.3" vector-effect="non-scaling-stroke"/>`;
  const lines = wrapText(el.name, labelW - 24, 12.5, 2);
  out += textBlock(lines, x + labelW / 2, y + h / 2 + 4.5 - (lines.length - 1) * 7.8, { size: 12.5, weight: 700, lineHeight: 1.24, fill: color || "" });
  return out;
}

function timingStateMarkup(el) {
  const { x, y, width: w, height: h } = el;
  const fill = safeColor(el.color) || "var(--c-accent)";
  const isVar = fill.startsWith("var(");
  let out = `<rect class="uml-shape" x="${r(x)}" y="${r(y)}" width="${r(w)}" height="${r(h)}" rx="${Math.min(10, h / 2)}" fill="${fill}"${isVar ? "" : ' fill-opacity="0.92"'} stroke="${fill}" stroke-width="1.2" filter="url(#el-shadow-soft)"/>`;
  const lines = wrapText(el.name, w - 14, 12, 2);
  const isLight = isVar ? false : luminance(fill) > 0.62;
  out += textBlock(lines, x + w / 2, y + h / 2 + 4 - (lines.length - 1) * 7.5, {
    size: 12, weight: 700, lineHeight: 1.22,
    fill: isLight ? "#1e293b" : "#ffffff",
  });
  return out;
}

function luminance(hex) {
  let c = hex.replace("#", "");
  if (c.length === 3) c = c.split("").map((ch) => ch + ch).join("");
  if (c.length < 6) return 0.5;
  const n = parseInt(c.slice(0, 6), 16);
  const rr = ((n >> 16) & 255) / 255, gg = ((n >> 8) & 255) / 255, bb = (n & 255) / 255;
  return 0.299 * rr + 0.587 * gg + 0.114 * bb;
}

// --- boundaries, regions, activations, DAG / DFD / graph nodes -------------

function dashAttr(el) {
  return el.props && el.props.style === "dashed" ? ` stroke-dasharray="7 5"` : "";
}

function boundaryMarkup(el) {
  const { x, y, width: w, height: h } = el;
  const color = safeColor(el.color) || "var(--c-accent)";
  const dash = el.kind === "graph_group" ? dashAttr(el) : ` stroke-dasharray="8 5"`;
  let out = `<rect class="uml-shape" x="${r(x)}" y="${r(y)}" width="${r(w)}" height="${r(h)}" rx="18" fill="${color}" fill-opacity="0.05" stroke="${color}" stroke-opacity="0.7" stroke-width="1.5"${dash}/>`;
  const lines = wrapText(el.name, Math.min(w - 32, 420), 14.5, 2);
  out += textBlock(lines, x + 16, y + 24, { size: 14.5, weight: 700, anchor: "start", lineHeight: 1.28, cls: "t-accent", fill: color });
  return out;
}

function stateRegionMarkup(el) {
  const { x, y, width: w, height: h } = el;
  let out = `<rect class="uml-shape" x="${r(x)}" y="${r(y)}" width="${r(w)}" height="${r(h)}" rx="8" fill="none" stroke="var(--c-border-strong)" stroke-width="1.1" stroke-dasharray="6 5"${strokeStyle(el)}/>`;
  const name = String(el.name ?? "").trim();
  if (name) {
    out += textBlock([truncate(`region: ${name}`, 40)], x + 10, y + 15, { size: 10.5, weight: 600, anchor: "start", cls: "t-muted" });
  }
  return out;
}

function activationMarkup(el) {
  const { x, y, width: w, height: h } = el;
  const color = safeColor(el.color);
  return `<rect class="uml-shape" x="${r(x)}" y="${r(y)}" width="${r(Math.max(w, 10))}" height="${r(h)}" rx="2" fill="${color || "var(--c-accent-soft)"}" stroke="${color || "var(--c-accent)"}" stroke-width="1.3" vector-effect="non-scaling-stroke"/>`;
}

// Plain rounded box used by DAG nodes, inputs/outputs and DFD external entities.
function flatBoxMarkup(el, stereotype, rx) {
  const { x, y, width: w, height: h } = el;
  const color = safeColor(el.color);
  const tint = color || "var(--c-accent)";
  let out = `<rect class="uml-shape" x="${r(x)}" y="${r(y)}" width="${r(w)}" height="${r(h)}" rx="${r(rx)}" fill="var(--c-surface)" stroke="${tint}" stroke-width="1.6"${dashAttr(el)} filter="url(#el-shadow-soft)"/>`;
  const stereo = (el.stereotype || "").trim() || stereotype;
  const lines = wrapText(el.name, w - 20, 12.5, 2);
  const stereoH = stereo ? 15 : 0;
  let ty = y + h / 2 - (stereoH + (lines.length - 1) * 16) / 2 + (stereo ? 10 : 12);
  if (stereo) {
    out += textBlock([`«${stereo}»`], x + w / 2, ty, { size: 10.5, weight: 600, italic: true, cls: "t-accent", fill: tint });
    ty += 15;
  }
  out += textBlock(lines, x + w / 2, ty, { size: 12.5, weight: 700, lineHeight: 1.28, fill: tint });
  return out;
}

function dagMarkup(el) {
  if (el.kind === "dag_input") return flatBoxMarkup(el, "input", Math.min(el.height / 2, 24));
  if (el.kind === "dag_output") return flatBoxMarkup(el, "output", Math.min(el.height / 2, 24));
  return flatBoxMarkup(el, "", 6);
}

function dfdProcessMarkup(el) {
  const { x, y, width: w, height: h } = el;
  const cx = x + w / 2, cy = y + h / 2;
  const tint = safeColor(el.color) || "var(--c-accent)";
  let out = `<ellipse class="uml-shape" cx="${r(cx)}" cy="${r(cy)}" rx="${r(w / 2)}" ry="${r(h / 2)}" fill="var(--c-surface)" stroke="${tint}" stroke-width="1.6"${dashAttr(el)} filter="url(#el-shadow-soft)"/>`;
  const lines = wrapText(el.name, w * 0.68, 12.5, 3);
  out += textBlock(lines, cx, cy + 4.5 - (lines.length - 1) * 8, { size: 12.5, weight: 700, lineHeight: 1.28, fill: tint });
  return out;
}

function dfdDataStoreMarkup(el) {
  const { x, y, width: w, height: h } = el;
  const tint = safeColor(el.color) || "var(--c-accent)";
  // Interior fill starts at the notch so edges behind the store stay hidden, as in the export.
  let out = `<rect x="${r(x + 22)}" y="${r(y)}" width="${r(w - 22)}" height="${r(h)}" fill="var(--c-surface)"/>`;
  out += `<path d="M ${r(x + 22)} ${r(y)} H ${r(x + w)} M ${r(x + 22)} ${r(y + h)} H ${r(x + w)} M ${r(x + w)} ${r(y)} V ${r(y + h)} M ${r(x + 22)} ${r(y)} V ${r(y + h)}" fill="none" stroke="${tint}" stroke-width="1.6" vector-effect="non-scaling-stroke"/>`;
  const lines = wrapText(el.name, w - 40, 12.5, 2);
  out += textBlock(lines, x + (w + 22) / 2, y + h / 2 + 4 - (lines.length - 1) * 7.8, { size: 12.5, weight: 700, lineHeight: 1.24, fill: tint });
  return out;
}

function graphNodeMarkup(el) {
  const { x, y, width: w, height: h } = el;
  const shape = (el.props && el.props.shape) || "box";
  const color = safeColor(el.color);
  const stroke = color || "var(--c-accent)";
  const cx = x + w / 2, cy = y + h / 2;
  const common = `fill="${color || "var(--c-accent)"}" fill-opacity="${color ? 0.15 : 0.07}" stroke="${stroke}" stroke-width="1.6" stroke-linejoin="round"${dashAttr(el)}`;
  let out;
  switch (shape) {
    case "hexagon": {
      const inset = Math.min(h * 0.28, w * 0.22);
      out = `<polygon class="uml-shape" points="${r(x + inset)},${r(y)} ${r(x + w - inset)},${r(y)} ${r(x + w)},${r(cy)} ${r(x + w - inset)},${r(y + h)} ${r(x + inset)},${r(y + h)} ${r(x)},${r(cy)}" ${common}/>`;
      break;
    }
    case "diamond":
      out = `<polygon class="uml-shape" points="${r(cx)},${r(y)} ${r(x + w)},${r(cy)} ${r(cx)},${r(y + h)} ${r(x)},${r(cy)}" ${common}/>`;
      break;
    case "ellipse":
    case "circle":
      out = `<ellipse class="uml-shape" cx="${r(cx)}" cy="${r(cy)}" rx="${r(w / 2)}" ry="${r(h / 2)}" ${common}/>`;
      break;
    case "rounded":
    case "pill":
      out = `<rect class="uml-shape" x="${r(x)}" y="${r(y)}" width="${r(w)}" height="${r(h)}" rx="${r(Math.min(h / 2, 30))}" ${common}/>`;
      break;
    case "parallelogram": {
      const skew = Math.min(h * 0.32, w * 0.2);
      out = `<polygon class="uml-shape" points="${r(x + skew)},${r(y)} ${r(x + w)},${r(y)} ${r(x + w - skew)},${r(y + h)} ${r(x)},${r(y + h)}" ${common}/>`;
      break;
    }
    default:
      out = `<rect class="uml-shape" x="${r(x)}" y="${r(y)}" width="${r(w)}" height="${r(h)}" rx="10" ${common}/>`;
  }
  const lines = wrapText(el.name, w * 0.68, 12.5, 3);
  const textFill = shape === "diamond" ? stroke : color && color.startsWith("#") && luminance(color) < 0.5 ? "#ffffff" : "";
  out += textBlock(lines, cx, cy + 4 - (lines.length - 1) * 7.8, { size: 12.5, weight: 700, lineHeight: 1.26, fill: textFill });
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
  c4_uses: { end: "filled", dash: true },
  c4_contains: { end: "filled", dash: true },
  dag_dependency: { end: "filled" },
  data_flow: { end: "filled" },
  graph_edge: { end: "filled" },
  graph_link: { end: "open" },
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
  const self = rel.from === rel.to;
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
    multStart = multPoint(points, 0.18, -8);
    multEnd = multPoint(points, 0.82, -8);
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
  let linePoints = points.map((p) => ({ ...p }));
  if (!self) {
    if (style.start) linePoints = trimStart(linePoints, style.start.startsWith("diamond") ? 17 * ms : 0);
    if (style.end) {
      const len = (style.end === "triangle" ? 13 : 10) * ms;
      linePoints = trimEnd(linePoints, len);
    }
  } else if (style.end) {
    linePoints = trimEnd(linePoints, (style.end === "triangle" ? 13 : 10) * ms);
  }

  let out = `<g class="${cls}" data-rel-id="${esc(rel.id)}"${edgeColorStyle(rel, diagram)}>`;
  out += `<path class="edge-line" d="${pathFrom(linePoints)}"${style.dash ? ' stroke-dasharray="7 5"' : ""} style="stroke-width:${sw}"/>`;
  out += `<path class="edge-halo" d="${pathFrom(points)}"/>`;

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
  // activation tick
  out += `<rect x="${r(x1 - 4)}" y="${r(y - 5)}" width="8" height="10" rx="2" fill="var(--c-surface)" stroke="var(--c-edge)" stroke-width="1.4" vector-effect="non-scaling-stroke"/>`;
  out += extra;
  // Labels are drawn in the label layer (above activation bars), see relationshipLabelMarkup.
  let labelOut = "";
  if (label) {
    // Opaque backing so lifelines and activation bars do not cut through the label.
    const labelW = [...label].length * 6.4 + 10;
    const bgX = anchor === "start" ? labelX - 5 : labelX - labelW / 2;
    labelOut += `<rect class="edge-label-bg" x="${r(bgX)}" y="${r(labelY - 19)}" width="${r(labelW)}" height="16" rx="3"/>`;
    labelOut += `<text class="edge-label" x="${r(labelX)}" y="${r(labelY)}" text-anchor="${anchor}">${esc(label)}</text>`;
  }
  const guard = String((rel.props && rel.props.guard) || "").trim();
  if (guard) {
    // Same opaque backing as the message label, so lifelines do not cut through the guard.
    const guardText = `[${guard}]`;
    const guardW = [...guardText].length * 6.2 + 10;
    const guardBgX = anchor === "start" ? labelX - 5 : labelX - guardW / 2;
    labelOut += `<rect class="edge-label-bg" x="${r(guardBgX)}" y="${r(labelY - 32)}" width="${r(guardW)}" height="14" rx="3"/>`;
    labelOut += textBlock([guardText], labelX, labelY - 13, { size: 11, weight: 600, italic: true, cls: "t-muted", anchor });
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

function pathFrom(points) {
  if (!points.length) return "";
  // simplify duplicates
  const pts = [points[0]];
  for (let i = 1; i < points.length; i++) {
    const prev = pts[pts.length - 1];
    if (Math.hypot(points[i].x - prev.x, points[i].y - prev.y) > 0.5) pts.push(points[i]);
  }
  if (pts.length < 2) return "";
  let d = `M ${r(pts[0].x)} ${r(pts[0].y)}`;
  for (let i = 1; i < pts.length - 1; i++) {
    const prev = pts[i - 1], cur = pts[i], next = pts[i + 1];
    const v1 = norm(sub(prev, cur)), v2 = norm(sub(next, cur));
    const radius = 9;
    const l1 = dist(prev, cur), l2 = dist(cur, next);
    const r1 = Math.min(radius, l1 / 2), r2 = Math.min(radius, l2 / 2);
    const p1 = { x: cur.x + v1.x * r1, y: cur.y + v1.y * r1 };
    const p2 = { x: cur.x + v2.x * r2, y: cur.y + v2.y * r2 };
    d += ` L ${r(p1.x)} ${r(p1.y)} Q ${r(cur.x)} ${r(cur.y)} ${r(p2.x)} ${r(p2.y)}`;
  }
  const last = pts[pts.length - 1];
  d += ` L ${r(last.x)} ${r(last.y)}`;
  return d;
}

// Baseline of a non-message relationship label: the anchor the domain chose
// (`relationship_label_anchors`, fetched from the backend and passed in through
// ctx.labelAnchors as a Map), centred on its x. Until the backend answers (or
// in the browser mock) the label sits on the midpoint of the route.
function labelAnchorFor(rel, diagram, points, ctx = {}) {
  const anchor = ctx.labelAnchors ? ctx.labelAnchors.get(rel.id) : null;
  return anchor ? { x: anchor.x, y: anchor.y, anchor: "middle" } : labelAnchor(points);
}

function labelAnchor(points) {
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
        return { x: mx, y: my - 9, anchor: "middle" };
      }
      return { x: mx + 9, y: my + 4, anchor: "start" };
    }
    remaining -= lens[i];
  }
  return { x: points[0].x, y: points[0].y, anchor: "middle" };
}

function multPoint(points, fraction, offset) {
  let total = 0;
  for (let i = 1; i < points.length; i++) total += dist(points[i - 1], points[i]);
  if (!total) return null;
  let target = total * fraction;
  for (let i = 1; i < points.length; i++) {
    const l = dist(points[i - 1], points[i]);
    if (target <= l) {
      const t = l ? target / l : 0;
      const a = points[i - 1], b = points[i];
      const x = a.x + (b.x - a.x) * t;
      const y = a.y + (b.y - a.y) * t;
      const horizontal = Math.abs(b.x - a.x) >= Math.abs(b.y - a.y);
      if (horizontal) return { x, y: y + offset };
      return { x: x + 14, y: y + 4 };
    }
    target -= l;
  }
  return { x: points[0].x, y: points[0].y + offset };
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
