// Layout guardrails, smart routing and deterministic auto-layout.
// This module is the JavaScript mirror of the pure domain logic in
// `flexuml-domain/src/layout.rs`: the browser mock, the canvas and the
// interactive guards behave exactly like the desktop backend. Keep both files
// in step; the parity check compares routes and issues for every sample.

export const BACK_KINDS = new Set([
  "architecture_boundary",
  "system_boundary",
  "partition",
  "fragment",
  "timing_lifeline",
  "graph_group",
  "state_region",
]);

export const LIFELINE_KINDS = new Set([
  "lifeline",
  "actor_lifeline",
  "boundary_lifeline",
  "control_lifeline",
  "entity_lifeline",
]);

export const DEFAULT_LAYOUT_OPTIONS = Object.freeze({
  nodeNode: 24,
  nodeEdge: 16,
  edgeEdge: 12,
  includeIsolated: true,
  countCrossingsAsErrors: false,
});

export function normalizeLayoutOptions(options) {
  const value = options && typeof options === "object" ? options : {};
  const pick = (camel, snake, fallback) => {
    const raw = value[camel] ?? value[snake];
    const number = Number(raw);
    return Number.isFinite(number) ? Math.max(0, number) : fallback;
  };
  return {
    nodeNode: pick("nodeNode", "node_node", DEFAULT_LAYOUT_OPTIONS.nodeNode),
    nodeEdge: pick("nodeEdge", "node_edge", DEFAULT_LAYOUT_OPTIONS.nodeEdge),
    edgeEdge: pick("edgeEdge", "edge_edge", DEFAULT_LAYOUT_OPTIONS.edgeEdge),
    includeIsolated: value.includeIsolated ?? value.include_isolated ?? true,
    countCrossingsAsErrors: !!(value.countCrossingsAsErrors ?? value.count_crossings_as_errors ?? false),
  };
}

export function optionsToDto(options) {
  const resolved = normalizeLayoutOptions(options);
  return {
    nodeNode: resolved.nodeNode,
    nodeEdge: resolved.nodeEdge,
    edgeEdge: resolved.edgeEdge,
    includeIsolated: !!resolved.includeIsolated,
    countCrossingsAsErrors: resolved.countCrossingsAsErrors,
  };
}

function finite(value) {
  return Number.isFinite(Number(value));
}

// Mirrors Rect::of: negative sizes are clamped to zero.
export function rectOf(el) {
  return {
    x: Number(el.x) || 0,
    y: Number(el.y) || 0,
    w: Math.max(0, Number(el.width) || 0),
    h: Math.max(0, Number(el.height) || 0),
  };
}

function rectRight(r) { return r.x + r.w; }
function rectBottom(r) { return r.y + r.h; }
function rectCenter(r) { return { x: r.x + r.w / 2, y: r.y + r.h / 2 }; }
function inflateRect(r, margin) {
  return { x: r.x - margin, y: r.y - margin, w: r.w + margin * 2, h: r.h + margin * 2 };
}

export function isExemptElement(el) {
  if (!el) return false;
  if (el.parent) return true;
  if (el.kind === "port") return true;
  return BACK_KINDS.has(el.kind);
}

export function isMessage(rel) {
  return String(rel.kind || "").startsWith("message_");
}

function isLifelineKind(kind) {
  return LIFELINE_KINDS.has(kind);
}

export function rectRelation(a, b) {
  const gapX = Math.max(a.x - rectRight(b), b.x - rectRight(a));
  const gapY = Math.max(a.y - rectBottom(b), b.y - rectBottom(a));
  if (gapX < 0 && gapY < 0) return { overlap: true, distance: 0 };
  const dx = Math.max(gapX, 0);
  const dy = Math.max(gapY, 0);
  return { overlap: false, distance: Math.sqrt(dx * dx + dy * dy) };
}

export function rectFree(candidate, occupied, margin) {
  return occupied.every((other) => {
    const relation = rectRelation(candidate, other);
    return !relation.overlap && relation.distance >= margin;
  });
}

function boundaryT(hw, hh, dx, dy) {
  const tx = Math.abs(dx) < Number.EPSILON ? Infinity : hw / Math.abs(dx);
  const ty = Math.abs(dy) < Number.EPSILON ? Infinity : hh / Math.abs(dy);
  return Math.min(tx, ty);
}

// Boundary anchor of an element toward a target point (rectangles, decisions,
// merge nodes and actors; the renderer uses the same rules for routing).
export function anchorPoint(element, target) {
  const rect = rectOf(element);
  const c = rectCenter(rect);
  const dx = target.x - c.x;
  const dy = target.y - c.y;
  if (Math.abs(dx) < 0.001 && Math.abs(dy) < 0.001) return c;
  const hw = Math.max(rect.w / 2, 1);
  const hh = Math.max(rect.h / 2, 1);
  switch (element.kind) {
    case "decision_node":
    case "merge_node": {
      const t = 1 / (Math.abs(dx) / hw + Math.abs(dy) / hh);
      return { x: c.x + dx * t, y: c.y + dy * t };
    }
    case "actor": {
      const boxH = Math.min(rect.h, 72);
      const cy = rect.y + 12 + boxH / 2;
      const dy2 = target.y - cy;
      if (Math.abs(dx) < 0.001 && Math.abs(dy2) < 0.001) return { x: c.x, y: cy };
      const t = boundaryT(hw, boxH / 2, dx, dy2);
      return { x: c.x + dx * t, y: cy + dy2 * t };
    }
    default: {
      const t = boundaryT(hw, hh, dx, dy);
      return { x: c.x + dx * t, y: c.y + dy * t };
    }
  }
}

// Anchor where a route leaves or enters an element. A waypoint level with a
// side of a plain rectangle projects onto that side, so ports placed on a side
// keep their exact position and the first leg stays orthogonal.
function waypointAnchor(element, target) {
  if (isPlainRect(element)) {
    const rect = rectOf(element);
    const withinX = target.x >= rect.x && target.x <= rectRight(rect);
    const withinY = target.y >= rect.y && target.y <= rectBottom(rect);
    if (withinY && target.x < rect.x) return { x: rect.x, y: target.y };
    if (withinY && target.x > rectRight(rect)) return { x: rectRight(rect), y: target.y };
    if (withinX && target.y < rect.y) return { x: target.x, y: rect.y };
    if (withinX && target.y > rectBottom(rect)) return { x: target.x, y: rectBottom(rect) };
  }
  return anchorPoint(element, target);
}

export function orthogonalRoute(start, end) {
  const dx = end.x - start.x;
  const dy = end.y - start.y;
  if (Math.abs(dx) < 10) {
    const mid = (start.x + end.x) / 2;
    return [start, { x: mid, y: start.y }, { x: mid, y: end.y }, end];
  }
  if (Math.abs(dy) < 10) {
    const mid = (start.y + end.y) / 2;
    return [start, { x: start.x, y: mid }, { x: end.x, y: mid }, end];
  }
  if (Math.abs(dx) >= Math.abs(dy)) {
    const mid = (start.x + end.x) / 2;
    return [start, { x: mid, y: start.y }, { x: mid, y: end.y }, end];
  }
  const mid = (start.y + end.y) / 2;
  return [start, { x: start.x, y: mid }, { x: end.x, y: mid }, end];
}

export function elementById(diagram, id) {
  return (diagram.elements || []).find((el) => el.id === id) || null;
}

// Polyline used to draw a relationship (mirrors `relationship_points`).
export function relationshipPoints(diagram, rel) {
  const from = elementById(diagram, rel.from);
  const to = elementById(diagram, rel.to);
  if (!from || !to) return [];
  if (rel.from === rel.to) {
    const r = rectOf(from);
    const x0 = rectRight(r);
    const y0 = r.y + r.h * 0.32;
    const top = r.y - 6;
    return [
      { x: x0, y: y0 },
      { x: x0 + 42, y: y0 },
      { x: x0 + 42, y: top },
      { x: r.x + r.w * 0.62, y: top },
    ];
  }
  const waypoints = Array.isArray(rel.waypoints) ? rel.waypoints.filter((p) => p && finite(p.x) && finite(p.y)) : [];
  if (waypoints.length) {
    const start = waypointAnchor(from, waypoints[0]);
    const end = waypointAnchor(to, waypoints[waypoints.length - 1]);
    return [start, ...waypoints.map((p) => ({ x: Number(p.x), y: Number(p.y) })), end];
  }
  const cf = rectCenter(rectOf(from));
  const ct = rectCenter(rectOf(to));
  const start = anchorPoint(from, ct);
  const end = anchorPoint(to, cf);
  return orthogonalRoute(start, end);
}

function segmentLength(a, b) {
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  return Math.sqrt(dx * dx + dy * dy);
}

function segmentsOf(points) {
  const out = [];
  for (let i = 1; i < points.length; i++) {
    if (segmentLength(points[i - 1], points[i]) > 0.5) out.push([points[i - 1], points[i]]);
  }
  return out;
}

// Liang-Barsky clipping: parameter interval of segment a-b inside rect.
function clipInterval(a, b, rect) {
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  let t0 = 0;
  let t1 = 1;
  const checks = [
    [-dx, a.x - rect.x],
    [dx, rectRight(rect) - a.x],
    [-dy, a.y - rect.y],
    [dy, rectBottom(rect) - a.y],
  ];
  for (const [p, q] of checks) {
    if (Math.abs(p) < 1e-12) {
      if (q < 0) return null;
    } else {
      const r = q / p;
      if (p < 0) {
        if (r > t1) return null;
        if (r > t0) t0 = r;
      } else {
        if (r < t0) return null;
        if (r < t1) t1 = r;
      }
    }
  }
  return t0 <= t1 ? [t0, t1] : null;
}

function segmentIntersectsRect(a, b, rect) {
  return clipInterval(a, b, rect) !== null;
}

function lerpPoint(a, b, t) {
  return { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t };
}

// The parts of segment a-b that lie outside rect.
function segmentOutsideRect(a, b, rect) {
  const interval = clipInterval(a, b, rect);
  if (!interval) return [[a, b]];
  const [t0, t1] = interval;
  const pieces = [];
  if (t0 > 1e-9) pieces.push([a, lerpPoint(a, b, t0)]);
  if (t1 < 1 - 1e-9) pieces.push([lerpPoint(a, b, t1), b]);
  return pieces;
}

function orientation(a, b, c) {
  return (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
}

// True when two segments cross at a point interior to both.
function segmentsCross(a1, a2, b1, b2) {
  const EPS = 1e-6;
  const d1 = orientation(b1, b2, a1);
  const d2 = orientation(b1, b2, a2);
  const d3 = orientation(a1, a2, b1);
  const d4 = orientation(a1, a2, b2);
  return ((d1 > EPS && d2 < -EPS) || (d1 < -EPS && d2 > EPS))
    && ((d3 > EPS && d4 < -EPS) || (d3 < -EPS && d4 > EPS));
}

// Parallel segments overlapping in projection and closer than `margin`.
// Returns {overlap, distance} or null.
function parallelSegmentViolation(a1, a2, b1, b2, margin, minOverlap = 4.0) {
  const la = segmentLength(a1, a2);
  const lb = segmentLength(b1, b2);
  if (la < 1.0 || lb < 1.0) return null;
  const ux = (a2.x - a1.x) / la;
  const uy = (a2.y - a1.y) / la;
  const cross = ux * (b2.y - b1.y) - uy * (b2.x - b1.x);
  if (Math.abs(cross) > lb * 0.03) return null;
  const orient = (b2.x - b1.x) * ux + (b2.y - b1.y) * uy;
  const dir = orient < 0 ? -1 : 1;
  const bx = ((b2.x - b1.x) / lb) * dir;
  const by = ((b2.y - b1.y) / lb) * dir;
  if (Math.abs(ux - bx) > 0.03 || Math.abs(uy - by) > 0.03) return null;
  const project = (p) => (p.x - a1.x) * ux + (p.y - a1.y) * uy;
  const bStart = project(orient < 0 ? b2 : b1);
  const bEnd = project(orient < 0 ? b1 : b2);
  const overlap = Math.min(bEnd, la) - Math.max(bStart, 0);
  if (overlap <= minOverlap) return null;
  const perp = Math.abs((b1.x - a1.x) * -uy + (b1.y - a1.y) * ux);
  if (perp <= 1.5) return { overlap: true, distance: perp };
  if (perp < margin) return { overlap: false, distance: perp };
  return null;
}

function isAncestorElement(diagram, ancestor, descendant) {
  let cursor = descendant;
  const limit = (diagram.elements || []).length + 1;
  for (let guard = 0; guard < limit; guard++) {
    const element = elementById(diagram, cursor);
    if (!element || !element.parent) return false;
    if (element.parent === ancestor) return true;
    cursor = element.parent;
  }
  return false;
}

function isSameOrAncestor(diagram, ancestor, id) {
  return id === ancestor || isAncestorElement(diagram, ancestor, id);
}

function containsOtherElement(diagram, container) {
  const outer = rectOf(container);
  if (outer.w <= 0 || outer.h <= 0) return false;
  return (diagram.elements || []).some((other) => {
    if (other.id === container.id) return false;
    if (other.parent === container.id) return true;
    const rect = rectOf(other);
    const c = rectCenter(rect);
    const centerInside = c.x >= outer.x && c.x <= rectRight(outer) && c.y >= outer.y && c.y <= rectBottom(outer);
    const overlaps = rectRelation(rect, outer).overlap;
    return centerInside || overlaps;
  });
}

function makeIssue(kind, message, elements = [], relationships = []) {
  return { kind, message, elements, relationships };
}

// Edge crossings are informational unless countCrossingsAsErrors is set.
export function isBlockingIssue(issue, options = DEFAULT_LAYOUT_OPTIONS) {
  if (issue.kind === "edge_crossing") return normalizeLayoutOptions(options).countCrossingsAsErrors;
  return true;
}

// Issue kinds that a stored route can cause (the router works on these).
export function isRouteIssue(kind) {
  return kind === "edge_through_node" || kind === "edge_near_node" || kind === "edge_overlap" || kind === "edge_too_close";
}

// ---------------------------------------------------------------------------
// Text metrics and relationship labels (mirror `text.rs` and the label rules).
// ---------------------------------------------------------------------------

const CHAR_WIDTH_EM = 0.56;
const LINE_HEIGHT_EM = 1.2;
const LABEL_FONT_SIZE = 12;
const encoder = new TextEncoder();

// Rust `str::len` counts UTF-8 bytes; `chars().count()` counts code points.
function byteLength(text) {
  return encoder.encode(text).length;
}

function charCount(text) {
  return [...text].length;
}

export function maxChars(maxWidth, size) {
  return Math.max(Math.floor(maxWidth / (size * CHAR_WIDTH_EM)), 4);
}

export function textWidth(text, size) {
  return charCount(text) * size * CHAR_WIDTH_EM;
}

export function blockHeight(lines, size) {
  return lines * size * LINE_HEIGHT_EM;
}

// Mirrors `text::wrap_lines`.
export function wrapLines(text, maxWidth, size, maxLines) {
  const raw = String(text ?? "").trim();
  if (!raw) return [];
  const limit = maxChars(maxWidth, size);
  const lines = [];
  for (const paragraph of raw.split("\n")) {
    let current = "";
    for (const word of paragraph.split(/\s+/).filter((item) => item !== "")) {
      if (current === "") {
        current = word;
      } else if (byteLength(word) <= limit && byteLength(current) + 1 + byteLength(word) <= limit) {
        current += ` ${word}`;
      } else {
        lines.push(current);
        current = word;
      }
    }
    if (current !== "") lines.push(current);
  }
  if (lines.length > maxLines) {
    lines.length = maxLines;
    const last = lines[lines.length - 1];
    lines[lines.length - 1] = `${[...last].slice(0, limit - 1).join("")}…`;
  }
  return lines;
}

export function wrapsTruncated(text, maxWidth, size, maxLines) {
  return wrapLines(text, maxWidth, size, Infinity).length > maxLines;
}

export function lineTruncated(line, maxWidth, size) {
  return charCount(String(line ?? "").trim()) > maxChars(maxWidth, size);
}

// Mirrors `text::truncate_chars`.
export function truncateChars(text, limit) {
  if (limit < 4 || charCount(text) <= limit) return text;
  return `${[...text].slice(0, limit - 1).join("")}…`;
}

// Mirrors `TextBlock` (role, text, size, fit = {wrap: {maxWidth, maxLines}} | {chars: n}).
export function textBlockLines(block) {
  if (block.fit.wrap) {
    return wrapLines(block.text, block.fit.wrap.maxWidth, block.size, block.fit.wrap.maxLines);
  }
  if (String(block.text).trim() === "") return [];
  return [truncateChars(block.text, block.fit.chars.maxChars)];
}

export function textBlockTruncated(block) {
  if (block.fit.wrap) {
    return wrapsTruncated(block.text, block.fit.wrap.maxWidth, block.size, block.fit.wrap.maxLines);
  }
  const limit = block.fit.chars.maxChars;
  return limit >= 4 && charCount(block.text) > limit;
}

function wrapBlock(role, text, size, maxWidth, maxLines) {
  return { role, text, size, fit: { wrap: { maxWidth, maxLines } } };
}

function charsBlock(role, text, size, limit) {
  return { role, text, size, fit: { chars: { maxChars: limit } } };
}

function cells(lines) {
  return (lines || []).map((s) => String(s ?? "").trim()).filter((s) => s !== "");
}

function perChar(width, px) {
  return Math.max(Math.floor(width / px), 4);
}

// Mirrors `text::text_blocks` (same per-kind table).
export function textBlocks(el, width) {
  const w = Number(width);
  const h = Number(el.height);
  const name = String(el.name ?? "");
  const kind = el.kind;
  const out = [];
  const nameBlock = (size, maxWidth, maxLines) => wrapBlock("name", name, size, maxWidth, maxLines);
  const stereo = el.stereotype === undefined || el.stereotype === null ? "" : String(el.stereotype);
  if (kind === "architecture_boundary" || kind === "graph_group") {
    out.push(nameBlock(14.5, Math.min(w - 32, 420), 2));
  } else if (kind === "system_boundary") {
    out.push(nameBlock(15, Math.min(w - 32, 420), 2));
  } else if (kind === "state_region") {
    if (name.trim() !== "") out.push(charsBlock("name", name, 10.5, 40));
  } else if (kind === "fragment") {
    if (name.trim() !== "" && !el.parent) out.push(charsBlock("name", name, 11, 44));
    for (const branch of cells(el.attributes)) out.push(charsBlock("branch", branch, 10.5, 48));
  } else if (kind === "timing_lifeline") {
    const labelW = Math.min(Math.max(w * 0.26, 84), 140);
    out.push(nameBlock(12.5, labelW - 24, 2));
  } else if (kind === "timing_state") {
    out.push(nameBlock(12, w - 14, 2));
  } else if (LIFELINE_KINDS.has(kind)) {
    if (kind === "actor_lifeline") {
      out.push(nameBlock(12.5, w - 4, 2));
    } else {
      const hasStereo = stereo.trim() !== ""
        || kind === "boundary_lifeline" || kind === "control_lifeline" || kind === "entity_lifeline";
      if (hasStereo) out.push(nameBlock(12.5, w - 14, 1));
      else out.push(nameBlock(13, w - 14, 2));
    }
  } else if (kind === "note") {
    out.push(nameBlock(12, w - 22, 4));
  } else if (kind === "package" || kind === "profile") {
    out.push(nameBlock(13.5, w - 24, 2));
  } else if (kind === "actor") {
    out.push(nameBlock(12.5, w - 4, 2));
  } else if (kind === "use_case") {
    out.push(nameBlock(12.5, w * 0.72, 3));
  } else if (kind === "decision_node" || kind === "merge_node" || kind === "choice_pseudo") {
    out.push(nameBlock(11, w * 0.55, 2));
  } else if (kind === "action" || kind === "send_signal" || kind === "accept_event") {
    out.push(nameBlock(12.5, w - 26, 3));
  } else if (kind === "object_node") {
    out.push(nameBlock(12.5, w - 20, 2));
  } else if (kind === "interaction_use") {
    out.push(nameBlock(12.5, w - 22, 2));
  } else if (kind === "dfd_process") {
    out.push(nameBlock(12.5, w * 0.68, 3));
  } else if (kind === "dfd_data_store") {
    out.push(nameBlock(12.5, w - 40, 2));
  } else if (kind === "dfd_external_entity" || kind === "dag_input" || kind === "dag_node" || kind === "dag_output") {
    out.push(nameBlock(12.5, w - 20, 2));
  } else if (kind === "graph_node") {
    out.push(nameBlock(12.5, w * 0.68, 3));
  } else if (kind === "state" || kind === "composite_state") {
    const attrs = cells(el.attributes);
    if (kind === "composite_state" || attrs.length > 0 || stereo.trim() !== "") {
      out.push(nameBlock(13, w - 24, 1));
      const limit = perChar(w - 24, 6.4);
      for (const attr of attrs) out.push(charsBlock("attribute", attr, 11.5, limit));
    } else {
      out.push(nameBlock(13, w - 22, 2));
    }
  } else if (CARD_KINDS.has(kind)) {
    out.push(nameBlock(13.5, w - 22, 1));
    const limit = perChar(w - 24, 6.6);
    for (const attr of cells(el.attributes)) out.push(charsBlock("attribute", attr, 12, limit));
    if (kind !== "enum") {
      for (const method of cells(el.methods)) out.push(charsBlock("operation", method, 12, limit));
    }
  } else if (kind === "node" || kind === "device" || kind === "execution_environment" || kind === "container" || kind === "process") {
    const d = Math.min(13, w / 6, h / 6);
    out.push(nameBlock(13.5, w - d - 22, 2));
  } else if (kind === "component") {
    out.push(nameBlock(13.5, w - 54, 2));
  } else if (kind === "provided_interface" || kind === "required_interface") {
    out.push(nameBlock(11.5, w - 6, 2));
  } else if (kind === "port") {
    out.push(nameBlock(11, w - 4, 2));
  } else {
    out.push(nameBlock(13, w - 22, 2));
  }
  return out;
}

const CARD_KINDS = new Set([
  "class", "interface", "abstract_class", "enum", "object", "stereotype", "metaclass",
  "c4_person", "c4_system", "c4_external_system", "c4_container", "c4_component", "c4_code", "c4_database",
]);

// Rendered lines of the element name (first "name" block), or empty.
export function nameLines(el) {
  const block = textBlocks(el, el.width).find((b) => b.role === "name");
  return block ? textBlockLines(block) : [];
}

// Roles of the blocks the renderer cuts with an ellipsis, in order, unique.
export function truncatedRoles(el, width) {
  const roles = [];
  for (const block of textBlocks(el, width)) {
    if (textBlockTruncated(block) && !roles.includes(block.role)) roles.push(block.role);
  }
  return roles;
}

// Rendered lines of every block with `role`, in drawing order.
export function blockLines(el, role) {
  return textBlocks(el, el.width).filter((b) => b.role === role).flatMap(textBlockLines);
}

const DEFAULT_RELATIONSHIP_LABELS = Object.freeze({
  usage: "«use»",
  import: "«import»",
  access: "«access»",
  merge: "«merge»",
  include: "«include»",
  extend: "«extend»",
  deployment: "«deploy»",
  manifest: "«manifest»",
  extension: "«extension»",
  exception_handler: "«exception»",
  interface_provided: "«provided»",
  interface_required: "«required»",
});

export function defaultRelationshipLabel(kind) {
  return Object.prototype.hasOwnProperty.call(DEFAULT_RELATIONSHIP_LABELS, kind)
    ? DEFAULT_RELATIONSHIP_LABELS[kind]
    : null;
}

// Appends the technology, protocol and direction props to `base`.
export function relationshipLabelWithBase(rel, base) {
  const props = rel.props || {};
  const prop = (key) => {
    const value = props[key];
    if (value === undefined || value === null) return "";
    return String(value).trim();
  };
  let label = String(base ?? "").trim();
  const technology = prop("technology");
  if (technology && rel.kind === "c4_uses") {
    label = label === "" ? `[${technology}]` : `${label} [${technology}]`;
  }
  const protocol = prop("protocol");
  if (protocol && !label.includes(protocol)) {
    label = label === "" ? protocol : `${label} [${protocol}]`;
  }
  const direction = prop("direction");
  if (direction === "bidirectional" && !label.toLowerCase().includes("bidirectional")) {
    label = label === "" ? "bidirectional" : `${label} [bidirectional]`;
  }
  return label;
}

// Text drawn on a relationship: its label (or the kind default) plus the
// protocol, technology and direction annotations.
export function relationshipLabel(rel) {
  const own = rel.label;
  const base = own !== undefined && own !== null && String(own).trim() !== ""
    ? String(own)
    : (defaultRelationshipLabel(rel.kind) ?? "");
  return relationshipLabelWithBase(rel, base);
}

const AUTO_SIZE_LIMIT = 900;

// Plain anchor of a relationship label: the midpoint of the polyline, lifted
// 9 units above the line. Fallback of relationshipLabelAnchors.
export function relationshipLabelMidpoint(points) {
  if (!points.length) return { x: 0, y: 0 };
  const first = points[0];
  let total = 0;
  for (let i = 1; i < points.length; i++) total += segmentLength(points[i - 1], points[i]);
  let remaining = total / 2;
  for (let i = 1; i < points.length; i++) {
    const a = points[i - 1];
    const b = points[i];
    const len = segmentLength(a, b);
    if (remaining <= len || len === 0) {
      const t = len > 0 ? Math.min(Math.max(remaining / len, 0), 1) : 0;
      return { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t - 9 };
    }
    remaining -= len;
  }
  return first;
}

// Fractions along a segment tried for a label, in order.
const LABEL_T_STEPS = [0.5, 0.25, 0.75];

// Candidate anchors for one polyline, most preferred first (see label_candidates).
function labelCandidates(points, w) {
  const lens = [];
  for (let i = 0; i + 1 < points.length; i++) lens.push(segmentLength(points[i], points[i + 1]));
  const total = lens.reduce((sum, len) => sum + len, 0);
  const order = [];
  let start = 0;
  lens.forEach((len, i) => {
    if (len > 0) order.push([Math.abs(start + len / 2 - total / 2), i]);
    start += len;
  });
  order.sort((a, b) => (a[0] - b[0]) || (a[1] - b[1]));
  const side = w / 2 + 8;
  const out = [];
  for (const [, i] of order) {
    const p = points[i];
    const q = points[i + 1];
    for (const t of LABEL_T_STEPS) {
      const m = lerpPoint(p, q, t);
      for (const [dx, dy] of [[0, -9], [0, 16.2], [side, 4], [-side, 4]]) {
        out.push({ x: m.x + dx, y: m.y + dy });
      }
    }
  }
  return out;
}

// Estimated box of a relationship label drawn at `anchor`.
export function labelBox(text, anchor) {
  const size = LABEL_FONT_SIZE;
  const w = textWidth(text, size);
  return {
    x: anchor.x - w / 2 - 2,
    y: anchor.y - size * 0.9 - 2,
    w: w + 4,
    h: blockHeight(1, size) + 4,
  };
}

// Deterministic label anchors for every drawn relationship label (Map id -> point).
export function relationshipLabelAnchors(diagram) {
  const routed = [];
  for (const rel of diagram.relationships || []) {
    if (diagram.kind === "sequence" && isMessage(rel)) continue;
    const points = relationshipPoints(diagram, rel);
    if (points.length >= 2) routed.push([rel, points]);
  }
  return labelAnchorsFor(diagram, routed);
}

export function labelAnchorsFor(diagram, routed) {
  const sorted = [...routed].sort((a, b) => (a[0].id < b[0].id ? -1 : a[0].id > b[0].id ? 1 : 0));
  const rects = (diagram.elements || [])
    .filter((el) => !isExemptElement(el) && finite(el.x) && finite(el.y) && finite(el.width) && finite(el.height))
    .map((el) => ({ el, rect: rectOf(el) }));
  const placed = [];
  const anchors = new Map();
  for (const [rel, points] of sorted) {
    const text = relationshipLabel(rel);
    if (text.trim() === "") continue;
    const blockers = rects
      .filter(({ el }) => !isAncestorElement(diagram, el.id, rel.from) && !isAncestorElement(diagram, el.id, rel.to))
      .map(({ rect }) => rect);
    const free = (anchor) => {
      const boxed = labelBox(text, anchor);
      return !blockers.concat(placed).some((other) => rectRelation(boxed, other).overlap);
    };
    const anchor = labelCandidates(points, textWidth(text, LABEL_FONT_SIZE)).find(free)
      ?? relationshipLabelMidpoint(points);
    placed.push(labelBox(text, anchor));
    anchors.set(rel.id, anchor);
  }
  return anchors;
}

// Names the kinds of text of `element` that the renderer cuts with an ellipsis.
function truncationDetail(element) {
  const roles = truncatedRoles(element, element.width);
  return roles.length ? roles.join(", ") : null;
}

// Smallest width (from start, never above AUTO_SIZE_LIMIT) without truncated text.
export function requiredWidth(element, startWidth) {
  let width = Math.ceil(Math.max(startWidth, 1));
  while (width < AUTO_SIZE_LIMIT && truncatedRoles(element, width).length > 0) width += 4;
  return Math.min(width, AUTO_SIZE_LIMIT);
}

export function checkLayout(diagram, options = DEFAULT_LAYOUT_OPTIONS) {
  const opts = normalizeLayoutOptions(options);
  const issues = [];
  const elements = diagram.elements || [];
  const relationships = diagram.relationships || [];
  const active = elements.filter((el) =>
    !isExemptElement(el) && finite(el.x) && finite(el.y) && finite(el.width) && finite(el.height));

  for (let i = 0; i < active.length; i++) {
    for (let j = i + 1; j < active.length; j++) {
      const a = active[i];
      const b = active[j];
      const relation = rectRelation(rectOf(a), rectOf(b));
      if (relation.overlap) {
        issues.push(makeIssue("node_overlap",
          `elements \`${a.id}\` (${a.name}) and \`${b.id}\` (${b.name}) overlap`,
          [a.id, b.id]));
      } else if (relation.distance < opts.nodeNode) {
        issues.push(makeIssue("node_too_close",
          `elements \`${a.id}\` and \`${b.id}\` are ${relation.distance.toFixed(1)} apart (minimum ${opts.nodeNode.toFixed(1)})`,
          [a.id, b.id]));
      }
    }
  }

  const routed = [];
  for (const rel of relationships) {
    if (diagram.kind === "sequence" && isMessage(rel)) continue;
    const points = relationshipPoints(diagram, rel);
    if (points.length >= 2) routed.push([rel, points]);
  }

  // Node / edge: crossing an outline is a through-node problem, staying inside
  // the node_edge clearance is a near-node problem.
  for (const [rel, points] of routed) {
    const segments = segmentsOf(points);
    if (!segments.length) continue;
    for (const element of active) {
      if (element.id === rel.from || element.id === rel.to) continue;
      if (isAncestorElement(diagram, element.id, rel.from) || isAncestorElement(diagram, element.id, rel.to)) continue;
      const outline = rectOf(element);
      if (segments.some(([a, b]) => segmentIntersectsRect(a, b, outline))) {
        issues.push(makeIssue("edge_through_node",
          `relationship \`${rel.id}\` passes through element \`${element.id}\``,
          [element.id], [rel.id]));
        continue;
      }
      const zone = inflateRect(outline, opts.nodeEdge);
      if (segments.some(([a, b]) => segmentIntersectsRect(a, b, zone))) {
        issues.push(makeIssue("edge_near_node",
          `relationship \`${rel.id}\` is closer than ${opts.nodeEdge.toFixed(1)} to element \`${element.id}\``,
          [element.id], [rel.id]));
      }
    }
  }

  // Text fit: any name, stereotype or compartment line the renderer would cut.
  for (const element of active) {
    const detail = truncationDetail(element);
    if (detail !== null) {
      issues.push(makeIssue("text_truncated",
        `element \`${element.id}\` has truncated text (${detail})`,
        [element.id]));
    }
  }

  // Relationship labels: boxes must not collide with each other or with an
  // unrelated element.
  const anchors = labelAnchorsFor(diagram, routed);
  const labels = [];
  for (const [rel] of routed) {
    const anchor = anchors.get(rel.id);
    if (!anchor) continue;
    labels.push([rel, labelBox(relationshipLabel(rel), anchor)]);
  }
  for (let i = 0; i < labels.length; i++) {
    for (let j = i + 1; j < labels.length; j++) {
      const [ra, a] = labels[i];
      const [rb, b] = labels[j];
      if (rectRelation(a, b).overlap) {
        issues.push(makeIssue("label_overlap",
          `labels of relationships \`${ra.id}\` and \`${rb.id}\` overlap`,
          [], [ra.id, rb.id]));
      }
    }
  }
  for (const [rel, label] of labels) {
    for (const element of active) {
      if (isAncestorElement(diagram, element.id, rel.from) || isAncestorElement(diagram, element.id, rel.to)) continue;
      if (rectRelation(label, rectOf(element)).overlap) {
        issues.push(makeIssue("label_over_node",
          `label of relationship \`${rel.id}\` overlaps element \`${element.id}\``,
          [element.id], [rel.id]));
      }
    }
  }

  // Edge / edge: overlap, closeness and crossings. Edges sharing an endpoint
  // are compared too, ignoring the stretch within node_edge of the shared node.
  for (let i = 0; i < routed.length; i++) {
    for (let j = i + 1; j < routed.length; j++) {
      const [ra, pa] = routed[i];
      const [rb, pb] = routed[j];
      const zones = sharedEndpointZones(diagram, [ra.from, ra.to], [rb.from, rb.to], opts);
      const segA = trimmedSegments(pa, zones);
      const segB = trimmedSegments(pb, zones);
      let reported = false;
      for (const [a1, a2] of segA) {
        for (const [b1, b2] of segB) {
          if (reported) break;
          const violation = parallelSegmentViolation(a1, a2, b1, b2, opts.edgeEdge);
          if (violation) {
            if (violation.overlap) {
              issues.push(makeIssue("edge_overlap",
                `relationships \`${ra.id}\` and \`${rb.id}\` overlap along the same route`,
                [], [ra.id, rb.id]));
            } else {
              issues.push(makeIssue("edge_too_close",
                `relationships \`${ra.id}\` and \`${rb.id}\` run ${violation.distance.toFixed(1)} apart (minimum ${opts.edgeEdge.toFixed(1)})`,
                [], [ra.id, rb.id]));
            }
            reported = true;
          }
        }
      }
      let crossings = 0;
      for (const [a1, a2] of segA) {
        for (const [b1, b2] of segB) {
          if (segmentsCross(a1, a2, b1, b2)) crossings += 1;
        }
      }
      if (crossings > 0) {
        issues.push(makeIssue("edge_crossing",
          `relationships \`${ra.id}\` and \`${rb.id}\` cross ${crossings} time(s)`,
          [], [ra.id, rb.id]));
      }
    }
  }

  if (opts.includeIsolated) {
    for (const element of active) {
      const connected = relationships.some((rel) => rel.from === element.id || rel.to === element.id);
      if (!connected && !containsOtherElement(diagram, element)) {
        issues.push(makeIssue("isolated_element",
          `element \`${element.id}\` (${element.name}) has no relationships`,
          [element.id]));
      }
    }
  }
  return issues;
}

export function isolatedElements(diagram) {
  const relationships = diagram.relationships || [];
  return (diagram.elements || []).filter((element) =>
    !BACK_KINDS.has(element.kind) &&
    !element.parent &&
    element.kind !== "port" &&
    !containsOtherElement(diagram, element) &&
    !relationships.some((rel) => rel.from === element.id || rel.to === element.id));
}

// Penalty for each parallel overlap or closeness with an already routed edge.
const ROUTE_PARALLEL_PENALTY = 400;
// Penalty for each crossing with an already routed edge.
const ROUTE_CROSSING_PENALTY = 60;
// Penalty for each bend of a route.
const ROUTE_BEND_PENALTY = 12;
// A route through a hint point wins while it costs at most this factor of the
// unconstrained best route.
const ROUTE_HINT_FACTOR = 1.5;
// Fractions of a side offered as candidate ports, centre first.
const PORT_FRACTIONS = [0.5, 1 / 3, 2 / 3];
const ROUTE_EXPANSION_LIMIT = 40000;

const DIR_RIGHT = 0;
const DIR_DOWN = 1;
const DIR_LEFT = 2;
const DIR_UP = 3;
const SIDES = ["left", "right", "top", "bottom"];

function outwardDir(side) {
  switch (side) {
    case "left": return DIR_LEFT;
    case "right": return DIR_RIGHT;
    case "top": return DIR_UP;
    default: return DIR_DOWN;
  }
}

// Shapes whose outline is not the bounding rectangle keep midpoint ports.
function isPlainRect(element) {
  return !["decision_node", "merge_node", "actor"].includes(element.kind);
}

function sidePoint(element, side) {
  const rect = rectOf(element);
  const center = rectCenter(rect);
  let anchorY = center.y;
  const anchorX = center.x;
  if (element.kind === "actor") {
    const boxH = Math.min(rect.h, 72);
    anchorY = rect.y + 12 + boxH / 2;
  }
  const farW = Math.max(rect.w, 100) * 10 + 1000;
  const farH = Math.max(rect.h, 100) * 10 + 1000;
  switch (side) {
    case "left": return anchorPoint(element, { x: anchorX - farW, y: anchorY });
    case "right": return anchorPoint(element, { x: anchorX + farW, y: anchorY });
    case "top": return anchorPoint(element, { x: anchorX, y: anchorY - farH });
    default: return anchorPoint(element, { x: anchorX, y: anchorY + farH });
  }
}

// Candidate ports of an element. Plain rectangles offer the centre and the
// thirds of every side so several relationships can leave one node without
// sharing a single point.
function elementPorts(element) {
  if (!isPlainRect(element)) {
    return SIDES.map((side) => [side, sidePoint(element, side)]);
  }
  const rect = rectOf(element);
  const ports = [];
  for (const side of SIDES) {
    for (const fraction of PORT_FRACTIONS) {
      let point;
      if (side === "left") point = { x: rect.x, y: rect.y + rect.h * fraction };
      else if (side === "right") point = { x: rectRight(rect), y: rect.y + rect.h * fraction };
      else if (side === "top") point = { x: rect.x + rect.w * fraction, y: rect.y };
      else point = { x: rect.x + rect.w * fraction, y: rectBottom(rect) };
      ports.push([side, point]);
    }
  }
  return ports;
}

// One end of a route. `anchors` are [outwardDir, point] candidates: a route
// leaves an anchor along its outward direction and arrives moving against it.
// `rect` is the outline the route must not re-enter (null for hint points).
function terminalOfElement(element) {
  return {
    anchors: elementPorts(element).map(([side, point]) => [outwardDir(side), point]),
    rect: rectOf(element),
  };
}

// A fixed point used as a bend of a hint route: entered and left from any
// direction.
function terminalOfPoint(point) {
  return {
    anchors: [0, 1, 2, 3].map((dir) => [dir, point]),
    rect: null,
  };
}

function stepPoint(point, dir, distance) {
  switch (dir) {
    case DIR_RIGHT: return { x: point.x + distance, y: point.y };
    case DIR_LEFT: return { x: point.x - distance, y: point.y };
    case DIR_DOWN: return { x: point.x, y: point.y + distance };
    default: return { x: point.x, y: point.y - distance };
  }
}

function shrinkRect(rect) {
  if (rect.w > 4 && rect.h > 4) {
    return { x: rect.x + 2, y: rect.y + 2, w: rect.w - 4, h: rect.h - 4 };
  }
  return null;
}

function simplifyPath(points) {
  const dedup = [];
  for (const point of points) {
    const last = dedup[dedup.length - 1];
    if (last && Math.abs(last.x - point.x) < 0.01 && Math.abs(last.y - point.y) < 0.01) continue;
    dedup.push(point);
  }
  if (dedup.length <= 2) return dedup;
  const out = [dedup[0]];
  for (let index = 1; index < dedup.length - 1; index++) {
    const prev = out[out.length - 1];
    const current = dedup[index];
    const next = dedup[index + 1];
    const collinear = (Math.abs(prev.x - current.x) < 0.01 && Math.abs(current.x - next.x) < 0.01)
      || (Math.abs(prev.y - current.y) < 0.01 && Math.abs(current.y - next.y) < 0.01);
    if (!collinear) out.push(current);
  }
  out.push(dedup[dedup.length - 1]);
  return out;
}

// Penalty-free overlap threshold used by the router (the checker uses 4).
const ROUTE_MIN_OVERLAP = 0.5;
// Routed segments farther than this from the terminals add no grid lines.
const ROUTE_CORRIDOR = 256;
// Edge length of the buckets of the spatial indexes.
const INDEX_CELL = 128;

// Bucket index over bounding boxes: queries return candidate ids in sorted
// order, so every consumer is deterministic.
class BoxIndex {
  constructor() { this.buckets = new Map(); }

  static cells(minX, minY, maxX, maxY) {
    return [
      Math.floor(minX / INDEX_CELL),
      Math.floor(minY / INDEX_CELL),
      Math.floor(maxX / INDEX_CELL),
      Math.floor(maxY / INDEX_CELL),
    ];
  }

  insert(id, minX, minY, maxX, maxY) {
    const [x0, y0, x1, y1] = BoxIndex.cells(minX, minY, maxX, maxY);
    for (let cx = x0; cx <= x1; cx++) {
      for (let cy = y0; cy <= y1; cy++) {
        const key = `${cx},${cy}`;
        let bucket = this.buckets.get(key);
        if (!bucket) {
          bucket = [];
          this.buckets.set(key, bucket);
        }
        bucket.push(id);
      }
    }
  }

  query(minX, minY, maxX, maxY) {
    const [x0, y0, x1, y1] = BoxIndex.cells(minX, minY, maxX, maxY);
    const out = [];
    for (let cx = x0; cx <= x1; cx++) {
      for (let cy = y0; cy <= y1; cy++) {
        const bucket = this.buckets.get(`${cx},${cy}`);
        if (bucket) for (const id of bucket) out.push(id);
      }
    }
    out.sort((a, b) => a - b);
    return out.filter((id, index) => index === 0 || id !== out[index - 1]);
  }
}

// Obstacle and routed-segment structures built once and reused by every route
// of a batch. Routed segments are indexed spatially and updated as
// relationships are re-routed.
class RoutingContext {
  constructor(diagram, options) {
    const checkMargin = options.nodeEdge + 0.25;
    const gridMargin = options.nodeEdge + 1;
    this.nodeEdge = options.nodeEdge;
    this.elementSlot = new Map();
    this.elementRects = [];
    this.obstacles = [];
    this.obstacleIndex = new BoxIndex();
    this.obstacleXs = [];
    this.obstacleYs = [];
    (diagram.elements || []).forEach((element, slot) => {
      if (!this.elementSlot.has(element.id)) this.elementSlot.set(element.id, slot);
      const rect = rectOf(element);
      this.elementRects.push(rect);
      const usable = !isExemptElement(element)
        && finite(element.x) && finite(element.y) && finite(element.width) && finite(element.height);
      if (usable) {
        const inflated = inflateRect(rect, checkMargin);
        this.obstacleIndex.insert(slot, inflated.x, inflated.y, rectRight(inflated), rectBottom(inflated));
        this.obstacles.push(inflated);
        const grid = inflateRect(rect, gridMargin);
        this.obstacleXs.push(grid.x, rectRight(grid));
        this.obstacleYs.push(grid.y, rectBottom(grid));
      } else {
        this.obstacles.push(null);
      }
    });
    this.relSlot = new Map();
    this.relsOfElement = new Map();
    (diagram.relationships || []).forEach((rel, slot) => {
      if (!this.relSlot.has(rel.id)) this.relSlot.set(rel.id, slot);
      if (!this.relsOfElement.has(rel.from)) this.relsOfElement.set(rel.from, []);
      this.relsOfElement.get(rel.from).push(slot);
      if (rel.to !== rel.from) {
        if (!this.relsOfElement.has(rel.to)) this.relsOfElement.set(rel.to, []);
        this.relsOfElement.get(rel.to).push(slot);
      }
    });
    this.segments = [];
    this.relSegments = (diagram.relationships || []).map(() => []);
    this.segmentIndex = new BoxIndex();
  }

  // Context that already sees the stored route of every relationship.
  static withAllRoutes(diagram, options) {
    const ctx = new RoutingContext(diagram, options);
    for (let slot = 0; slot < (diagram.relationships || []).length; slot++) ctx.refreshRel(diagram, slot);
    return ctx;
  }

  // Replaces the indexed segments of one relationship by its current route.
  refreshRel(diagram, slot) {
    for (const id of this.relSegments[slot]) this.segments[id].alive = false;
    this.relSegments[slot] = [];
    const points = relationshipPoints(diagram, diagram.relationships[slot]);
    if (points.length < 2) return;
    for (const [a, b] of segmentsOf(points)) {
      const id = this.segments.length;
      this.segments.push({ rel: slot, a, b, alive: true });
      this.relSegments[slot].push(id);
      this.segmentIndex.insert(id, Math.min(a.x, b.x), Math.min(a.y, b.y), Math.max(a.x, b.x), Math.max(a.y, b.y));
    }
  }

  queryFor(diagram, slot) {
    const rel = diagram.relationships[slot];
    const excluded = [];
    for (const end of [rel.from, rel.to]) {
      let cursor = end;
      let guard = 0;
      for (;;) {
        const index = this.elementSlot.get(cursor);
        if (index !== undefined && !excluded.includes(index)) excluded.push(index);
        guard += 1;
        const element = elementById(diagram, cursor);
        const parent = element ? element.parent : null;
        if (!parent) break;
        if (guard > (diagram.elements || []).length) break;
        cursor = parent;
      }
    }
    const zones = new Map();
    const ends = [rel.from, rel.to];
    ends.forEach((end, position) => {
      if (position === 1 && ends[0] === ends[1]) return;
      for (const other of this.relsOfElement.get(end) || []) {
        if (other === slot) continue;
        const index = this.elementSlot.get(end);
        if (index === undefined) continue;
        const zone = inflateRect(this.elementRects[index], this.nodeEdge);
        if (!zones.has(other)) zones.set(other, []);
        zones.get(other).push(zone);
      }
    });
    return { rel: slot, excluded, zones };
  }

  hitsObstacle(query, a, b) {
    const candidates = this.obstacleIndex.query(
      Math.min(a.x, b.x), Math.min(a.y, b.y), Math.max(a.x, b.x), Math.max(a.y, b.y));
    return candidates.some((slot) => !query.excluded.includes(slot)
      && this.obstacles[slot] !== null
      && segmentIntersectsRect(a, b, this.obstacles[slot]));
  }

  // Penalty for a candidate move against the indexed routes, using the
  // checker's rules: the stretch within node_edge of a shared node is ignored,
  // parallel overlap or closeness costs ROUTE_PARALLEL_PENALTY and a crossing
  // ROUTE_CROSSING_PENALTY.
  penalty(query, a, b, margin) {
    const candidates = this.segmentIndex.query(
      Math.min(a.x, b.x) - margin, Math.min(a.y, b.y) - margin,
      Math.max(a.x, b.x) + margin, Math.max(a.y, b.y) + margin);
    let total = 0;
    for (const id of candidates) {
      const segment = this.segments[id];
      if (!segment.alive || segment.rel === query.rel) continue;
      const zones = query.zones.get(segment.rel) || [];
      const mine = trimmedSegments([a, b], zones);
      const theirs = trimmedSegments([segment.a, segment.b], zones);
      let parallel = false;
      let crossing = false;
      for (const [p, q] of mine) {
        for (const [c, d] of theirs) {
          if (parallelSegmentViolation(p, q, c, d, margin, ROUTE_MIN_OVERLAP)) parallel = true;
          else if (segmentsCross(p, q, c, d)) crossing = true;
        }
      }
      if (parallel) total += ROUTE_PARALLEL_PENALTY;
      else if (crossing) total += ROUTE_CROSSING_PENALTY;
    }
    return total;
  }
}

// Index of the first grid coordinate within 0.05 of `value`, or -1 (binary
// search, the same partition as the Rust router).
function coordIndex(coords, value) {
  let lo = 0;
  let hi = coords.length;
  const bound = value - 0.05;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (coords[mid] < bound) lo = mid + 1;
    else hi = mid;
  }
  if (lo < coords.length && Math.abs(coords[lo] - value) < 0.05) return lo;
  return -1;
}

function nextCoordIndex(ix, iy, dir, nx, ny) {
  if (dir === DIR_RIGHT && ix + 1 < nx) return [ix + 1, iy];
  if (dir === DIR_LEFT && ix > 0) return [ix - 1, iy];
  if (dir === DIR_DOWN && iy + 1 < ny) return [ix, iy + 1];
  if (dir === DIR_UP && iy > 0) return [ix, iy - 1];
  return null;
}

// Binary min-heap ordered by (f, deepest g first, state), the same pop order as the Rust
// router's BinaryHeap with its reversed Ord.
class RouteHeap {
  constructor() { this.items = []; }

  static less(a, b) {
    if (a.f !== b.f) return a.f < b.f;
    if (a.g !== b.g) return a.g > b.g;
    return a.state < b.state;
  }

  push(item) {
    const items = this.items;
    items.push(item);
    let index = items.length - 1;
    while (index > 0) {
      const parent = (index - 1) >> 1;
      if (!RouteHeap.less(items[index], items[parent])) break;
      [items[index], items[parent]] = [items[parent], items[index]];
      index = parent;
    }
  }

  pop() {
    const items = this.items;
    if (!items.length) return undefined;
    const top = items[0];
    const last = items.pop();
    if (items.length) {
      items[0] = last;
      let index = 0;
      for (;;) {
        const left = index * 2 + 1;
        const right = left + 1;
        let best = index;
        if (left < items.length && RouteHeap.less(items[left], items[best])) best = left;
        if (right < items.length && RouteHeap.less(items[right], items[best])) best = right;
        if (best === index) break;
        [items[index], items[best]] = [items[best], items[index]];
        index = best;
      }
    }
    return top;
  }

  get size() { return this.items.length; }
}

// Dedupe of a sorted coordinate list: a value within 0.05 of the last kept one
// is dropped (same semantics as Vec::dedup_by in the Rust router).
function dedupCoords(values) {
  const out = [];
  for (const value of values) {
    if (out.length && Math.abs(value - out[out.length - 1]) < 0.05) continue;
    out.push(value);
  }
  return out;
}

// Cost-driven orthogonal router: A* over a sparse grid of cell-and-direction
// states (grid lines come from obstacle outlines, ports and routed segments).
// Obstacles (inflated by node_edge) are forbidden; parallel closeness and
// crossings with the routes indexed in `ctx` are penalised with the checker's
// own rules.
function routeTerminals(source, target, ctx, query, options) {
  const gridMargin = options.nodeEdge + 1;
  const edgeGridGap = options.edgeEdge + 2;
  const edgeCheckMargin = options.edgeEdge + 1;

  const sourceShrunk = source.rect ? shrinkRect(source.rect) : null;
  const targetShrunk = target.rect ? shrinkRect(target.rect) : null;
  const hits = (a, b) => {
    if (ctx.hitsObstacle(query, a, b)) return true;
    if (sourceShrunk && segmentIntersectsRect(a, b, sourceShrunk)) return true;
    if (targetShrunk && segmentIntersectsRect(a, b, targetShrunk)) return true;
    return false;
  };

  let xs = ctx.obstacleXs.slice();
  let ys = ctx.obstacleYs.slice();
  for (const terminal of [source, target]) {
    for (const [dir, point] of terminal.anchors) {
      xs.push(point.x);
      ys.push(point.y);
      const beyond = stepPoint(point, dir, gridMargin);
      xs.push(beyond.x);
      ys.push(beyond.y);
    }
    if (terminal.rect) {
      xs.push(terminal.rect.x, rectRight(terminal.rect));
      ys.push(terminal.rect.y, rectBottom(terminal.rect));
    }
  }
  // Routed segments contribute grid lines only near the route: far from it the
  // obstacle outlines already offer every detour.
  let corridor = [Infinity, Infinity, -Infinity, -Infinity];
  for (const terminal of [source, target]) {
    for (const [, point] of terminal.anchors) {
      corridor = [
        Math.min(corridor[0], point.x),
        Math.min(corridor[1], point.y),
        Math.max(corridor[2], point.x),
        Math.max(corridor[3], point.y),
      ];
    }
  }
  corridor = [
    corridor[0] - ROUTE_CORRIDOR,
    corridor[1] - ROUTE_CORRIDOR,
    corridor[2] + ROUTE_CORRIDOR,
    corridor[3] + ROUTE_CORRIDOR,
  ];
  ctx.relSegments.forEach((ids, slot) => {
    if (slot === query.rel) return;
    for (const id of ids) {
      const { a, b } = ctx.segments[id];
      if (Math.max(a.x, b.x) < corridor[0] || Math.min(a.x, b.x) > corridor[2]
        || Math.max(a.y, b.y) < corridor[1] || Math.min(a.y, b.y) > corridor[3]) {
        continue;
      }
      xs.push(a.x, b.x);
      ys.push(a.y, b.y);
      if (Math.abs(a.y - b.y) < 0.5) {
        ys.push(a.y - edgeGridGap, a.y + edgeGridGap);
      } else if (Math.abs(a.x - b.x) < 0.5) {
        xs.push(a.x - edgeGridGap, a.x + edgeGridGap);
      }
    }
  });
  // Bounds around everything so routing around the outside is always possible.
  let minX = Infinity;
  let maxX = -Infinity;
  let minY = Infinity;
  let maxY = -Infinity;
  for (const value of xs) {
    if (value < minX) minX = value;
    if (value > maxX) maxX = value;
  }
  for (const value of ys) {
    if (value < minY) minY = value;
    if (value > maxY) maxY = value;
  }
  if (!Number.isFinite(minX) || !Number.isFinite(maxX) || !Number.isFinite(minY) || !Number.isFinite(maxY)) {
    return null;
  }
  const outer = gridMargin * 2 + edgeGridGap;
  xs.push(minX - outer, maxX + outer);
  ys.push(minY - outer, maxY + outer);
  xs = dedupCoords(xs.sort((a, b) => a - b));
  ys = dedupCoords(ys.sort((a, b) => a - b));
  const nx = xs.length;
  const ny = ys.length;
  // State index layout: ((ix * ny + iy) * 4 + dir).
  const stateOf = (ix, iy, dir) => (ix * ny + iy) * 4 + dir;

  // A target is reached when the route arrives at its anchor moving against
  // the anchor's outward direction.
  const targetCells = [];
  target.anchors.forEach(([dir, point], anchor) => {
    const ix = coordIndex(xs, point.x);
    const iy = coordIndex(ys, point.y);
    if (ix < 0 || iy < 0) return;
    // The last move runs from the neighbouring grid line to the anchor; when
    // that is blocked the anchor can never be reached.
    const step = nextCoordIndex(ix, iy, dir, nx, ny);
    if (!step) return;
    if (hits({ x: xs[step[0]], y: ys[step[1]] }, point)) return;
    targetCells.push([ix, iy, (dir + 2) % 4, anchor]);
  });
  if (!targetCells.length) return null;
  // Manhattan distance to the nearest target anchor never exceeds the
  // remaining cost, so A* returns the same optimum as plain Dijkstra.
  const heuristic = (point) => {
    let best = Infinity;
    for (const [, anchor] of target.anchors) {
      const distance = Math.abs(point.x - anchor.x) + Math.abs(point.y - anchor.y);
      if (distance < best) best = distance;
    }
    return Number.isFinite(best) ? best : 0;
  };

  // state -> { g: cost so far, parent state, seed anchor }
  const known = new Map();
  const heap = new RouteHeap();

  // Seed moves: leave each source anchor along its outward direction.
  source.anchors.forEach(([dir, point], anchor) => {
    const ix = coordIndex(xs, point.x);
    const iy = coordIndex(ys, point.y);
    if (ix < 0 || iy < 0) return;
    const step = nextCoordIndex(ix, iy, dir, nx, ny);
    if (!step) return;
    const [nix, niy] = step;
    const next = { x: xs[nix], y: ys[niy] };
    if (hits(point, next)) return;
    const cost = segmentLength(point, next) + ctx.penalty(query, point, next, edgeCheckMargin);
    const state = stateOf(nix, niy, dir);
    const entry = known.get(state);
    if (!entry || cost < entry.g) {
      known.set(state, { g: cost, parent: -1, seed: anchor });
      heap.push({ f: cost + heuristic(next), g: cost, state });
    }
  });

  let bestEnd = null;
  let expanded = 0;
  while (heap.size) {
    const item = heap.pop();
    const entry = known.get(item.state);
    if (!entry) continue;
    if (item.g > entry.g + 1e-9) continue;
    if (bestEnd !== null && item.f >= bestEnd.cost) break;
    expanded += 1;
    if (expanded > ROUTE_EXPANSION_LIMIT) break;
    const state = item.state;
    const dir = state % 4;
    const cell = Math.floor(state / 4);
    const ix = Math.floor(cell / ny);
    const iy = cell % ny;
    const point = { x: xs[ix], y: ys[iy] };
    for (const [tix, tiy, tdir, anchor] of targetCells) {
      const arrives = tix === ix && tiy === iy && tdir === dir;
      if (arrives && (bestEnd === null || item.g < bestEnd.cost)) {
        bestEnd = { cost: item.g, state, anchor };
      }
    }
    for (let ndir = 0; ndir < 4; ndir++) {
      if (ndir === (dir + 2) % 4) continue;
      const step = nextCoordIndex(ix, iy, ndir, nx, ny);
      if (!step) continue;
      const [nix, niy] = step;
      const next = { x: xs[nix], y: ys[niy] };
      const length = segmentLength(point, next);
      if (length < 0.01) continue;
      if (hits(point, next)) continue;
      const bend = ndir !== dir ? ROUTE_BEND_PENALTY : 0;
      const cost = item.g + length + bend + ctx.penalty(query, point, next, edgeCheckMargin);
      const nextState = stateOf(nix, niy, ndir);
      const nextEntry = known.get(nextState);
      if (!nextEntry || cost < nextEntry.g - 1e-9) {
        known.set(nextState, { g: cost, parent: state, seed: entry.seed });
        heap.push({ f: cost + heuristic(next), g: cost, state: nextState });
      }
    }
  }

  if (bestEnd === null) return null;
  // Reconstruct states from the end back to the seed.
  const chain = [];
  let cursor = bestEnd.state;
  let guard = 0;
  while (guard < known.size + 8) {
    chain.push(cursor);
    const entry = known.get(cursor);
    if (!entry) return null;
    if (entry.parent === -1) break;
    cursor = entry.parent;
    guard += 1;
  }
  const seedState = chain[chain.length - 1];
  const startAnchor = known.get(seedState).seed;
  if (startAnchor < 0 || !source.anchors[startAnchor]) return null;
  const points = [source.anchors[startAnchor][1]];
  for (let index = chain.length - 1; index >= 0; index--) {
    const cell = Math.floor(chain[index] / 4);
    points.push({ x: xs[Math.floor(cell / ny)], y: ys[cell % ny] });
  }
  const endAnchor = target.anchors[bestEnd.anchor];
  if (!endAnchor) return null;
  points.push(endAnchor[1]);
  const simplified = simplifyPath(points);
  if (simplified.length < 2) return null;
  return { cost: bestEnd.cost, points: simplified };
}

// Interior vertices of a full polyline. A straight route keeps one midpoint so
// it is stored explicitly.
function interiorWaypoints(points) {
  if (points.length < 2) return [];
  const first = points[0];
  const last = points[points.length - 1];
  const interior = points.slice(1, -1);
  if (!interior.length) {
    interior.push({ x: (first.x + last.x) / 2, y: (first.y + last.y) / 2 });
  }
  return interior;
}

// Inflated outlines of the nodes two relationships share. Segments of the
// other edge inside these zones are ignored when comparing routes.
function sharedEndpointZones(diagram, a, b, options) {
  const ids = [];
  for (const id of a) {
    if ((id === b[0] || id === b[1]) && !ids.includes(id)) ids.push(id);
  }
  return ids
    .map((id) => elementById(diagram, id))
    .filter(Boolean)
    .map((element) => inflateRect(rectOf(element), options.nodeEdge));
}

// Segments of a polyline with the parts inside `zones` removed.
function trimmedSegments(points, zones) {
  const segments = [];
  for (const [a, b] of segmentsOf(points)) {
    let pieces = [[a, b]];
    for (const zone of zones) {
      pieces = pieces.flatMap(([p, q]) => segmentOutsideRect(p, q, zone));
    }
    for (const [p, q] of pieces) {
      if (segmentLength(p, q) > 0.5) segments.push([p, q]);
    }
  }
  return segments;
}

// Routes one relationship against the routes indexed in `ctx`. With a hint, the
// route through the hint point is used while its cost stays within
// ROUTE_HINT_FACTOR.
function computeRoute(ctx, diagram, slot, hint, options) {
  const rel = diagram.relationships[slot];
  const from = elementById(diagram, rel.from);
  const to = elementById(diagram, rel.to);
  if (!from || !to) return null;
  const query = ctx.queryFor(diagram, slot);
  const source = terminalOfElement(from);
  const target = terminalOfElement(to);
  const direct = routeTerminals(source, target, ctx, query, options);
  if (!direct) return null;
  let best = direct;
  if (hint) {
    const via = terminalOfPoint(hint);
    const first = routeTerminals(source, via, ctx, query, options);
    const second = routeTerminals(via, target, ctx, query, options);
    if (first && second) {
      const cost = first.cost + second.cost;
      if (cost <= best.cost * ROUTE_HINT_FACTOR + 1e-9) {
        const points = [...first.points, ...second.points.slice(1)];
        best = { cost, points: simplifyPath(points) };
      }
    }
  }
  return interiorWaypoints(best.points);
}

function isRoutableKind(diagram) {
  return diagram.kind !== "sequence" && diagram.kind !== "timing";
}

// Computes the stored waypoints of one relationship, routed around every
// unrelated element and away from every other relationship. `hint` forces a
// bend through the point when that route costs at most 1.5 times the best
// route. Returns null when the relationship cannot be routed; self-loops return
// an empty list, which keeps their default loop shape.
export function routeRelationship(diagram, relId, hint, options = DEFAULT_LAYOUT_OPTIONS) {
  if (!isRoutableKind(diagram)) return null;
  const relationships = diagram.relationships || [];
  const slot = relationships.findIndex((rel) => rel.id === relId);
  if (slot < 0) return null;
  const rel = relationships[slot];
  if (rel.from === rel.to) return [];
  const opts = normalizeLayoutOptions(options);
  const ctx = RoutingContext.withAllRoutes(diagram, opts);
  return computeRoute(ctx, diagram, slot, hint ? { x: Number(hint.x), y: Number(hint.y) } : null, opts);
}

// True when the stored route of a relationship has no through-node, near-node,
// overlap or too-close issue.
export function routeIsClean(diagram, relId, options = DEFAULT_LAYOUT_OPTIONS) {
  return !checkLayout(diagram, options).some((issue) =>
    isRouteIssue(issue.kind) && issue.relationships.includes(relId));
}

// Re-routes the given relationships in id order. Each route sees the routes
// already stored, so edges spread apart. A relationship that cannot be routed
// keeps its previous waypoints. The obstacle and segment structures are built
// once for the whole batch.
export function rerouteRelationships(diagram, ids, options = DEFAULT_LAYOUT_OPTIONS) {
  const opts = normalizeLayoutOptions(options);
  if (!isRoutableKind(diagram)) return;
  const ordered = [...new Set(ids)].sort();
  if (!ordered.length) return;
  const ctx = RoutingContext.withAllRoutes(diagram, opts);
  for (const id of ordered) {
    const slot = ctx.relSlot.get(id);
    if (slot === undefined) continue;
    const rel = diagram.relationships[slot];
    let points;
    if (rel.from === rel.to) {
      points = [];
    } else {
      points = computeRoute(ctx, diagram, slot, null, opts);
      if (!points) continue;
    }
    rel.waypoints = points;
    ctx.refreshRel(diagram, slot);
  }
}

// Re-routes the relationships attached to moved elements (or their
// descendants), plus any relationship the move left violating a route rule.
export function rerouteAttached(diagram, movedIds, options = DEFAULT_LAYOUT_OPTIONS) {
  const opts = normalizeLayoutOptions(options);
  const dirty = new Set();
  for (const issue of checkLayout(diagram, opts)) {
    if (!isRouteIssue(issue.kind)) continue;
    for (const id of issue.relationships) dirty.add(id);
  }
  const ids = (diagram.relationships || [])
    .filter((rel) => dirty.has(rel.id)
      || movedIds.some((moved) => isSameOrAncestor(diagram, moved, rel.from) || isSameOrAncestor(diagram, moved, rel.to)))
    .map((rel) => rel.id);
  rerouteRelationships(diagram, ids, opts);
}

// Routes every structural relationship in order (used by auto-layout). Each
// relationship only sees the ones before it.
function routeStructuralRelationships(diagram, options) {
  const relationships = diagram.relationships || [];
  const ctx = new RoutingContext(diagram, options);
  for (let index = 0; index < relationships.length; index++) {
    const rel = relationships[index];
    if (rel.from !== rel.to) {
      const routed = computeRoute(ctx, diagram, index, null, options);
      rel.waypoints = routed || [];
    }
    ctx.refreshRel(diagram, index);
  }
}

export function findFreePosition(diagram, width, height, preferredX, preferredY, options = DEFAULT_LAYOUT_OPTIONS) {
  const opts = normalizeLayoutOptions(options);
  const obstacles = (diagram.elements || [])
    .filter((el) => !isExemptElement(el))
    .filter((el) => finite(el.x) && finite(el.y) && finite(el.width) && finite(el.height))
    .map(rectOf);

  const isFree = (x, y) => {
    const candidate = { x, y, w: Math.max(0, width), h: Math.max(0, height) };
    return obstacles.every((obstacle) => {
      const relation = rectRelation(candidate, obstacle);
      return !relation.overlap && relation.distance >= opts.nodeNode;
    });
  };
  if (isFree(preferredX, preferredY)) return { x: preferredX, y: preferredY };
  const stepX = Math.max(width + Math.max(opts.nodeNode, 24) + 16, 64);
  const stepY = Math.max(height + Math.max(opts.nodeNode, 24) + 16, 64);
  for (let radius = 1; radius <= 40; radius++) {
    for (let ring = 0; ring < radius * 8; ring++) {
      const side = ring % 4;
      const k = Math.floor(ring / 4);
      let gx;
      let gy;
      if (side === 0) { gx = radius; gy = -radius + k; }
      else if (side === 1) { gx = radius - k; gy = radius; }
      else if (side === 2) { gx = -radius; gy = radius - k; }
      else { gx = -radius + k; gy = -radius; }
      const x = preferredX + gx * stepX;
      const y = preferredY + gy * stepY;
      if (isFree(x, y)) return { x, y };
    }
  }
  const activeElements = (diagram.elements || []).filter((el) => !isExemptElement(el));
  if (activeElements.length) {
    const bottom = Math.max(...activeElements.map((el) => (Number(el.y) || 0) + (Number(el.height) || 0)));
    const x = Math.min(...(diagram.elements || []).map((el) => Number(el.x) || 0));
    if (Number.isFinite(bottom) && Number.isFinite(x)) {
      return { x, y: bottom + Math.max(opts.nodeNode, 24) };
    }
  }
  return { x: preferredX, y: preferredY };
}

function cloneDiagram(diagram) {
  return {
    ...diagram,
    elements: (diagram.elements || []).map((el) => ({ ...el, props: { ...(el.props || {}) } })),
    relationships: (diagram.relationships || []).map((rel) => ({
      ...rel,
      waypoints: Array.isArray(rel.waypoints) ? rel.waypoints.map((p) => ({ x: p.x, y: p.y })) : [],
      props: { ...(rel.props || {}) },
    })),
  };
}

function layoutSequence(diagram, options) {
  const opts = normalizeLayoutOptions(options);
  const gap = Math.max(opts.nodeNode, 40);
  const lifelines = (diagram.elements || [])
    .map((el, index) => ({ el, index }))
    .filter(({ el }) => isLifelineKind(el.kind))
    .sort((a, b) => (a.el.x - b.el.x) || a.el.id.localeCompare(b.el.id));
  const activeEls = (diagram.elements || []).filter((el) => !BACK_KINDS.has(el.kind));
  const top = activeEls.length ? Math.min(...activeEls.map((el) => Number(el.y) || 0)) : 60;
  const rowY = Number.isFinite(top) ? top : 60;
  const oldTop = top;
  let cursor = activeEls.length ? Math.min(...activeEls.map((el) => Number(el.x) || 0)) : 60;
  if (!Number.isFinite(cursor)) cursor = 60;
  const occupied = [];
  for (const { el } of lifelines) if (el.locked) occupied.push(rectOf(el));
  for (const { el } of lifelines) {
    if (el.locked) { cursor = Math.max(cursor, el.x + el.width + gap); continue; }
    let x = cursor;
    for (let guard = 0; guard < 200; guard++) {
      const candidate = { x, y: rowY, w: el.width, h: 60 };
      if (rectFree(candidate, occupied, opts.nodeNode)) break;
      x += 40;
    }
    el.x = rround(x);
    el.y = rround(rowY);
    occupied.push(rectOf(el));
    cursor = el.x + el.width + gap;
  }
  const dy = Number.isFinite(oldTop) ? rowY - oldTop : 0;
  for (const el of diagram.elements || []) {
    if (el.kind === "activation" && el.parent) {
      const lifeline = elementById(diagram, el.parent);
      if (lifeline && !el.locked) {
        el.x = rround(lifeline.x + lifeline.width / 2 - el.width / 2);
        el.y = rround(el.y + dy);
      }
    }
  }
  const lifelineRects = lifelines.map(({ el }) => rectOf(el));
  if (lifelineRects.length) {
    const minX = Math.min(...lifelineRects.map((r) => r.x));
    const maxX = Math.max(...lifelineRects.map((r) => rectRight(r)));
    for (const el of diagram.elements || []) {
      if (el.kind === "fragment" && !el.parent && !el.locked) {
        el.x = rround(minX - 32);
        el.width = Math.max(maxX - minX + 64, el.width);
        el.y = rround(el.y + dy);
      }
    }
    for (const el of diagram.elements || []) {
      if (el.kind === "fragment" && el.parent && !el.locked) el.y = rround(el.y + dy);
    }
  }
  placeSequenceTimeline(diagram, rowY);
  for (const el of diagram.elements || []) {
    if (el.kind !== "fragment" || !el.parent) continue;
    const parent = elementById(diagram, el.parent);
    if (!parent) continue;
    const pr = rectOf(parent);
    el.x = Math.max(pr.x + 12, Math.min(rectRight(pr) - 40, el.x));
    el.y = Math.max(pr.y + 12, Math.min(rectBottom(pr) - 40, el.y));
    el.width = Math.min(el.width, Math.max(rectRight(pr) - 12 - el.x, 80));
    el.height = Math.min(el.height, Math.max(rectBottom(pr) - 12 - el.y, 60));
  }
}

const SEQUENCE_MESSAGE_KINDS = new Set([
  "message_sync",
  "message_async",
  "message_reply",
  "message_create",
  "message_destroy",
]);

// Mirrors `place_sequence_timeline` in layout.rs: fragments span their message
// rows, and notes and lifelines are sized to the message timeline.
function placeSequenceTimeline(diagram, rowY) {
  const FIRST_ROW = 122;
  const ROW_GAP = 58;
  const elements = diagram.elements || [];
  const lifelineRects = elements.filter((el) => isLifelineKind(el.kind)).map(rectOf);
  if (!lifelineRects.length) return;
  const minX = Math.min(...lifelineRects.map((r) => r.x));
  const maxX = Math.max(...lifelineRects.map((r) => rectRight(r)));
  const messages = (diagram.relationships || [])
    .map((rel, index) => ({ rel, index }))
    .sort((a, b) => {
      const oa = a.rel.order == null ? Infinity : Number(a.rel.order);
      const ob = b.rel.order == null ? Infinity : Number(b.rel.order);
      if (oa !== ob) return oa < ob ? -1 : 1;
      const ia = String(a.rel.id);
      const ib = String(b.rel.id);
      if (ia !== ib) return ia < ib ? -1 : 1;
      return a.index - b.index;
    })
    .map(({ rel }) => rel)
    .filter((rel) => SEQUENCE_MESSAGE_KINDS.has(rel.kind));
  const rows = messages.map((rel) => (rel.props && rel.props.fragment != null ? String(rel.props.fragment) : null));
  if (!rows.length) return;
  const row = (index) => rowY + FIRST_ROW + index * ROW_GAP;

  for (const fragment of elements.filter((el) => el.kind === "fragment").map((el) => el.id)) {
    const indices = [];
    rows.forEach((owner, index) => {
      if (owner !== null && isWithinFragment(diagram, owner, fragment)) indices.push(index);
    });
    if (!indices.length) continue;
    const first = indices[0];
    const last = indices[indices.length - 1];
    const depth = fragmentDepth(diagram, fragment);
    const inset = 14 * depth;
    const top = row(first) - 44;
    const bottom = row(last) + 30;
    const el = elementById(diagram, fragment);
    if (el && !el.locked) {
      el.x = rround(minX - 32 + inset);
      el.width = rround(Math.max(maxX - minX + 64 - 2 * inset, 120));
      el.y = rround(top);
      el.height = rround(bottom - top);
    }
  }

  const noteY = row(rows.length) - 20;
  const lifelineBottom = row(rows.length) + 40;
  for (const el of elements) {
    if (el.locked) continue;
    if (el.kind === "note" && !el.parent) {
      el.x = rround(maxX + 64);
      el.y = rround(noteY);
    } else if (isLifelineKind(el.kind)) {
      el.height = rround(Math.max(el.height, lifelineBottom - rowY));
    }
  }
}

// True when `owner` is `fragment` or one of its descendants.
function isWithinFragment(diagram, owner, fragment) {
  let cursor = owner;
  let steps = 0;
  while (cursor != null) {
    if (cursor === fragment) return true;
    steps += 1;
    if (steps > (diagram.elements || []).length) return false;
    const el = elementById(diagram, cursor);
    cursor = el && el.parent ? el.parent : null;
  }
  return false;
}

// Number of fragment ancestors of a fragment (0 for top-level fragments).
function fragmentDepth(diagram, fragment) {
  let depth = 0;
  const el = elementById(diagram, fragment);
  let cursor = el && el.parent ? el.parent : null;
  while (cursor != null) {
    if (depth > (diagram.elements || []).length) break;
    const parent = elementById(diagram, cursor);
    if (!parent || parent.kind !== "fragment") break;
    depth += 1;
    cursor = parent.parent ? parent.parent : null;
  }
  return depth;
}

function layoutTiming(diagram, options) {
  const opts = normalizeLayoutOptions(options);
  const gap = Math.max(34, opts.nodeNode);
  const lanes = (diagram.elements || []).filter((el) => el.kind === "timing_lifeline");
  if (!lanes.length) return;
  const left = Math.min(...(diagram.elements || []).map((el) => Number(el.x) || 0));
  let yCursor = Math.min(...lanes.map((el) => Number(el.y) || 0));
  if (!Number.isFinite(left)) return;
  if (!Number.isFinite(yCursor)) yCursor = 60;
  for (const lane of lanes) {
    const oldX = lane.x;
    const oldY = lane.y;
    const newX = lane.locked ? oldX : rround(left);
    const newY = lane.locked ? oldY : rround(yCursor);
    lane.x = newX;
    lane.y = newY;
    yCursor = newY + lane.height + gap;
    const children = (diagram.elements || [])
      .map((el, index) => ({ el, index }))
      .filter(({ el }) => el.kind === "timing_state" && el.parent === lane.id)
      .sort((a, b) => (a.el.x - b.el.x) || a.el.id.localeCompare(b.el.id))
      .map(({ el }) => el);
    const stateGap = Math.max(18, opts.nodeNode * 0.75);
    let cursorX = newX + 150;
    let maxRight = newX + lane.width;
    const occupied = [];
    for (const state of children) if (state.locked) occupied.push(rectOf(state));
    for (const state of children) {
      if (state.locked) {
        cursorX = Math.max(cursorX, state.x + state.width + stateGap);
        maxRight = Math.max(maxRight, state.x + state.width);
        continue;
      }
      const y = newY + (lane.height - state.height) / 2;
      let x = cursorX;
      for (let guard = 0; guard < 200; guard++) {
        const candidate = { x, y, w: state.width, h: state.height };
        if (rectFree(candidate, occupied, Math.min(opts.nodeNode, 12))) break;
        x += 24;
      }
      state.x = rround(x);
      state.y = rround(y);
      occupied.push(rectOf(state));
      cursorX = state.x + state.width + stateGap;
      maxRight = Math.max(maxRight, state.x + state.width);
    }
    if (!lane.locked) lane.width = Math.max(lane.width, maxRight - newX + 28, 620);
  }
}

// Rust-compatible code-unit string order (`str::cmp`).
function byStr(a, b) {
  return a < b ? -1 : a > b ? 1 : 0;
}

// Mirrors `auto_size` with default options (grow only, never below the current width).
export function autoSize(diagram, ids) {
  const targets = [...new Set(ids)].sort(byStr);
  const changed = [];
  for (const id of targets) {
    const el = elementById(diagram, id);
    if (!el || !finite(el.width) || el.width <= 0) continue;
    const current = el.width;
    const needed = requiredWidth(el, Math.max(current, 24));
    const target = Math.ceil(Math.max(needed, current));
    if (Math.abs(target - current) > 0.01) {
      el.width = target;
      changed.push(id);
    }
  }
  return changed;
}

// Mirrors `barycenter_sweeps`. `lanes` is an array of [column, ids].
function barycenterSweeps(lanes, rels, sweeps) {
  const neighbours = new Map();
  const push = (key, value) => {
    if (!neighbours.has(key)) neighbours.set(key, []);
    neighbours.get(key).push(value);
  };
  for (const rel of rels) {
    push(rel.from, rel.to);
    push(rel.to, rel.from);
  }
  const count = lanes.length;
  for (let sweep = 0; sweep < sweeps; sweep++) {
    const downward = sweep % 2 === 0;
    const order = [];
    for (let i = 0; i < count; i++) order.push(downward ? i : count - 1 - i);
    for (const li of order) {
      let ri = null;
      if (downward) { if (li > 0) ri = li - 1; }
      else if (li + 1 < count) ri = li + 1;
      if (ri === null) continue;
      const pos = new Map();
      lanes[ri][1].forEach((id, i) => pos.set(id, i));
      const keyed = lanes[li][1].map((id, i) => {
        const refs = (neighbours.get(id) || []).filter((n) => pos.has(n)).map((n) => pos.get(n));
        const key = refs.length === 0 ? i : refs.reduce((a, b) => a + b, 0) / refs.length;
        return [key, i, id];
      });
      keyed.sort((a, b) => (a[0] - b[0]) || (a[1] - b[1]));
      lanes[li][1] = keyed.map((k) => k[2]);
    }
  }
}

function layoutStructural(diagram, options, direction) {
  const opts = normalizeLayoutOptions(options);
  const elements = diagram.elements || [];
  const nodes = elements.filter((el) => !isExemptElement(el)).map((el) => el.id);
  if (!nodes.length) return;
  const nodeIds = new Set(nodes);
  const lr = direction !== "top-to-bottom";

  // Size elements to their text before placement so spacing uses real widths.
  autoSize(diagram, elements.filter((el) => !isExemptElement(el) && !el.locked).map((el) => el.id));

  const indegree = new Map(nodes.map((id) => [id, 0]));
  const adjacency = new Map(nodes.map((id) => [id, []]));
  const rels = (diagram.relationships || [])
    .filter((rel) => rel.from !== rel.to && nodeIds.has(rel.from) && nodeIds.has(rel.to))
    .slice()
    .sort((a, b) => byStr(a.id, b.id));
  for (const rel of rels) {
    const list = adjacency.get(rel.from);
    if (list && !list.includes(rel.to)) {
      list.push(rel.to);
      indegree.set(rel.to, (indegree.get(rel.to) || 0) + 1);
    }
  }
  const ready = nodes.filter((id) => indegree.get(id) === 0).sort(byStr);
  const layer = new Map(nodes.map((id) => [id, 0]));
  const processed = new Set();
  while (ready.length) {
    const id = ready.shift();
    processed.add(id);
    const current = layer.get(id) || 0;
    const targets = (adjacency.get(id) || []).slice().sort(byStr);
    for (const target of targets) {
      layer.set(target, Math.max(layer.get(target) || 0, current + 1));
      const degree = indegree.get(target) || 0;
      if (degree > 0) indegree.set(target, degree - 1);
      if ((indegree.get(target) || 0) === 0 && !ready.includes(target)) {
        ready.push(target);
        ready.sort(byStr);
      }
    }
  }
  if (processed.size < nodes.length) {
    const base = Math.max(0, ...layer.values()) + 1;
    const leftovers = nodes.filter((id) => !processed.has(id)).sort(byStr);
    leftovers.forEach((id, offset) => layer.set(id, base + Math.floor(offset / 3)));
  }

  const columns = new Map();
  for (const id of nodes) {
    const col = layer.get(id) || 0;
    if (!columns.has(col)) columns.set(col, []);
    columns.get(col).push({ y: Number(elementById(diagram, id).y), id });
  }
  for (const entries of columns.values()) {
    entries.sort((a, b) => (a.y - b.y) || byStr(a.id, b.id));
  }

  const margin = Math.max(opts.nodeNode, 24);
  const sweepGap = Math.max(opts.nodeNode + 48, 72);
  const activeEls = elements.filter((el) => !isExemptElement(el));
  const originX = activeEls.length ? Math.min(...activeEls.map((el) => Number(el.x))) : 60;
  const originY = activeEls.length ? Math.min(...activeEls.map((el) => Number(el.y))) : 60;
  const finiteOrigin = (v, fallback) => (Number.isFinite(v) ? v : fallback);
  const ox = finiteOrigin(originX, 60);
  const oy = finiteOrigin(originY, 60);
  const original = new Map(elements.map((el) => [el.id, rectOf(el)]));
  const occupied = elements.filter((el) => !isExemptElement(el) && el.locked).map(rectOf);
  const gap0 = Math.max(opts.nodeNode + 36, 60);
  let cursorPrimary = lr ? ox : oy;
  const lanes = Array.from(columns.entries())
    .sort((a, b) => a[0] - b[0])
    .map(([col, entries]) => [col, entries.map((e) => e.id)]);
  const laneRels = rels;
  barycenterSweeps(lanes, laneRels, 4);

  // Room for relationship labels.
  const laneOf = new Map();
  lanes.forEach(([, ids], li) => ids.forEach((id) => laneOf.set(id, li)));
  const labelExtent = (rel) => {
    const text = relationshipLabel(rel);
    if (text.trim() === "") return 0;
    return lr ? textWidth(text, LABEL_FONT_SIZE) : blockHeight(1, LABEL_FONT_SIZE);
  };
  const laneExtra = new Array(lanes.length).fill(0);
  for (const rel of rels) {
    if (laneOf.has(rel.from) && laneOf.has(rel.to)) {
      const a = laneOf.get(rel.from);
      const b = laneOf.get(rel.to);
      const lo = Math.min(a, b);
      const hi = Math.max(a, b);
      for (let s = lo; s < hi; s++) laneExtra[s] = Math.max(laneExtra[s], labelExtent(rel));
    }
  }
  const secondaryLabel = lr
    ? blockHeight(1, LABEL_FONT_SIZE)
    : rels.map((rel) => textWidth(relationshipLabel(rel), LABEL_FONT_SIZE)).reduce((m, v) => Math.max(m, v), 0);
  const gap = Math.max(gap0, secondaryLabel + margin);
  const sweepGapFinal = sweepGap;

  lanes.forEach(([, ids], laneIndex) => {
    const maxPrimary = ids
      .map((id) => elementById(diagram, id))
      .filter(Boolean)
      .map((el) => (lr ? el.width : el.height))
      .reduce((m, v) => Math.max(m, v), 0);
    let cursorSecondary = lr ? oy : ox;
    for (const id of ids) {
      const el = elementById(diagram, id);
      if (!el) continue;
      if (el.locked) {
        const secondaryEnd = lr ? el.y + el.height : el.x + el.width;
        cursorSecondary = Math.max(cursorSecondary, secondaryEnd + gap);
        continue;
      }
      let x = lr ? cursorPrimary : cursorSecondary;
      let y = lr ? cursorSecondary : cursorPrimary;
      let attempts = 0;
      while (!rectFree({ x, y, w: el.width, h: el.height }, occupied, margin) && attempts < 400) {
        if (lr) y += Math.max(opts.nodeNode + 24, 48);
        else x += Math.max(opts.nodeNode + 24, 48);
        attempts += 1;
      }
      el.x = rround(x);
      el.y = rround(y);
      occupied.push(rectOf(el));
      cursorSecondary = lr ? el.y + el.height + gap : el.x + el.width + gap;
    }
    const laneGap = laneExtra[laneIndex] > 0
      ? Math.max(sweepGapFinal, laneExtra[laneIndex] + margin)
      : sweepGapFinal;
    cursorPrimary += maxPrimary + laneGap;
  });

  const movedNodes = new Set(nodes.filter((id) => {
    const before = original.get(id);
    const el = elementById(diagram, id);
    if (!before || !el) return false;
    return Math.abs(before.x - el.x) > 0.01 || Math.abs(before.y - el.y) > 0.01;
  }));
  const deltaOf = (id) => {
    const before = original.get(id);
    const el = elementById(diagram, id);
    if (!before || !el) return { dx: 0, dy: 0 };
    return { dx: el.x - before.x, dy: el.y - before.y };
  };
  const rootActive = (id) => {
    let cursor = id;
    for (let guard = 0; guard < 32; guard++) {
      const el = elementById(diagram, cursor);
      if (!el || !el.parent) return null;
      if (nodeIds.has(el.parent)) return el.parent;
      if (!elementById(diagram, el.parent)) return null;
      cursor = el.parent;
    }
    return null;
  };
  const translations = [];
  for (const el of elements) {
    if (nodeIds.has(el.id) || el.locked) continue;
    if (el.parent) {
      const root = rootActive(el.id);
      if (root && movedNodes.has(root)) {
        const { dx, dy } = deltaOf(root);
        if (Math.abs(dx) > 0.01 || Math.abs(dy) > 0.01) translations.push([el, dx, dy]);
      }
    } else if (el.kind === "port") {
      const portRect = original.get(el.id);
      if (!portRect) continue;
      let owner = null;
      let bestArea = Infinity;
      for (const id of nodes) {
        const rect = original.get(id);
        if (!rect) continue;
        if (rectRelation(portRect, rect).overlap) {
          const area = rect.w * rect.h;
          if (area < bestArea || (area === bestArea && (owner === null || byStr(id, owner) < 0))) {
            bestArea = area;
            owner = id;
          }
        }
      }
      if (owner && movedNodes.has(owner)) {
        const { dx, dy } = deltaOf(owner);
        if (Math.abs(dx) > 0.01 || Math.abs(dy) > 0.01) translations.push([el, dx, dy]);
      }
    }
  }
  for (const [el, dx, dy] of translations) {
    el.x = rround(el.x + dx);
    el.y = rround(el.y + dy);
  }
}

// Mirrors `place_new_elements`: sizes the new elements to their text, puts each
// one near the barycenter of its placed neighbours in the nearest free spot,
// then reroutes the attached relationships. Existing elements never move.
export function placeNewElements(diagram, newIds, options = DEFAULT_LAYOUT_OPTIONS) {
  const opts = normalizeLayoutOptions(options);
  let pending = [...new Set(newIds)].filter((id) => elementById(diagram, id)).sort(byStr);
  if (!pending.length) return;
  autoSize(diagram, pending);
  const margin = Math.max(opts.nodeNode, 24);
  for (const id of pending.slice()) {
    const current = elementById(diagram, id);
    if (!current) continue;
    const el = { ...current };
    const remaining = new Set(pending);
    const centers = [];
    for (const rel of diagram.relationships || []) {
      let other;
      if (rel.from === id) other = rel.to;
      else if (rel.to === id) other = rel.from;
      else continue;
      if (other === id || remaining.has(other)) continue;
      const otherEl = elementById(diagram, other);
      if (otherEl) centers.push(rectCenter(rectOf(otherEl)));
    }
    let preferredX;
    let preferredY;
    if (!centers.length) {
      const others = (diagram.elements || []).filter((o) => !remaining.has(o.id) && !isExemptElement(o));
      const right = others.map((o) => o.x + o.width).reduce((m, v) => Math.max(m, v), -Infinity);
      const top = others.map((o) => o.y).reduce((m, v) => Math.min(m, v), Infinity);
      preferredX = Number.isFinite(right) ? right + margin * 2 : 0;
      preferredY = Number.isFinite(top) ? top : 0;
    } else {
      const cx = centers.reduce((s, p) => s + p.x, 0) / centers.length;
      const cy = centers.reduce((s, p) => s + p.y, 0) / centers.length;
      preferredX = cx - el.width / 2;
      preferredY = cy - el.height / 2;
    }
    const temp = { ...diagram, elements: (diagram.elements || []).filter((o) => !remaining.has(o.id)) };
    const spot = findFreePosition(temp, el.width, el.height, preferredX, preferredY, opts);
    current.x = rround(spot.x);
    current.y = rround(spot.y);
    pending = pending.filter((other) => other !== id);
  }
  rerouteAttached(diagram, newIds, opts);
}

// Rust `f64::round` (half away from zero).
export function rround(value) {
  return Math.sign(value) * Math.round(Math.abs(value));
}

export function autoLayout(diagram, options = DEFAULT_LAYOUT_OPTIONS, direction = "left-to-right") {
  const opts = normalizeLayoutOptions(options);
  const dir = direction === "top-to-bottom" || direction === "tb" || direction === "vertical"
    ? "top-to-bottom"
    : "left-to-right";
  const next = cloneDiagram(diagram);
  for (const rel of next.relationships) rel.waypoints = [];
  if (next.kind === "sequence") layoutSequence(next, opts);
  else if (next.kind === "timing") layoutTiming(next, opts);
  else {
    layoutStructural(next, opts, dir);
    routeStructuralRelationships(next, opts);
  }
  return next;
}

export function layoutReport(diagram, options = DEFAULT_LAYOUT_OPTIONS) {
  const opts = normalizeLayoutOptions(options);
  const issues = checkLayout(diagram, opts);
  return {
    issues,
    isolated: isolatedElements(diagram).map((el) => el.id),
    options: optionsToDto(opts),
  };
}

export function validationReport(diagram, options = DEFAULT_LAYOUT_OPTIONS) {
  const opts = normalizeLayoutOptions(options);
  const errors = semanticErrors(diagram);
  const issues = checkLayout(diagram, opts);
  return {
    semanticValid: errors.length === 0,
    errors,
    warnings: issues.filter((issue) => issue.kind !== "isolated_element"),
    layoutIssues: issues,
    isolated: isolatedElements(diagram).map((el) => el.id),
    options: optionsToDto(opts),
  };
}

// Minimal semantic validation (mirrors the domain checks without the catalog).
export function semanticErrors(diagram) {
  const errors = [];
  if (!diagram || typeof diagram !== "object") return ["diagram is missing"];
  if (!String(diagram.title || "").trim()) errors.push("title cannot be empty");
  if (!String(diagram.id || "").trim()) errors.push("diagram id cannot be empty");
  const ids = new Set();
  for (const el of diagram.elements || []) {
    if (!String(el.id || "").trim()) errors.push("an element has no id");
    else if (ids.has(el.id)) errors.push(`duplicate element id: ${el.id}`);
    else ids.add(el.id);
    if (!Number.isFinite(Number(el.x)) || !Number.isFinite(Number(el.y))) errors.push(`invalid coordinates for element ${el.id}`);
    if (!(Number(el.width) >= 8) || Number(el.width) > 20000 || !(Number(el.height) >= 8) || Number(el.height) > 20000) {
      errors.push(`invalid size for element ${el.id}`);
    }
  }
  for (const el of diagram.elements || []) {
    if (!el.parent) continue;
    if (el.parent === el.id) errors.push(`element ${el.id} cannot be its own child`);
    else if (!ids.has(el.parent)) errors.push(`container \`${el.parent}\` does not exist for element ${el.id}`);
  }
  // Parent cycles.
  for (const el of diagram.elements || []) {
    let cursor = el;
    const seen = new Set();
    while (cursor && cursor.parent) {
      if (seen.has(cursor.id)) { errors.push(`parent cycle detected at element ${el.id}`); break; }
      seen.add(cursor.id);
      cursor = (diagram.elements || []).find((item) => item.id === cursor.parent);
    }
  }
  const relIds = new Set();
  for (const rel of diagram.relationships || []) {
    if (!String(rel.id || "").trim()) errors.push("a relationship has no id");
    else if (relIds.has(rel.id)) errors.push(`duplicate relationship id: ${rel.id}`);
    else relIds.add(rel.id);
    if (!ids.has(rel.from)) errors.push(`source element \`${rel.from}\` does not exist (${rel.id})`);
    if (!ids.has(rel.to)) errors.push(`target element \`${rel.to}\` does not exist (${rel.id})`);
    for (const point of rel.waypoints || []) {
      if (!Number.isFinite(Number(point.x)) || !Number.isFinite(Number(point.y))) errors.push(`invalid waypoint in relationship ${rel.id}`);
    }
  }
  // DAG acyclicity check for DAG diagrams.
  if (diagram.kind === "dag") {
    const nodeIds = new Set((diagram.elements || []).map((el) => el.id));
    const indegree = new Map(Array.from(nodeIds).map((id) => [id, 0]));
    const adjacency = new Map(Array.from(nodeIds).map((id) => [id, []]));
    for (const rel of diagram.relationships || []) {
      if (nodeIds.has(rel.from) && nodeIds.has(rel.to) && rel.from !== rel.to) {
        adjacency.get(rel.from).push(rel.to);
        indegree.set(rel.to, indegree.get(rel.to) + 1);
      }
    }
    const queue = Array.from(nodeIds).filter((id) => indegree.get(id) === 0);
    let visited = 0;
    while (queue.length) {
      const id = queue.shift();
      visited += 1;
      for (const target of adjacency.get(id) || []) {
        indegree.set(target, indegree.get(target) - 1);
        if (indegree.get(target) === 0) queue.push(target);
      }
    }
    if (visited < nodeIds.size) errors.push("the DAG contains a cycle");
  }
  return errors;
}
