// Pure geometry for multi-selection: alignment, distribution, marquee and
// container reduction. Boxes are { id, x, y, w, h, locked? }. No DOM here.

export function boundsOf(boxes) {
  if (!boxes.length) return null;
  const x1 = Math.min(...boxes.map((b) => b.x));
  const y1 = Math.min(...boxes.map((b) => b.y));
  const x2 = Math.max(...boxes.map((b) => b.x + b.w));
  const y2 = Math.max(...boxes.map((b) => b.y + b.h));
  return { x: x1, y: y1, w: x2 - x1, h: y2 - y1 };
}

// Ids whose ancestors are not in the set: a selected container already carries
// its children, so they must not be moved a second time.
export function topLevelIds(ids, parentOf) {
  const set = new Set(ids);
  return ids.filter((id) => {
    let parent = parentOf(id);
    let guard = 0;
    while (parent && guard++ < 64) {
      if (set.has(parent)) return false;
      parent = parentOf(parent);
    }
    return true;
  });
}

// Map id -> { dx, dy } aligning every unlocked box to the selection bounds
// (locked boxes count for the bounds but never move).
export function alignMoves(boxes, mode) {
  const moves = new Map();
  const b = boundsOf(boxes);
  if (!b || boxes.length < 2) return moves;
  for (const box of boxes) {
    if (box.locked) continue;
    let dx = 0, dy = 0;
    if (mode === "left") dx = b.x - box.x;
    else if (mode === "right") dx = b.x + b.w - (box.x + box.w);
    else if (mode === "hcenter") dx = b.x + b.w / 2 - (box.x + box.w / 2);
    else if (mode === "top") dy = b.y - box.y;
    else if (mode === "bottom") dy = b.y + b.h - (box.y + box.h);
    else if (mode === "vcenter") dy = b.y + b.h / 2 - (box.y + box.h / 2);
    dx = Math.round(dx);
    dy = Math.round(dy);
    if (dx || dy) moves.set(box.id, { dx, dy });
  }
  return moves;
}

// Equal gaps between consecutive boxes along `axis` ("x" or "y"). The two
// outermost boxes stay, needs at least three. Locked boxes do not move.
export function distributeMoves(boxes, axis) {
  const moves = new Map();
  if (boxes.length < 3) return moves;
  const pos = axis === "x" ? "x" : "y";
  const size = axis === "x" ? "w" : "h";
  const sorted = [...boxes].sort((a, b) => a[pos] - b[pos]);
  const first = sorted[0];
  const last = sorted[sorted.length - 1];
  const span = last[pos] + last[size] - first[pos];
  const total = sorted.reduce((sum, box) => sum + box[size], 0);
  const gap = (span - total) / (sorted.length - 1);
  let cursor = first[pos] + first[size] + gap;
  for (let i = 1; i < sorted.length - 1; i += 1) {
    const box = sorted[i];
    const delta = Math.round(cursor - box[pos]);
    if (delta && !box.locked) moves.set(box.id, axis === "x" ? { dx: delta, dy: 0 } : { dx: 0, dy: delta });
    cursor += box[size] + gap;
  }
  return moves;
}

// Boxes fully inside the marquee rectangle { x, y, w, h }.
export function boxesInside(boxes, rect) {
  return boxes.filter((b) => b.x >= rect.x && b.y >= rect.y
    && b.x + b.w <= rect.x + rect.w && b.y + b.h <= rect.y + rect.h);
}

// ---------------------------------------------------------------------------
// Containment. Elements are { id, kind, x, y, width, height, parent, locked }.
// `isBack(kind)` tells the catalog's background layer kinds.
// ---------------------------------------------------------------------------

// Front kinds that hold children in the renderers and exporters, on top of the
// catalog's background layers. The domain itself only rejects cycles.
const FRONT_CONTAINER_KINDS = new Set([
  "package", "profile", "component", "node", "device", "execution_environment", "container",
  "process", "structured_classifier", "composite_state", "ai_agent",
]);

// Ports, timing lanes, lifelines and activation bars keep their own rules.
const FIXED_KINDS = new Set([
  "port", "timing_state", "timing_lifeline", "activation",
  "lifeline", "actor_lifeline", "boundary_lifeline", "control_lifeline", "entity_lifeline",
]);

export function mayHaveContainer(kind) {
  return !FIXED_KINDS.has(kind);
}

export function canContain(parentKind, childKind, isBack) {
  if (!mayHaveContainer(childKind) || parentKind === "timing_lifeline") return false;
  if (!isBack(parentKind) && !FRONT_CONTAINER_KINDS.has(parentKind)) return false;
  if (childKind === "state_region") return parentKind === "composite_state";
  if (parentKind === "fragment") return childKind === "fragment" || childKind === "note";
  if (parentKind === "ai_agent") return childKind !== "actor" && !isBack(childKind);
  return true;
}

// Ids of `id` and everything nested inside it.
export function subtreeIds(elements, id) {
  const out = new Set([id]);
  let grew = true;
  while (grew) {
    grew = false;
    for (const el of elements) {
      if (el.parent && out.has(el.parent) && !out.has(el.id)) {
        out.add(el.id);
        grew = true;
      }
    }
  }
  return out;
}

function ancestorIds(elements, id) {
  const byId = new Map(elements.map((el) => [el.id, el]));
  const out = [];
  let parent = byId.get(id)?.parent;
  while (parent && byId.has(parent) && !out.includes(parent)) {
    out.push(parent);
    parent = byId.get(parent).parent;
  }
  return out;
}

// Containers that `child` may be put into, never one of its own descendants.
export function containerChoices(elements, child, isBack) {
  const own = subtreeIds(elements, child.id);
  return elements.filter((el) => !own.has(el.id) && canContain(el.kind, child.kind, isBack));
}

function holdsBox(outer, box) {
  return box.x >= outer.x && box.y >= outer.y
    && box.x + box.width <= outer.x + outer.width && box.y + box.height <= outer.y + outer.height
    && outer.width * outer.height > box.width * box.height;
}

function holdsCentre(outer, box) {
  const x = box.x + box.width / 2;
  const y = box.y + box.height / 2;
  return x >= outer.x && x <= outer.x + outer.width && y >= outer.y && y <= outer.y + outer.height;
}

// Smallest (then deepest) candidate accepted by `test`.
function innermost(elements, candidates, test) {
  let best = null;
  let bestKey = null;
  for (const el of candidates) {
    if (!test(el)) continue;
    const key = [el.width * el.height, -ancestorIds(elements, el.id).length];
    if (!best || key[0] < bestKey[0] || (key[0] === bestKey[0] && key[1] < bestKey[1])) {
      best = el;
      bestKey = key;
    }
  }
  return best;
}

export function containerAtPoint(elements, childKind, point, isBack, allow = () => true) {
  return innermost(
    elements,
    elements.filter((el) => canContain(el.kind, childKind, isBack)),
    (el) => holdsPoint(el, point) && allow(el),
  );
}

function holdsPoint(box, point) {
  return point.x >= box.x && point.x <= box.x + box.width && point.y >= box.y && point.y <= box.y + box.height;
}

// Parent of `child` after a move from `before` ({ x, y, width, height }).
// Elements in `moving` travel with it and never adopt it.
export function parentAfterMove(elements, child, before, moving, isBack, accepts = (el) => holdsBox(el, child)) {
  const current = child.parent || null;
  if (child.locked || !mayHaveContainer(child.kind)) return current;
  const candidates = containerChoices(elements, child, isBack).filter((el) => !moving.has(el.id));
  const found = innermost(elements, candidates, accepts);
  const parent = current ? elements.find((el) => el.id === current) : null;
  const stays = parent && holdsCentre(parent, child);
  if (found) {
    // An outer container never takes over while the child is still on its parent.
    if (stays && ancestorIds(elements, parent.id).includes(found.id)) return current;
    return found.id;
  }
  // A child that was already outside its parent is left as it is.
  return parent && !stays && holdsCentre(parent, before) ? null : current;
}

// Space the domain keeps around children and the title band of a container.
export function containerPadding(margins) {
  return Math.ceil(Math.max(margins.nodeNode, 24, margins.nodeEdge + margins.edgeEdge + 1));
}

export function headerHeight(kind, isBack) {
  if (kind === "package" || kind === "profile") return 56;
  if (kind === "composite_state") return 38;
  if (kind === "state_region") return 28;
  return isBack(kind) ? 44 : 64;
}

export function innerArea(container, margins, isBack) {
  const pad = containerPadding(margins);
  const top = headerHeight(container.kind, isBack);
  return { x: container.x + pad, y: container.y + top, width: container.width - 2 * pad, height: container.height - top - pad };
}

export function insideArea(box, area) {
  return box.x >= area.x - 0.5 && box.y >= area.y - 0.5
    && box.x + box.width <= area.x + area.width + 0.5 && box.y + box.height <= area.y + area.height + 0.5;
}

// Free top left position for a box of `size` among `siblings`, starting at the
// inner corner of the container. Falls back to below the siblings.
export function freeSpot(area, size, siblings, gap, preferred = null) {
  const free = (x, y) => siblings.every((s) => x >= s.x + s.width + gap || x + size.width + gap <= s.x
    || y >= s.y + s.height + gap || y + size.height + gap <= s.y);
  if (preferred && free(preferred.x, preferred.y)) return preferred;
  const right = area.x + Math.max(0, area.width - size.width);
  const bottom = Math.max(area.y, ...siblings.map((s) => s.y + s.height + gap));
  const columns = [area.x, ...siblings.map((s) => s.x + s.width + gap)].filter((x) => x >= area.x && x <= right).sort((a, b) => a - b);
  const rows = [area.y, ...siblings.map((s) => s.y + s.height + gap)].filter((y) => y >= area.y).sort((a, b) => a - b);
  for (const y of rows) {
    for (const x of columns) if (free(x, y)) return { x: Math.round(x), y: Math.round(y) };
  }
  return { x: Math.round(area.x), y: Math.round(bottom) };
}

// Where `child` goes when placed in `host`: as close to where it is as the
// inner area and the other children allow.
export function spotIn(elements, host, child, margins, isBack) {
  const area = innerArea(host, margins, isBack);
  const siblings = elements.filter((el) => el.parent === host.id && el.id !== child.id && el.kind !== "port");
  const clamped = (value, start, room) => Math.round(Math.min(Math.max(value, start), start + Math.max(0, room)));
  const wanted = {
    x: clamped(child.x, area.x, area.width - child.width),
    y: clamped(child.y, area.y, area.height - child.height),
  };
  return freeSpot(area, child, siblings, margins.nodeNode, wanted);
}

// A locked container cannot grow: it takes `child` only with room for it.
export function hasRoom(elements, host, child, margins, isBack) {
  const spot = spotIn(elements, host, child, margins, isBack);
  return insideArea({ ...spot, width: child.width, height: child.height }, innerArea(host, margins, isBack));
}

// What dropping a dragged `child` does: its parent, and whether it has to be
// placed inside it. A box that fits needs to be inside the container, or to
// have its centre and the pointer inside. A bigger box follows the pointer.
// Without a pointer (not the grabbed element) the box must be fully inside.
export function dropOutcome(elements, child, before, moving, isBack, margins, pointer = null) {
  const toPlace = new Set();
  const accepts = !pointer ? undefined : (host) => {
    const area = innerArea(host, margins, isBack);
    const fits = child.width <= area.width && child.height <= area.height;
    if (fits && holdsBox(host, child)) return true;
    if (!holdsPoint(host, pointer) || (fits && !holdsCentre(host, child))) return false;
    if (host.locked && !hasRoom(elements, host, child, margins, isBack)) return false;
    toPlace.add(host.id);
    return true;
  };
  const parent = parentAfterMove(elements, child, before, moving, isBack, accepts);
  return { parent, place: parent !== (child.parent || null) && toPlace.has(parent) };
}

// Bends of the arrows between a container and its own content after a move
// from `previous`. They travel with both ends and are dropped when one end
// moves alone, so the line never goes back to where the element was.
// Returns a Map of relationship id to waypoints.
export function innerWaypoints(elements, previous, moved) {
  const out = new Map();
  const now = new Map(elements.map((el) => [el.id, el]));
  const was = new Map(previous.elements.map((el) => [el.id, el]));
  const delta = (id) => ({ x: now.get(id).x - was.get(id).x, y: now.get(id).y - was.get(id).y });
  for (const rel of previous.relationships) {
    if (rel.locked || rel.from === rel.to || !rel.waypoints?.length) continue;
    if (!moved.has(rel.from) && !moved.has(rel.to)) continue;
    if (![rel.from, rel.to].every((id) => now.has(id) && was.has(id))) continue;
    if (!subtreeIds(previous.elements, rel.from).has(rel.to) && !subtreeIds(previous.elements, rel.to).has(rel.from)) continue;
    const a = delta(rel.from);
    const b = delta(rel.to);
    const together = a.x === b.x && a.y === b.y;
    out.set(rel.id, together ? rel.waypoints.map((p) => ({ x: p.x + a.x, y: p.y + a.y })) : []);
  }
  return out;
}
