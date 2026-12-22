// Style keys of elements and relationships, stored in `props` as strings.
// Values that are not valid are ignored when drawing. Mirrors the style keys
// of flexuml-domain.

export const SHAPE_NAMES = ["box", "rounded", "pill", "ellipse", "circle", "diamond", "hexagon",
  "parallelogram", "trapezoid", "cylinder", "octagon", "cuboid", "polygon"];
export const DIRECTIONS = ["right", "left", "up", "down"];
export const ARROWS = ["none", "open", "filled", "triangle", "diamond", "diamond_filled", "circle", "bar"];
export const DASHES = { solid: "none", dashed: "7 5", dotted: "2 4" };

export const ELEMENT_STYLE_KEYS = ["fill", "fill_opacity", "stroke", "stroke_width", "stroke_style",
  "shadow", "radius", "text_color", "shape", "depth", "taper", "direction", "points"];
export const RELATIONSHIP_STYLE_KEYS = ["stroke_style", "stroke_width", "text_color", "arrow_start",
  "arrow_end", "radius"];

// The layer kinds of a neural architecture, drawn as a shape with text.
export const NN_LAYER_KINDS = new Set(["nn_conv", "nn_pool", "nn_upsample", "nn_linear", "nn_attention",
  "nn_recurrent", "nn_norm", "nn_activation", "nn_embedding", "nn_module"]);
const NN_DEFAULT_SHAPES = { nn_data: "pill", nn_pool: "trapezoid", nn_upsample: "trapezoid", nn_loss: "hexagon" };

export function isShapeable(kind) {
  return NN_LAYER_KINDS.has(kind) || ["graph_node", "dag_node", "dag_input", "dag_output", "object_node",
    "action", "nn_data", "nn_loss"].includes(kind);
}

// Kinds drawn as a rounded box, where `radius` applies (on a shapeable kind
// only while its shape is a box). Mirrors `has_corner_radius`.
const ROUNDED_KINDS = new Set(["architecture_boundary", "graph_group", "nn_group", "system_boundary",
  "state_region", "partition", "fragment", "activation", "lifeline", "boundary_lifeline",
  "control_lifeline", "entity_lifeline", "interaction_use", "dfd_external_entity", "state",
  "composite_state", "class", "interface", "abstract_class", "enum", "object", "stereotype", "metaclass",
  "structured_classifier", "part", "c4_person", "c4_system", "c4_external_system", "c4_container",
  "c4_component", "c4_code", "c4_database", "component", "ai_model", "ai_tool", "ai_memory",
  "ai_guardrail", "image"]);

export function isRounded(kind) {
  return ROUNDED_KINDS.has(kind) || isShapeable(kind);
}

function raw(item, key) {
  const value = item && item.props ? item.props[key] : null;
  return value === undefined || value === null ? "" : String(value).trim();
}

export function hexValue(value) {
  const text = String(value ?? "").trim();
  return /^#([0-9a-fA-F]{3,4}|[0-9a-fA-F]{6}|[0-9a-fA-F]{8})$/.test(text) ? text : null;
}

function paintValue(item, key) {
  const value = raw(item, key);
  return value === "none" ? "none" : hexValue(value);
}

export function numberProp(item, key) {
  const value = raw(item, key);
  if (value === "") return null;
  const n = Number(value);
  return Number.isFinite(n) ? n : null;
}

function ranged(item, key, lo, hi) {
  const n = numberProp(item, key);
  return n !== null && n >= lo && n <= hi ? n : null;
}

function choice(item, key, allowed) {
  const value = raw(item, key);
  return allowed.includes(value) ? value : null;
}

// The valid style values of an element. Missing and invalid keys are null.
export function elementStyle(el) {
  return {
    fill: paintValue(el, "fill"),
    fillOpacity: ranged(el, "fill_opacity", 0, 1),
    stroke: paintValue(el, "stroke"),
    strokeWidth: ranged(el, "stroke_width", 0, 12),
    strokeStyle: choice(el, "stroke_style", Object.keys(DASHES)),
    shadow: choice(el, "shadow", ["none", "soft", "strong"]),
    radius: isRounded(el.kind) ? ranged(el, "radius", 0, 80) : null,
    textColor: hexValue(raw(el, "text_color")),
  };
}

export function relationshipStyle(rel) {
  return {
    strokeStyle: choice(rel, "stroke_style", Object.keys(DASHES)) || (raw(rel, "style") === "dashed" ? "dashed" : null),
    strokeWidth: ranged(rel, "stroke_width", 0.5, 8),
    textColor: hexValue(raw(rel, "text_color")),
    arrowStart: choice(rel, "arrow_start", ARROWS),
    arrowEnd: choice(rel, "arrow_end", ARROWS),
    radius: ranged(rel, "radius", 0, 60),
  };
}

// Corner radius of a box: the `radius` key, else `fallback`.
export function cornerRadius(el, fallback) {
  const own = elementStyle(el).radius;
  return own === null ? fallback : Math.max(0, Math.min(own, el.width / 2, el.height / 2));
}

// The shape of a shapeable kind without a `shape` key.
export function defaultShape(kind) {
  if (NN_DEFAULT_SHAPES[kind]) return NN_DEFAULT_SHAPES[kind];
  if (NN_LAYER_KINDS.has(kind) || kind === "action" || kind === "object_node") return "rounded";
  return kind === "dag_input" || kind === "dag_output" ? "pill" : "box";
}

export const DEFAULT_POINTS = "0,0 0.8,0 1,0.5 0.8,1 0,1";

// The corners of `points` as fractions of the box, or null when not valid:
// 3 to 24 pairs `x,y` separated by spaces, each 0..1.
export function parsePoints(value) {
  const pairs = String(value ?? "").trim().split(/\s+/).filter(Boolean);
  if (pairs.length < 3 || pairs.length > 24) return null;
  const points = [];
  for (const pair of pairs) {
    const parts = pair.split(",");
    if (parts.length !== 2 || parts.some((part) => part === "")) return null;
    const [x, y] = parts.map(Number);
    if (!(x >= 0 && x <= 1 && y >= 0 && y <= 1)) return null;
    points.push([x, y]);
  }
  return points;
}

// The valid `shape` of a shapeable element, when it sets one. A polygon
// without valid points is drawn as a box.
export function explicitShape(el) {
  const shape = isShapeable(el.kind) ? choice(el, "shape", SHAPE_NAMES) : null;
  return shape === "polygon" && !parsePoints(el.props.points) ? "box" : shape;
}

// The library shape an element is drawn with, or null for its own notation.
export function shapeOf(el) {
  if (el.kind === "nn_op") return "circle";
  const own = explicitShape(el);
  if (own) return own;
  return el.kind === "graph_node" || el.kind.startsWith("nn_") && isShapeable(el.kind) ? defaultShape(el.kind) : null;
}

// Radius the default shape of a kind always had.
function historicRadius(kind, h) {
  if (kind === "action") return Math.min(h / 2, 18);
  if (kind === "object_node") return 8;
  if (kind === "dag_node") return 6;
  return kind === "dag_input" || kind === "dag_output" ? Math.min(h / 2, 24) : null;
}

// Corner radius of the box, rounded and pill shapes. Mirrors `box_radius`.
export function shapeRadius(el, shape) {
  const h = el.height;
  const nn = el.kind.startsWith("nn_");
  const historic = historicRadius(el.kind, h);
  let fallback = nn ? 3 : 10;
  if (historic !== null && shape === defaultShape(el.kind)) fallback = historic;
  else if (shape === "rounded" && nn) fallback = 8;
  else if (shape === "rounded" || shape === "pill") fallback = Math.min(h / 2, 30);
  return cornerRadius(el, fallback);
}

export function trapezoidOf(el) {
  const t = numberProp(el, "taper");
  return {
    taper: t === null ? 0.22 : Math.min(0.45, Math.max(0, t)),
    direction: choice(el, "direction", DIRECTIONS) || (el.kind === "nn_upsample" ? "left" : "right"),
  };
}

export function cuboidDepth(el, w = el.width, h = el.height) {
  const d = numberProp(el, "depth");
  if (d === null) return Math.max(0, Math.min(0.35 * w, 0.35 * h, 26));
  return Math.max(0, Math.min(d, 0.6 * Math.min(w, h)));
}

// Corners of the polygon shapes, clockwise. Null for the other shapes.
export function shapePolygon(el, shape) {
  const { x, y, width: w, height: h } = el;
  const cx = x + w / 2;
  const cy = y + h / 2;
  if (shape === "polygon") {
    const points = parsePoints(el.props?.points);
    return points && points.map(([px, py]) => [x + px * w, y + py * h]);
  }
  if (shape === "hexagon") {
    const inset = Math.min(h * 0.28, w * 0.22);
    return [[x + inset, y], [x + w - inset, y], [x + w, cy], [x + w - inset, y + h], [x + inset, y + h], [x, cy]];
  }
  if (shape === "diamond") return [[cx, y], [x + w, cy], [cx, y + h], [x, cy]];
  if (shape === "parallelogram") {
    const skew = Math.min(h * 0.32, w * 0.2);
    return [[x + skew, y], [x + w, y], [x + w - skew, y + h], [x, y + h]];
  }
  if (shape === "trapezoid") {
    const { taper: t, direction } = trapezoidOf(el);
    if (direction === "left") return [[x, y + h * t], [x + w, y], [x + w, y + h], [x, y + h - h * t]];
    if (direction === "up") return [[x + w * t, y], [x + w - w * t, y], [x + w, y + h], [x, y + h]];
    if (direction === "down") return [[x, y], [x + w, y], [x + w - w * t, y + h], [x + w * t, y + h]];
    return [[x, y], [x + w, y + h * t], [x + w, y + h - h * t], [x, y + h]];
  }
  return null;
}
