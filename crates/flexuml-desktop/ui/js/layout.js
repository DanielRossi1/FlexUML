// Layout guardrails, automatic placement and deterministic auto-layout.
// This module mirrors the pure domain logic in `flexuml-domain/src/layout.rs`
// so the browser mock and canvas interactions behave like the desktop backend.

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
  };
}

export function optionsToDto(options) {
  const resolved = normalizeLayoutOptions(options);
  return {
    nodeNode: resolved.nodeNode,
    nodeEdge: resolved.nodeEdge,
    edgeEdge: resolved.edgeEdge,
    includeIsolated: !!resolved.includeIsolated,
  };
}

function finite(value) {
  return Number.isFinite(Number(value));
}

export function rectOf(el) {
  return { x: Number(el.x) || 0, y: Number(el.y) || 0, w: Number(el.width) || 0, h: Number(el.height) || 0 };
}

function rectRight(r) { return r.x + r.w; }
function rectBottom(r) { return r.y + r.h; }
function rectCenter(r) { return { x: r.x + r.w / 2, y: r.y + r.h / 2 }; }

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
  return { overlap: false, distance: Math.hypot(dx, dy) };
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
    const start = anchorPoint(from, waypoints[0]);
    const end = anchorPoint(to, waypoints[waypoints.length - 1]);
    return [start, ...waypoints.map((p) => ({ x: Number(p.x), y: Number(p.y) })), end];
  }
  const cf = rectCenter(rectOf(from));
  const ct = rectCenter(rectOf(to));
  const start = anchorPoint(from, ct);
  const end = anchorPoint(to, cf);
  return orthogonalRoute(start, end);
}

function segmentLength(a, b) {
  return Math.hypot(b.x - a.x, b.y - a.y);
}

function segmentsOf(points) {
  const out = [];
  for (let i = 1; i < points.length; i++) {
    if (segmentLength(points[i - 1], points[i]) > 0.5) out.push([points[i - 1], points[i]]);
  }
  return out;
}

function segmentIntersectsRect(a, b, rect) {
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  let t0 = 0;
  let t1 = 1;
  const p = [-dx, dx, -dy, dy];
  const q = [a.x - rect.x, rect.x + rect.w - a.x, a.y - rect.y, rect.y + rect.h - a.y];
  for (let i = 0; i < 4; i++) {
    if (Math.abs(p[i]) < 1e-12) {
      if (q[i] < 0) return false;
    } else {
      const r = q[i] / p[i];
      if (p[i] < 0) {
        if (r > t1) return false;
        if (r > t0) t0 = r;
      } else {
        if (r < t0) return false;
        if (r < t1) t1 = r;
      }
    }
  }
  return t0 <= t1;
}

function parallelSegmentViolation(a1, a2, b1, b2, margin) {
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
  if (overlap <= 4.0) return null;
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

function containsOtherElement(diagram, container) {
  const outer = rectOf(container);
  if (outer.w <= 0 || outer.h <= 0) return false;
  return (diagram.elements || []).some((other) => {
    if (other.id === container.id) return false;
    if (other.parent === container.id) return true;
    const rect = rectOf(other);
    const c = rectCenter(rect);
    const centerInside = c.x >= outer.x && c.x <= rectRight(outer) && c.y >= outer.y && c.y <= rectBottom(outer);
    const overlaps = !rectRelation(rect, outer).overlap === false;
    return centerInside || overlaps;
  });
}

function makeIssue(kind, message, elements = [], relationships = []) {
  return { kind, message, elements, relationships };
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

  for (const [rel, points] of routed) {
    const segments = segmentsOf(points);
    if (!segments.length) continue;
    for (const element of active) {
      if (element.id === rel.from || element.id === rel.to) continue;
      if (isAncestorElement(diagram, element.id, rel.from) || isAncestorElement(diagram, element.id, rel.to)) continue;
      const base = rectOf(element);
      const zone = {
        x: base.x - opts.nodeEdge,
        y: base.y - opts.nodeEdge,
        w: base.w + opts.nodeEdge * 2,
        h: base.h + opts.nodeEdge * 2,
      };
      if (segments.some(([a, b]) => segmentIntersectsRect(a, b, zone))) {
        issues.push(makeIssue("edge_near_node",
          `relationship \`${rel.id}\` is closer than ${opts.nodeEdge.toFixed(1)} to element \`${element.id}\``,
          [element.id], [rel.id]));
      }
    }
  }

  for (let i = 0; i < routed.length; i++) {
    for (let j = i + 1; j < routed.length; j++) {
      const [ra, pa] = routed[i];
      const [rb, pb] = routed[j];
      if (ra.from === rb.from || ra.from === rb.to || ra.to === rb.from || ra.to === rb.to) continue;
      const segA = segmentsOf(pa);
      const segB = segmentsOf(pb);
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
    el.x = Math.round(x);
    el.y = Math.round(rowY);
    occupied.push(rectOf(el));
    cursor = el.x + el.width + gap;
  }
  const dy = Number.isFinite(oldTop) ? rowY - oldTop : 0;
  for (const el of diagram.elements || []) {
    if (el.kind === "activation" && el.parent) {
      const lifeline = elementById(diagram, el.parent);
      if (lifeline && !el.locked) {
        el.x = Math.round(lifeline.x + lifeline.width / 2 - el.width / 2);
        el.y = Math.round(el.y + dy);
      }
    }
  }
  const lifelineRects = lifelines.map(({ el }) => rectOf(el));
  if (lifelineRects.length) {
    const minX = Math.min(...lifelineRects.map((r) => r.x));
    const maxX = Math.max(...lifelineRects.map((r) => rectRight(r)));
    for (const el of diagram.elements || []) {
      if (el.kind === "fragment" && !el.parent && !el.locked) {
        el.x = Math.round(minX - 32);
        el.width = Math.max(maxX - minX + 64, el.width);
        el.y = Math.round(el.y + dy);
      }
    }
    for (const el of diagram.elements || []) {
      if (el.kind === "fragment" && el.parent && !el.locked) el.y = Math.round(el.y + dy);
    }
  }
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
    const newX = lane.locked ? oldX : Math.round(left);
    const newY = lane.locked ? oldY : Math.round(yCursor);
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
      state.x = Math.round(x);
      state.y = Math.round(y);
      occupied.push(rectOf(state));
      cursorX = state.x + state.width + stateGap;
      maxRight = Math.max(maxRight, state.x + state.width);
    }
    if (!lane.locked) lane.width = Math.max(lane.width, maxRight - newX + 28, 620);
  }
}

function layoutStructural(diagram, options, direction) {
  const opts = normalizeLayoutOptions(options);
  const elements = diagram.elements || [];
  const nodes = elements
    .map((el, index) => ({ el, index }))
    .filter(({ el }) => !isExemptElement(el))
    .map(({ el }) => el.id);
  if (!nodes.length) return;
  const nodeIds = new Set(nodes);
  const lr = direction !== "top-to-bottom";

  const indegree = new Map(nodes.map((id) => [id, 0]));
  const adjacency = new Map(nodes.map((id) => [id, []]));
  const rels = (diagram.relationships || [])
    .filter((rel) => rel.from !== rel.to && nodeIds.has(rel.from) && nodeIds.has(rel.to))
    .slice()
    .sort((a, b) => a.id.localeCompare(b.id));
  for (const rel of rels) {
    const list = adjacency.get(rel.from);
    if (list && !list.includes(rel.to)) {
      list.push(rel.to);
      indegree.set(rel.to, (indegree.get(rel.to) || 0) + 1);
    }
  }
  const ready = nodes.filter((id) => indegree.get(id) === 0).sort();
  const layer = new Map(nodes.map((id) => [id, 0]));
  const processed = new Set();
  while (ready.length) {
    const id = ready.shift();
    processed.add(id);
    const current = layer.get(id) || 0;
    const targets = (adjacency.get(id) || []).slice().sort();
    for (const target of targets) {
      layer.set(target, Math.max(layer.get(target) || 0, current + 1));
      const degree = (indegree.get(target) || 0) - 1;
      indegree.set(target, Math.max(0, degree));
      if (degree === 0 && !ready.includes(target) && !processed.has(target)) {
        ready.push(target);
        ready.sort();
      }
    }
  }
  if (processed.size < nodes.length) {
    const base = Math.max(0, ...layer.values()) + 1;
    const leftovers = nodes.filter((id) => !processed.has(id)).sort();
    leftovers.forEach((id, offset) => layer.set(id, base + Math.floor(offset / 3)));
  }

  const columns = new Map();
  for (const id of nodes) {
    const el = elementById(diagram, id);
    const col = layer.get(id) || 0;
    if (!columns.has(col)) columns.set(col, []);
    columns.get(col).push({ el, id });
  }
  for (const entries of columns.values()) {
    entries.sort((a, b) => (a.el.y - b.el.y) || a.id.localeCompare(b.id));
  }

  const margin = Math.max(opts.nodeNode, 24);
  const sweepGap = Math.max(opts.nodeNode + 48, 72);
  const activeEls = elements.filter((el) => !isExemptElement(el));
  const originX = activeEls.length ? Math.min(...activeEls.map((el) => Number(el.x) || 0)) : 60;
  const originY = activeEls.length ? Math.min(...activeEls.map((el) => Number(el.y) || 0)) : 60;
  const original = new Map(elements.map((el) => [el.id, rectOf(el)]));
  const occupied = elements.filter((el) => !isExemptElement(el) && el.locked).map(rectOf);
  const gap = Math.max(opts.nodeNode + 36, 60);
  let cursorPrimary = lr ? originX : originY;
  const lanes = Array.from(columns.entries()).sort((a, b) => a[0] - b[0]);

  for (const [, entries] of lanes) {
    const maxPrimary = Math.max(0, ...entries.map(({ el }) => (lr ? el.width : el.height)));
    let cursorSecondary = lr ? originY : originX;
    for (const { id } of entries) {
      const el = elementById(diagram, id);
      if (!el) continue;
      if (el.locked) {
        const secondaryEnd = lr ? el.y + el.height : el.x + el.width;
        cursorSecondary = Math.max(cursorSecondary, secondaryEnd + gap);
        continue;
      }
      let x;
      let y;
      if (lr) { x = cursorPrimary; y = cursorSecondary; }
      else { x = cursorSecondary; y = cursorPrimary; }
      let attempts = 0;
      while (!rectFree({ x, y, w: el.width, h: el.height }, occupied, margin) && attempts < 400) {
        if (lr) y += Math.max(opts.nodeNode + 24, 48);
        else x += Math.max(opts.nodeNode + 24, 48);
        attempts += 1;
      }
      el.x = Math.round(x);
      el.y = Math.round(y);
      occupied.push(rectOf(el));
      cursorSecondary = lr ? el.y + el.height + gap : el.x + el.width + gap;
    }
    cursorPrimary += maxPrimary + sweepGap;
  }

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
          if (area < bestArea || (area === bestArea && (!owner || id < owner))) {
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
    el.x = Math.round(el.x + dx);
    el.y = Math.round(el.y + dy);
  }
}

function segmentHitsRect(a, b, rect) {
  return segmentIntersectsRect(a, b, {
    x: rect.x - 4, y: rect.y - 4, w: rect.w + 8, h: rect.h + 8,
  });
}

// Simple orthogonal obstacle-avoiding router used to create editable waypoints
// after auto-layout on structural diagrams. Falls back to the direct route.
function obstacleRoute(diagram, rel) {
  const from = elementById(diagram, rel.from);
  const to = elementById(diagram, rel.to);
  if (!from || !to || rel.from === rel.to) return [];
  const obstacles = (diagram.elements || [])
    .filter((el) => !isExemptElement(el))
    .filter((el) => el.id !== from.id && el.id !== to.id)
    .filter((el) => !isAncestorElement(diagram, el.id, from.id) && !isAncestorElement(diagram, el.id, to.id))
    .map(rectOf);
  if (!obstacles.length) return [];
  const start = anchorPoint(from, rectCenter(rectOf(to)));
  const end = anchorPoint(to, rectCenter(rectOf(from)));
  const base = orthogonalRoute(start, end);
  const blocked = base.some((p, i) => i > 0 && obstacles.some((rect) => segmentHitsRect(base[i - 1], p, rect)));
  if (!blocked) return [];
  const candidates = [];
  const fromR = rectOf(from);
  const toR = rectOf(to);
  const mr = rectCenter(fromR);
  const mt = rectCenter(toR);
  // Candidate horizontal/vertical detours around the bounding box.
  const ys = [
    Math.min(fromR.y, toR.y) - 48,
    Math.max(rectBottom(fromR), rectBottom(toR)) + 48,
    (fromR.y + fromR.h / 2 + toR.y + toR.h / 2) / 2,
  ];
  const xs = [
    Math.min(fromR.x, toR.x) - 48,
    Math.max(rectRight(fromR), rectRight(toR)) + 48,
    (fromR.x + fromR.w / 2 + toR.x + toR.w / 2) / 2,
  ];
  for (const y of ys) {
    candidates.push([{ x: mr.x, y }, { x: mt.x, y }]);
  }
  for (const x of xs) {
    candidates.push([{ x, y: mr.y }, { x, y: mt.y }]);
  }
  const existing = [];
  for (const prev of diagram.relationships || []) {
    if (prev.id === rel.id) continue;
    if (prev.from === rel.from || prev.from === rel.to || prev.to === rel.from || prev.to === rel.to) continue;
    for (const seg of segmentsOf(relationshipPoints(diagram, prev))) existing.push(seg);
  }
  let best = null;
  let bestPenalty = Infinity;
  for (const middle of candidates) {
    const points = [start, ...middle, end];
    let ok = true;
    let penalty = 0;
    for (const [a, b] of segmentsOf(points)) {
      for (const rect of obstacles) {
        if (segmentHitsRect(a, b, rect)) { ok = false; break; }
      }
      if (!ok) break;
      for (const [c, d] of existing) {
        const violation = parallelSegmentViolation(a, b, c, d, 12);
        if (violation) { penalty += 10 + violation.distance; }
      }
      penalty += segmentLength(a, b) * 0.01;
    }
    if (!ok) continue;
    if (penalty < bestPenalty) {
      bestPenalty = penalty;
      best = middle;
    }
  }
  return best || [];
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
    for (const rel of next.relationships) {
      if (rel.from === rel.to) continue;
      const waypoints = obstacleRoute(next, rel);
      if (waypoints.length) rel.waypoints = waypoints;
    }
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
