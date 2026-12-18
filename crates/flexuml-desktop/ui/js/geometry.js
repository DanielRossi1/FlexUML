// Render geometry shared by the canvas drawing code: element rectangles, the
// polyline of a relationship and the text wrapping rules. Pure functions with
// no layout algorithms: routing, placement, label anchors and layout checks
// live only in `flexuml-domain` and reach the GUI through Tauri commands.
// The polyline rules mirror `relationship_points` and the wrapping rules
// mirror `text.rs`, so the canvas and the SVG export draw the same shapes.

const CHAR_WIDTH_EM = 0.56;
const encoder = new TextEncoder();

function finite(value) {
  return Number.isFinite(Number(value));
}

// Rect::of: negative sizes are clamped to zero.
function rectOf(el) {
  return {
    x: Number(el.x) || 0,
    y: Number(el.y) || 0,
    w: Math.max(0, Number(el.width) || 0),
    h: Math.max(0, Number(el.height) || 0),
  };
}

function rectCenter(r) { return { x: r.x + r.w / 2, y: r.y + r.h / 2 }; }

function elementById(diagram, id) {
  return (diagram.elements || []).find((el) => el.id === id) || null;
}

// Shapes whose outline is not the bounding rectangle keep midpoint ports.
function isPlainRect(element) {
  return !["decision_node", "merge_node", "actor"].includes(element.kind);
}

function boundaryT(hw, hh, dx, dy) {
  const tx = Math.abs(dx) < Number.EPSILON ? Infinity : hw / Math.abs(dx);
  const ty = Math.abs(dy) < Number.EPSILON ? Infinity : hh / Math.abs(dy);
  return Math.min(tx, ty);
}

// Boundary anchor of an element toward a target point.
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

// Where a stored route leaves or enters an element: a waypoint level with a
// side of a plain rectangle projects onto that side (ports keep their place).
function waypointAnchor(element, target) {
  if (isPlainRect(element)) {
    const rect = rectOf(element);
    const right = rect.x + rect.w;
    const bottom = rect.y + rect.h;
    const withinX = target.x >= rect.x && target.x <= right;
    const withinY = target.y >= rect.y && target.y <= bottom;
    if (withinY && target.x < rect.x) return { x: rect.x, y: target.y };
    if (withinY && target.x > right) return { x: right, y: target.y };
    if (withinX && target.y < rect.y) return { x: target.x, y: rect.y };
    if (withinX && target.y > bottom) return { x: target.x, y: bottom };
  }
  return anchorPoint(element, target);
}

// Default two-bend route of a relationship that has no stored waypoints.
function orthogonalRoute(start, end) {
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

// Polyline used to draw a relationship (mirrors `relationship_points`).
export function relationshipPoints(diagram, rel) {
  const from = elementById(diagram, rel.from);
  const to = elementById(diagram, rel.to);
  if (!from || !to) return [];
  if (rel.from === rel.to) {
    const r = rectOf(from);
    const x0 = r.x + r.w;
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
  const start = anchorPoint(from, rectCenter(rectOf(to)));
  const end = anchorPoint(to, rectCenter(rectOf(from)));
  return orthogonalRoute(start, end);
}

// Rust `str::len` counts UTF-8 bytes; `chars().count()` counts code points.
function byteLength(text) {
  return encoder.encode(text).length;
}

function charCount(text) {
  return [...text].length;
}

function maxChars(maxWidth, size) {
  return Math.max(Math.floor(maxWidth / (size * CHAR_WIDTH_EM)), 4);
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

// Mirrors `text::truncate_chars`.
export function truncateChars(text, limit) {
  if (limit < 4 || charCount(text) <= limit) return text;
  return `${[...text].slice(0, limit - 1).join("")}…`;
}
