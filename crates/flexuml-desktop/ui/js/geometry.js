// Render geometry shared by the canvas drawing code: element rectangles, the
// polyline of a relationship and the text wrapping rules. Pure functions with
// no layout algorithms: routing, placement, label anchors and layout checks
// live only in `flexuml-domain` and reach the GUI through Tauri commands.
// The polyline rules mirror `relationship_points` and the wrapping rules
// mirror `text.rs`, so the canvas and the SVG export draw the same shapes.

import { wrapLines } from "./metrics.js";
import { elementStyle, shapeOf, shapeRadius, shapePolygon, cuboidDepth, cornerRadius } from "./style.js";
import { NN_FIGURES, figureArea, tensorLook, sheetsOf, neuronsOf, matrixOf } from "./nn.js";

export { wrapLines };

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
  const round = figureAnchor(element, target);
  if (round) return round;
  switch (element.kind) {
    case "decision_node":
    case "merge_node":
    case "choice_pseudo": {
      // The diamond is drawn 2 inside its box.
      const t = 1 / (Math.abs(dx) / Math.max(hw - 2, 1) + Math.abs(dy) / Math.max(hh - 2, 1));
      return { x: c.x + dx * t, y: c.y + dy * t };
    }
    default: {
      const t = boundaryT(hw, hh, dx, dy);
      return { x: c.x + dx * t, y: c.y + dy * t };
    }
  }
}

// Where a stored route leaves or enters an element's box: a waypoint level with
// a side projects onto that side (ports keep their place). An actor's box is
// its figure, without the name under it.
function waypointAnchor(element, target) {
  const rect = rectOf(element);
  if (element.kind === "actor") {
    rect.y += 12;
    rect.h = Math.min(rect.h, 72);
  }
  const right = rect.x + rect.w;
  const bottom = rect.y + rect.h;
  const withinX = target.x >= rect.x && target.x <= right;
  const withinY = target.y >= rect.y && target.y <= bottom;
  if (withinY && target.x < rect.x) return { x: rect.x, y: target.y };
  if (withinY && target.x > right) return { x: right, y: target.y };
  if (withinX && target.y < rect.y) return { x: target.x, y: rect.y };
  if (withinX && target.y > bottom) return { x: target.x, y: bottom };
  return anchorPoint(element, target);
}

// ---------------------------------------------------------------------------
// Drawn outlines, mirroring `layout/outline.rs` (same cases in
// `outline_cases.txt`): the last leg of each end is extended or clipped along
// its own axis from the element box to what is painted.
// ---------------------------------------------------------------------------

const ACTOR_HALF = 21;
const ACTOR_HEAD = 6;
const ACTOR_FEET = 72;

function isEllipse(el) {
  if (el.kind === "use_case" || el.kind === "dfd_process") return true;
  const shape = shapeOf(el);
  return shape === "ellipse" || shape === "circle";
}

// The text drawn below the figure of an actor, interface or port.
function labelBottom(el, maxWidth, maxLines, size, firstBaseline, pitch) {
  const lines = wrapLines(el.name, maxWidth, size, maxLines, true);
  return firstBaseline + (Math.max(lines.length, 1) - 1) * pitch + 4;
}

// Radius of the round control nodes.
function nodeRadius(el) {
  const least = { initial_node: 4, initial_pseudo: 4, final_node: 6, final_state: 6, flow_final_node: 6, history_pseudo: 6 }[el.kind];
  if (least === undefined) return null;
  const { w, h } = rectOf(el);
  return Math.max(least, Math.min(w, h) / 2 - 3);
}

// The box of a figure smaller than its element (see `small_figure`).
function smallFigure(el) {
  const { x, y, w, h } = rectOf(el);
  const cx = x + w / 2;
  const around = (cy, r) => ({ x: cx - r, y: cy - r, w: r * 2, h: r * 2 });
  if (el.kind === "provided_interface" || el.kind === "required_interface") {
    return around(y + Math.min(30, h * 0.36), Math.min(18, w / 4, h / 4));
  }
  if (el.kind === "port") {
    const r = Math.max(8, Math.min(22, w - 8, h - 20)) / 2;
    return around(y + 7 + r, r);
  }
  if (el.kind === "actor") return { x: cx - ACTOR_HALF, y: y + ACTOR_HEAD, w: ACTOR_HALF * 2, h: ACTOR_FEET - ACTOR_HEAD };
  const r = nodeRadius(el);
  return r === null ? null : around(y + h / 2, r);
}

// Boundary toward `target` of the elements drawn as an ellipse, a circle or a
// figure smaller than their box.
function figureAnchor(el, target) {
  const box = isEllipse(el) ? rectOf(el) : smallFigure(el);
  if (!box) return null;
  const hw = Math.max(box.w / 2, 1);
  const hh = Math.max(box.h / 2, 1);
  const c = rectCenter(box);
  const dx = target.x - c.x;
  const dy = target.y - c.y;
  const length = el.kind === "port" || el.kind === "actor"
    ? Math.max(Math.abs(dx) / hw, Math.abs(dy) / hh)
    : Math.hypot(dx / hw, dy / hh);
  return length > 1e-9 ? { x: c.x + dx / length, y: c.y + dy / length } : null;
}

// Inward depth of a rounded corner of radius `radius` at `lat` on a side that
// runs from `lo` to `hi`.
function corner(lat, lo, hi, radius) {
  const r = Math.max(0, Math.min(radius, (hi - lo) / 2));
  const d = Math.min(Math.max(lo + r - lat, lat - (hi - r), 0), r);
  return r - Math.sqrt(r * r - d * d);
}

// A figure (circle or square) with a name below it.
function belowLabel(el, side, lat, cx, cy, radius, bottom, reach) {
  const { x, y, w, h } = rectOf(el);
  const off = side === "left" || side === "right" ? lat - cy : lat - cx;
  if (Math.abs(off) > radius) return null;
  if (side === "left") return cx - reach(off) - x;
  if (side === "right") return x + w - (cx + reach(off));
  return side === "top" ? cy - reach(off) - y : y + h - bottom;
}

// Depth of a cuboid of depth `d` in the box `r`.
function cuboidOutline(r, d, side, lat) {
  if (side === "left") return Math.max(0, r.y + d - lat);
  if (side === "top") return Math.max(0, r.x + d - lat);
  if (side === "right") return Math.max(0, lat - (r.y + r.h - d));
  return Math.max(0, lat - (r.x + r.w - d));
}

// Depth of a trapezoid: where the line at `lat` first crosses its edges.
function trapezoidOutline(el, side, lat) {
  return polygonOutline(el, shapePolygon(el, "trapezoid"), side, lat);
}

// The first crossing of a polygon seen from `side`, null when the line misses.
function polygonOutline(el, points, side, lat) {
  const lateral = side === "left" || side === "right";
  const hits = [];
  points.forEach(([x1, y1], i) => {
    const [x2, y2] = points[(i + 1) % points.length];
    const [a1, b1, a2, b2] = lateral ? [y1, x1, y2, x2] : [x1, y1, x2, y2];
    if (lat < Math.min(a1, a2) - 1e-9 || lat > Math.max(a1, a2) + 1e-9) return;
    if (Math.abs(a2 - a1) < 1e-12) hits.push(b1, b2);
    else hits.push(b1 + ((b2 - b1) * (lat - a1)) / (a2 - a1));
  });
  if (!hits.length) return null;
  const { x, y, w, h } = rectOf(el);
  if (side === "left") return Math.min(...hits) - x;
  if (side === "top") return Math.min(...hits) - y;
  return side === "right" ? x + w - Math.max(...hits) : y + h - Math.max(...hits);
}

// Outline of an element drawn with a library shape (not an ellipse).
function shapeDepth(el, shape, side, lat) {
  const { x, y, w, h } = rectOf(el);
  const lateral = side === "left" || side === "right";
  const [lo, hi] = lateral ? [y, y + h] : [x, x + w];
  const [mid, half, across] = lateral ? [y + h / 2, h / 2, w / 2] : [x + w / 2, w / 2, h / 2];
  const off = half > 0 ? Math.abs(lat - mid) / half : 0;
  if (shape === "diamond") return across * off;
  if (shape === "hexagon") {
    const inset = Math.max(1e-9, Math.min(h * 0.28, w * 0.22));
    if (lateral) return inset * off;
    return (Math.max(0, x + inset - lat, lat - (x + w - inset)) / inset) * across;
  }
  if (shape === "parallelogram") {
    const skew = Math.max(1e-9, Math.min(h * 0.32, w * 0.2));
    const down = h > 0 ? (lat - y) / h : 0;
    if (side === "left") return skew * (1 - down);
    if (side === "right") return skew * down;
    if (side === "top") return h * Math.max(0, (x + skew - lat) / skew);
    return h * Math.max(0, (lat - (x + w - skew)) / skew);
  }
  if (shape === "trapezoid") return trapezoidOutline(el, side, lat);
  if (shape === "polygon") return polygonOutline(el, shapePolygon(el, shape), side, lat);
  if (shape === "cylinder") {
    return lateral ? 0 : Math.min(12, h / 8) * (1 - Math.sqrt(Math.max(0, 1 - off * off)));
  }
  if (shape === "octagon") {
    const c = Math.min(16, h / 4, w / 4);
    return Math.max(0, lo + c - lat, lat - (hi - c));
  }
  if (shape === "cuboid") return cuboidOutline({ x, y, w, h }, cuboidDepth(el), side, lat);
  return corner(lat, lo, hi, shapeRadius(el, shape));
}

// Outline of a tensor, token sequence or neuron layer: the figure in its area,
// and the box bottom under a caption.
function figureDepth(el, side, lat) {
  const { x, y, w, h } = rectOf(el);
  const area = figureArea(el);
  const lateral = side === "left" || side === "right";
  if (lateral ? lat < y - 1e-9 || lat > y + area.h + 1e-9 : lat < x - 1e-9 || lat > x + w + 1e-9) return null;
  if (side === "bottom" && area.caption.height) return 0;
  // A figure shorter than its box leaves a gap under it.
  const gap = side === "bottom" ? h - area.h : 0;
  // The depth inside the rounded box `frame` of the figure, null beside it.
  const boxed = (frame, radius) => {
    const [from, to] = lateral ? [frame.y, frame.y + frame.h] : [frame.x, frame.x + frame.w];
    if (lat < from - 1e-9 || lat > to + 1e-9) return null;
    const inset = {
      left: frame.x - area.x,
      right: area.x + area.w - (frame.x + frame.w),
      top: frame.y - area.y,
      bottom: area.y + area.h - (frame.y + frame.h),
    }[side];
    return gap + inset + corner(lat, from, to, radius);
  };
  if (el.kind === "nn_neurons") {
    const { capsule } = neuronsOf(el, area);
    return boxed(capsule, capsule.rx);
  }
  if (el.kind === "nn_tokens") return boxed(area, 0);
  if (el.kind === "nn_matrix") return boxed(matrixOf(el, area).grid, 0);
  if (el.kind === "image") return boxed(area, cornerRadius(el, 0));
  const look = tensorLook(el);
  if (look === "volume") return gap + cuboidOutline(area, cuboidDepth(el, area.w, area.h), side, lat);
  if (look === "flat") return boxed(area, 3);
  const depths = sheetsOf(el, area).sheets.map((sheet) => boxed(sheet, 2)).filter((depth) => depth !== null);
  return depths.length ? Math.min(...depths) : null;
}

// How far inside its side of the box the drawn outline lies at `lat`, or null
// when the line at `lat` misses the shape.
function outlineDepth(el, side, lat) {
  const { x, y, w, h } = rectOf(el);
  const right = x + w;
  const bottom = y + h;
  const cx = x + w / 2;
  const cy = y + h / 2;
  const lateral = side === "left" || side === "right";
  const [lo, hi] = lateral ? [y, bottom] : [x, right];
  const [mid, half, across] = lateral ? [cy, h / 2, w / 2] : [cx, w / 2, h / 2];
  const off = half > 0 ? Math.abs(lat - mid) / half : 0;
  const kind = el.kind;
  if (NN_FIGURES.has(kind)) return figureDepth(el, side, lat);
  if (kind === "actor") {
    if (lateral) return lat >= y + ACTOR_HEAD && lat <= y + ACTOR_FEET ? Math.max(0, w / 2 - ACTOR_HALF) : null;
    if (Math.abs(lat - cx) > ACTOR_HALF) return null;
    return side === "top" ? ACTOR_HEAD : bottom - labelBottom(el, w - 4, 2, 12.5, y + 84, 15.6);
  }
  if (kind === "provided_interface" || kind === "required_interface") {
    const r = Math.min(18, w / 4, h / 4);
    const centreY = y + Math.min(30, h * 0.36);
    const name = labelBottom(el, w - 8, 3, 12.5, centreY + r + 15, 15);
    return belowLabel(el, side, lat, cx, centreY, r, name, (d) => Math.sqrt(r * r - d * d));
  }
  if (kind === "port") {
    const size = Math.max(8, Math.min(22, w - 8, h - 20));
    const r = size / 2;
    const name = labelBottom(el, w - 4, 2, 11, y + 7 + size + 13, 13.8);
    return belowLabel(el, side, lat, cx, y + 7 + r, r, name, () => r);
  }
  if (lat < lo - 1e-9 || lat > hi + 1e-9) return null;
  // An ellipse or circle centred in the box.
  const round = (along, deep) => {
    const k = (lat - mid) / along;
    return Math.abs(k) <= 1 ? across - deep * Math.sqrt(1 - k * k) : null;
  };
  if (isEllipse(el)) return round(Math.max(half, 1e-9), across);
  const radius = nodeRadius(el);
  if (radius !== null) return round(radius, radius);
  const shape = shapeOf(el);
  if (shape) return shapeDepth(el, shape, side, lat);
  const rounded = (r) => corner(lat, lo, hi, r);
  // Cards that are not one rounded box keep their own outline.
  const own = elementStyle(el).radius;
  if (own !== null && kind !== "ai_memory" && !kind.endsWith("lifeline")) return rounded(Math.min(own, w / 2, h / 2));
  switch (kind) {
    case "system_boundary": case "partition": return rounded(16);
    case "architecture_boundary": case "graph_group": return rounded(18);
    case "nn_group": return rounded(18);
    case "state_region": return rounded(8);
    case "decision_node": case "merge_node": case "choice_pseudo": {
      const a = half - 2;
      const d = Math.abs(lat - mid);
      return d <= a ? across - (across - 2) * (1 - d / a) : null;
    }
    case "fork_node": case "join_node": case "fork_bar": case "join_bar": {
      const depth = corner(lat, lo, hi, Math.min(6, h / 2));
      return side === "bottom" ? depth - Math.max(0, 8 - h) : depth;
    }
    case "note": case "artifact": {
      const fold = Math.min(16, w / 4, h / 4);
      let cut = 0;
      if (side === "top") cut = Math.max(0, lat - (right - fold));
      else if (side === "right") cut = Math.max(0, y + fold - lat);
      return kind === "note" ? cut : Math.max(cut, rounded(8));
    }
    case "package": case "profile": {
      const tabEnd = x + Math.min(w * 0.46, 118) + 8;
      if (side === "top") return lat > tabEnd ? 17 : 0;
      if (side === "right") return lat < y + 17 ? right - tabEnd : 0;
      return side === "bottom" ? rounded(12) : 0;
    }
    case "node": case "device": case "execution_environment": case "container": case "process": {
      const d = Math.min(13, w / 6, h / 6);
      return side === "left" || side === "top" ? Math.max(0, lo + d - lat) : Math.max(0, lat - (hi - d));
    }
    case "send_signal":
      if (side === "left") return 6;
      if (side === "right") return 18 * off;
      return Math.max(0, (lat - (right - 18)) / 18) * across;
    case "accept_event": return side === "left" ? 16 * (1 - off) : 0;
    case "dfd_data_store":
      if (side === "left") return 22;
      if (side === "right") return 0;
      return lat >= x + 22 ? 0 : null;
    case "ai_agent": {
      const c = Math.min(16, h / 4, w / 4);
      return Math.max(0, lo + c - lat, lat - (hi - c));
    }
    case "ai_knowledge_store":
      return lateral ? 0 : Math.min(12, h / 8) * (1 - Math.sqrt(Math.max(0, 1 - off * off)));
    case "ai_data_source": {
      if (side !== "bottom") return 0;
      const t = Math.min(2, Math.max(0, (right - lat) / Math.max(1, w / 2)));
      return t <= 1 ? 8 + 24 * t * (1 - t) : 8 - 24 * (t - 1) * (2 - t);
    }
    case "ai_memory":
      if (side === "left") return lat < y + 8 ? 8 : 0;
      if (side === "top") return lat < x + 8 ? 8 : 0;
      if (side === "right") return lat > bottom - 8 ? 8 : 0;
      return lat > right - 8 ? 8 : 0;
    case "class": case "interface": case "abstract_class": case "enum": case "object": case "stereotype":
    case "metaclass": case "c4_person": case "c4_system": case "c4_external_system": case "c4_container":
    case "c4_component": case "c4_code": case "c4_database": return rounded(Math.min(12, h / 2));
    case "state": return rounded(Math.min(16, h / 2));
    case "composite_state": return rounded(Math.min(18, h / 2));
    case "action": return rounded(Math.min(18, h / 2));
    case "object_node": case "interaction_use": return rounded(8);
    case "dfd_external_entity": case "dag_node": return rounded(6);
    case "dag_input": case "dag_output": return rounded(Math.min(24, h / 2));
    case "ai_model": return rounded(10);
    case "ai_tool": case "ai_guardrail": return rounded(2);
    case "component": case "structured_classifier": case "part": return rounded(12);
    default: return 0;
  }
}

// Moves `end` along its axis-aligned segment toward `next` onto the outline.
function clipEnd(el, end, next, inside = false) {
  const dx = next.x - end.x;
  const dy = next.y - end.y;
  const horizontal = Math.abs(dy) < 0.01 && Math.abs(dx) >= 0.01;
  if (!horizontal && !(Math.abs(dx) < 0.01 && Math.abs(dy) >= 0.01)) return end;
  // With `inside` the line runs into the element: take the side behind `end`.
  const side = horizontal ? ((dx > 0) !== inside ? "right" : "left") : ((dy > 0) !== inside ? "bottom" : "top");
  const coordinate = outlineAt(el, side, horizontal ? end.y : end.x);
  if (coordinate === null) return end;
  const sign = Math.sign(horizontal ? dx : dy);
  if (((horizontal ? next.x : next.y) - coordinate) * sign <= 0.5) return end;
  return horizontal ? { x: coordinate, y: end.y } : { x: end.x, y: coordinate };
}

// Coordinate where the line at `lat` enters the drawn shape from `side`.
function outlineAt(el, side, lat) {
  const depth = outlineDepth(el, side, lat);
  if (depth === null) return null;
  const rect = rectOf(el);
  return {
    left: rect.x + depth,
    right: rect.x + rect.w - depth,
    top: rect.y + depth,
    bottom: rect.y + rect.h - depth,
  }[side];
}

// Point the midpoint ports of an element line up with (see `port_center`).
function portCenter(el) {
  const { x, y, w, h } = rectOf(el);
  const mid = { x: x + w / 2, y: y + h / 2 };
  if (NN_FIGURES.has(el.kind)) return { x: mid.x, y: y + figureArea(el).h / 2 };
  if (el.kind === "actor") return { x: mid.x, y: y + 12 + Math.min(h, 72) / 2 };
  if (el.kind === "port") return { x: mid.x, y: y + 7 + Math.max(8, Math.min(22, w - 8, h - 20)) / 2 };
  if (el.kind === "provided_interface" || el.kind === "required_interface") {
    return { x: mid.x, y: y + Math.min(30, h * 0.36) };
  }
  return mid;
}

// Largest sideways move of an end leg, and the shortest stretch kept between a
// new bend and the outline.
const LEG_SHIFT = 32;
const MIN_STUB = 16;

// Bends the end at the first point when its leg passes beside the drawn figure
// (mirrors `reach_end`). Changes `points` in place.
function reachEnd(points, el, other) {
  const end = points[0];
  const first = points.findIndex((p) => Math.abs(p.x - end.x) >= 0.01 || Math.abs(p.y - end.y) >= 0.01);
  if (first < 0) return;
  const next = points[first];
  const horizontal = Math.abs(next.y - end.y) < 0.01;
  if (!horizontal && Math.abs(next.x - end.x) >= 0.01) return;
  const along = (p) => (horizontal ? p.x : p.y);
  const across = (p) => (horizontal ? p.y : p.x);
  const at = (a, c) => (horizontal ? { x: a, y: c } : { x: c, y: a });
  const sideToward = (forward) => (horizontal ? (forward ? "right" : "left") : (forward ? "bottom" : "top"));
  const sign = Math.sign(along(next) - along(end));
  const side = sideToward(sign > 0);
  const lat = across(end);
  if (outlineAt(el, side, lat) !== null) return;
  const figure = smallFigure(el) || (NN_FIGURES.has(el.kind) ? { ...rectOf(el), h: figureArea(el).h } : rectOf(el));
  const size = horizontal ? figure.h : figure.w;
  const center = across(portCenter(el));
  // A square looks attached up to its edges, a round figure does not.
  const part = el.kind === "port" ? 0.46 : 0.3;
  const near = Math.min(Math.max(lat, center - size * part), center + size * part);
  const target = outlineAt(el, side, near) !== null ? near : center;
  const edge = outlineAt(el, side, target);
  if (edge === null) return;

  // Move the whole end leg when the rest of the route allows it.
  if (Math.abs(target - lat) <= LEG_SHIFT) {
    let run = 0;
    while (run < points.length && Math.abs(across(points[run]) - lat) < 0.01) run += 1;
    let fits;
    if (run < points.length) {
      const turn = points[run];
      const before = across(turn) - lat;
      const after = across(turn) - target;
      fits = Math.abs(along(turn) - along(points[run - 1])) < 0.01 && before * after > 0 && Math.abs(after) >= 8;
    } else {
      // A straight line: the other element has to take the new height.
      fits = outlineAt(other, sideToward(sign < 0), target) !== null;
    }
    if (fits) {
      for (let i = 0; i < run; i += 1) points[i] = at(along(points[i]), target);
      return;
    }
  }

  // Otherwise turn beside the element and come in level with the figure.
  const rect = rectOf(el);
  const border = { left: rect.x, right: rect.x + rect.w, top: rect.y, bottom: rect.y + rect.h }[side];
  let bend = edge + sign * Math.max((border - edge) * sign, MIN_STUB);
  const room = (along(next) - edge) * sign;
  if ((along(next) - bend) * sign < 4) {
    if (room < 8) return;
    bend = edge + (sign * room) / 2;
  }
  points.splice(0, first, at(edge, target), at(bend, target), at(bend, lat));
}

// Default two-bend route of a relationship that has no stored waypoints.
function orthogonalRoute(start, end) {
  const dx = end.x - start.x;
  const dy = end.y - start.y;
  // Nearly aligned ends give one straight run.
  if (Math.abs(dx) < 10) {
    const x = (start.x + end.x) / 2;
    return [{ x, y: start.y }, { x, y: end.y }];
  }
  if (Math.abs(dy) < 10) {
    const y = (start.y + end.y) / 2;
    return [{ x: start.x, y }, { x: end.x, y }];
  }
  if (Math.abs(dx) >= Math.abs(dy)) {
    const mid = (start.x + end.x) / 2;
    return [start, { x: mid, y: start.y }, { x: mid, y: end.y }, end];
  }
  const mid = (start.y + end.y) / 2;
  return [start, { x: start.x, y: mid }, { x: end.x, y: mid }, end];
}

// ---------------------------------------------------------------------------
// Lines between a container and its own content (mirrors `layout/inner.rs`).
// ---------------------------------------------------------------------------

const BACK_KINDS = new Set(["architecture_boundary", "system_boundary", "partition", "state_region", "fragment", "timing_lifeline", "graph_group", "nn_group"]);
const MIN_LENGTH = 16;
const SPREAD = 0.4;
const NODE_EDGE = 24;
const EDGE_EDGE = 16;

function isAncestor(diagram, ancestor, id) {
  let cursor = id;
  for (let i = 0; i <= (diagram.elements || []).length; i += 1) {
    const parent = elementById(diagram, cursor)?.parent;
    if (!parent) return false;
    if (parent === ancestor) return true;
    cursor = parent;
  }
  return false;
}

// The { outer, inner } elements when one end holds the other inside its box.
function nestedPair(diagram, rel) {
  if (rel.from === rel.to || diagram.kind === "sequence" || diagram.kind === "timing") return null;
  const from = elementById(diagram, rel.from);
  const to = elementById(diagram, rel.to);
  if (!from || !to) return null;
  let outer;
  let inner;
  if (isAncestor(diagram, from.id, to.id)) [outer, inner] = [from, to];
  else if (isAncestor(diagram, to.id, from.id)) [outer, inner] = [to, from];
  else return null;
  const a = rectOf(outer);
  const b = rectOf(inner);
  const held = b.x >= a.x && b.y >= a.y && b.x + b.w <= a.x + a.w && b.y + b.h <= a.y + a.h;
  return inner.kind !== "port" && held ? { outer, inner } : null;
}

function within(r, p) {
  return p.x >= r.x - 0.5 && p.x <= r.x + r.w + 0.5 && p.y >= r.y - 0.5 && p.y <= r.y + r.h + 0.5;
}

// Where the route meets the container: the last leg goes on to the border.
function outerAnchor(outer, near, next) {
  const rect = rectOf(outer);
  if (within(rect, near)) {
    const dx = near.x - next.x;
    const dy = near.y - next.y;
    if (Math.abs(dy) < 0.01 && Math.abs(dx) >= 0.01) return { x: dx > 0 ? rect.x + rect.w : rect.x, y: near.y };
    if (Math.abs(dx) < 0.01 && Math.abs(dy) >= 0.01) return { x: near.x, y: dy > 0 ? rect.y + rect.h : rect.y };
  }
  return waypointAnchor(outer, near);
}

// Liang-Barsky: true when the segment touches the rectangle.
function hits(a, b, r) {
  let t0 = 0;
  let t1 = 1;
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  for (const [p, q] of [[-dx, a.x - r.x], [dx, r.x + r.w - a.x], [-dy, a.y - r.y], [dy, r.y + r.h - a.y]]) {
    if (Math.abs(p) < 1e-12) {
      if (q < 0) return false;
    } else if (p < 0) {
      t0 = Math.max(t0, q / p);
    } else {
      t1 = Math.min(t1, q / p);
    }
  }
  return t0 <= t1;
}

function linePenalty(diagram, { outer, inner }, a, b, others) {
  let sum = 0;
  for (const el of diagram.elements || []) {
    if (el.id === outer.id || el.id === inner.id || BACK_KINDS.has(el.kind) || isAncestor(diagram, el.id, inner.id) || isAncestor(diagram, inner.id, el.id)) continue;
    const r = rectOf(el);
    if (hits(a, b, r)) sum += 1000;
    else if (hits(a, b, { x: r.x - NODE_EDGE, y: r.y - NODE_EDGE, w: r.w + 2 * NODE_EDGE, h: r.h + 2 * NODE_EDGE })) sum += 10;
  }
  const flat = Math.abs(a.y - b.y) < 0.01;
  const along = (p) => (flat ? p.x : p.y);
  const across = (p) => (flat ? p.y : p.x);
  const lo = Math.min(along(a), along(b));
  const hi = Math.max(along(a), along(b));
  for (const route of others) {
    for (let i = 1; i < route.length; i += 1) {
      const p = route[i - 1];
      const q = route[i];
      if (Math.abs(across(p) - across(q)) < 0.01) {
        const overlap = Math.min(Math.max(along(p), along(q)), hi) - Math.max(Math.min(along(p), along(q)), lo);
        if (Math.abs(across(p) - across(a)) < EDGE_EDGE - 0.01 && overlap > 0.5) sum += 500;
      } else if (Math.abs(along(p) - along(q)) < 0.01 && along(p) > lo + 0.5 && along(p) < hi - 0.5
        && Math.min(across(p), across(q)) < across(a) && Math.max(across(p), across(q)) > across(a)) {
        sum += 5;
      }
    }
  }
  return sum;
}

// The straight line between the two ends, in the direction of the relationship.
function innerRoute(diagram, rel, pair, others) {
  const { outer, inner } = pair;
  const a = rectOf(outer);
  const b = rectOf(inner);
  if (inner.kind === "actor") {
    b.y += 12;
    b.h = Math.min(b.h, 72);
  }
  const center = portCenter(inner);
  let best = null;
  for (const side of ["right", "left", "bottom", "top"]) {
    const flat = side === "right" || side === "left";
    const mid = flat ? center.y : center.x;
    const size = flat ? b.h : b.w;
    const length = {
      right: a.x + a.w - (b.x + b.w), left: b.x - a.x, bottom: a.y + a.h - (b.y + b.h), top: b.y - a.y,
    }[side];
    if (length < 1) continue;
    for (let step = 0; step < 64; step += 1) {
      const offset = Math.ceil(step / 2) * (step % 2 === 1 ? 1 : -1) * EDGE_EDGE;
      if (Math.abs(offset) > size * SPREAD) break;
      const lat = mid + offset;
      if (outlineAt(inner, side, lat) === null || outlineAt(outer, side, lat) === null) continue;
      const [from, to] = {
        right: [{ x: a.x + a.w, y: lat }, { x: b.x + b.w, y: lat }],
        left: [{ x: a.x, y: lat }, { x: b.x, y: lat }],
        bottom: [{ x: lat, y: a.y + a.h }, { x: lat, y: b.y + b.h }],
        top: [{ x: lat, y: a.y }, { x: lat, y: b.y }],
      }[side];
      let cost = linePenalty(diagram, pair, from, to, others);
      if (side === "top") cost += 100;
      if (length < MIN_LENGTH) cost += 200;
      if (!best || cost < best.cost - 0.01 || (cost < best.cost + 0.01 && length < best.length - 0.01)) {
        best = { cost, length, from, to };
      }
    }
  }
  if (!best) return null;
  return rel.from === outer.id ? [best.from, best.to] : [best.to, best.from];
}

// The line drawn without waypoints: clear of the earlier relationships between
// the same two elements.
function defaultInnerRoute(diagram, rel, pair) {
  const drawn = [];
  for (const other of diagram.relationships || []) {
    if (other.id === rel.id) break;
    if ((other.from === rel.from && other.to === rel.to) || (other.from === rel.to && other.to === rel.from)) {
      const points = innerRoute(diagram, other, pair, drawn);
      if (points) drawn.push(points);
    }
  }
  return innerRoute(diagram, rel, pair, drawn);
}

// Polyline used to draw a relationship (mirrors `relationship_points`): the
// route between the element boxes with both ends moved onto the drawn outlines.
export function relationshipPoints(diagram, rel) {
  const points = boxPoints(diagram, rel);
  if (points.length < 2) return points;
  const from = elementById(diagram, rel.from);
  const to = elementById(diagram, rel.to);
  const nested = nestedPair(diagram, rel);
  const last = () => points.length - 1;
  if (nested) {
    const outerFirst = rel.from === nested.outer.id;
    if (outerFirst) points.reverse();
    // The inner end is now first.
    reachEnd(points, nested.inner, nested.outer);
    points[0] = clipEnd(nested.inner, points[0], points[1]);
    points[last()] = clipEnd(nested.outer, points[last()], points[last() - 1], true);
    if (outerFirst) points.reverse();
    return points;
  }
  reachEnd(points, from, to);
  points.reverse();
  reachEnd(points, to, from);
  points.reverse();
  points[0] = clipEnd(from, points[0], points[1]);
  points[last()] = clipEnd(to, points[last()], points[last() - 1]);
  return points;
}

// The polyline between the bounding boxes, as the router plans it.
function boxPoints(diagram, rel) {
  const from = elementById(diagram, rel.from);
  const to = elementById(diagram, rel.to);
  if (!from || !to) return [];
  const routed = Array.isArray(rel.waypoints) && rel.waypoints.some((p) => p && finite(p.x) && finite(p.y));
  if (rel.from === rel.to && !routed) {
    const r = rectOf(from);
    const x0 = r.x + r.w;
    const y0 = r.y + r.h * 0.32;
    const top = r.y - 6;
    return [
      { x: x0, y: y0 },
      { x: x0 + 42, y: y0 },
      { x: x0 + 42, y: top },
      { x: r.x + r.w * 0.62, y: top },
      { x: r.x + r.w * 0.62, y: r.y },
    ];
  }
  const waypoints = Array.isArray(rel.waypoints)
    ? rel.waypoints.filter((p) => p && finite(p.x) && finite(p.y)).map((p) => ({ x: Number(p.x), y: Number(p.y) }))
    : [];
  const nested = nestedPair(diagram, rel);
  if (nested) {
    // Waypoints outside the container belong to an earlier position.
    const stale = !rel.locked && waypoints.some((p) => !within(rectOf(nested.outer), p));
    if (!waypoints.length || stale) {
      const line = defaultInnerRoute(diagram, rel, nested);
      if (line) return line;
    }
  }
  if (waypoints.length) {
    let start = waypointAnchor(from, waypoints[0]);
    let end = waypointAnchor(to, waypoints[waypoints.length - 1]);
    if (nested && nested.outer.id === rel.from) {
      start = outerAnchor(nested.outer, waypoints[0], waypoints[1] || end);
    } else if (nested) {
      end = outerAnchor(nested.outer, waypoints[waypoints.length - 1], waypoints[waypoints.length - 2] || start);
    }
    return [start, ...waypoints, end];
  }
  const start = anchorPoint(from, rectCenter(rectOf(to)));
  const end = anchorPoint(to, rectCenter(rectOf(from)));
  return orthogonalRoute(start, end);
}
