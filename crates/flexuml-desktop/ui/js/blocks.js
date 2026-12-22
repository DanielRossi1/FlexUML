// Blocks: fragments of a diagram that are inserted like one element. The library
// comes from the catalog, own blocks from the settings store.
// A block is { id, label, group, diagrams?, elements, relationships, images? }
// with element positions relative to 0,0.

import { isPicture, usedImages, addImage } from "./images.js";

export const BLOCK_FILE_FORMAT = "flexuml-blocks";
const MAX_ELEMENTS = 200;

const text = (value, max = 80) => (typeof value === "string" ? value.trim().slice(0, max) : "");

// Checks a block from a file or the store. Returns a clean copy or throws.
// `known` has the element and relationship specs, `normalize` cleans a diagram.
export function validateBlock(raw, { elementSpecs, relSpecs }, normalize) {
  const fail = (why) => {
    throw new Error(why);
  };
  if (!raw || typeof raw !== "object") fail("a block is not an object");
  const label = text(raw.label);
  if (!label) fail("a block has no name");
  const where = `block «${label}»`;
  if (!Array.isArray(raw.elements) || !raw.elements.length) fail(`${where} has no elements`);
  if (raw.elements.length > MAX_ELEMENTS) fail(`${where} has too many elements`);
  if (raw.relationships !== undefined && !Array.isArray(raw.relationships)) fail(`${where} has bad relationships`);
  const ids = new Set();
  for (const el of raw.elements) {
    if (!el || typeof el.id !== "string" || !el.id || ids.has(el.id)) fail(`${where} has a missing or repeated element id`);
    ids.add(el.id);
    if (!Object.prototype.hasOwnProperty.call(elementSpecs, el.kind)) fail(`${where} has the unknown element kind «${el.kind}»`);
    if (![el.x, el.y, el.width, el.height].every((n) => typeof n === "number" && Number.isFinite(n) && Math.abs(n) <= 100000)
      || el.width <= 0 || el.height <= 0) fail(`${where} has a bad position or size`);
  }
  for (const rel of raw.relationships || []) {
    if (!rel || typeof rel.id !== "string" || !Object.prototype.hasOwnProperty.call(relSpecs, rel.kind)) fail(`${where} has an unknown relationship`);
    if (!ids.has(rel.from) || !ids.has(rel.to)) fail(`${where} has a relationship to a missing element`);
  }
  const images = {};
  for (const [id, uri] of Object.entries(raw.images || {})) {
    if (!isPicture(uri)) fail(`${where} has a picture that is not accepted`);
    images[id] = uri;
  }
  const clean = normalize({ elements: raw.elements, relationships: raw.relationships || [] });
  for (const el of clean.elements) if (el.parent && !ids.has(el.parent)) el.parent = null;
  return {
    id: text(raw.id, 60), label, group: text(raw.group),
    elements: clean.elements, relationships: clean.relationships, images,
  };
}

// The diagrams field of a library block, under the names the catalog may use.
const listedDiagrams = (block) => block.diagrams || block.diagramKinds || block.kinds || null;

// A block shows for a diagram kind that allows all its element kinds.
export function blockFits(block, spec) {
  if (!spec) return false;
  const listed = listedDiagrams(block);
  if (Array.isArray(listed) && listed.length && !listed.includes(spec.id)) return false;
  const elements = new Set(spec.elements.map((entry) => entry.id));
  const relations = new Set(spec.relationships.map((entry) => entry.id));
  return (block.elements || []).every((el) => elements.has(el.kind))
    && (block.relationships || []).every((rel) => relations.has(rel.kind));
}

export function blockBounds(block) {
  const left = Math.min(...block.elements.map((el) => el.x));
  const top = Math.min(...block.elements.map((el) => el.y));
  return {
    x: left, y: top,
    width: Math.max(...block.elements.map((el) => el.x + el.width)) - left,
    height: Math.max(...block.elements.map((el) => el.y + el.height)) - top,
  };
}

// Ids of `ids` and of everything inside them.
function withChildren(diagram, ids) {
  const all = new Set(ids);
  let grew = true;
  while (grew) {
    grew = false;
    for (const el of diagram.elements) {
      if (!all.has(el.id) && el.parent && all.has(el.parent)) {
        all.add(el.id);
        grew = true;
      }
    }
  }
  return all;
}

// The block made of the selected elements, their children and the
// relationships among them.
export function blockFromSelection(diagram, ids, label, group = "") {
  const all = withChildren(diagram, ids);
  const copy = (value) => JSON.parse(JSON.stringify(value));
  const elements = diagram.elements.filter((el) => all.has(el.id)).map(copy);
  const relationships = diagram.relationships.filter((rel) => all.has(rel.from) && all.has(rel.to)).map(copy);
  const { x, y } = blockBounds({ elements });
  for (const el of elements) {
    el.x -= x;
    el.y -= y;
    el.locked = false;
    if (el.parent && !all.has(el.parent)) el.parent = null;
  }
  for (const rel of relationships) {
    rel.waypoints = (rel.waypoints || []).map((p) => ({ x: p.x - x, y: p.y - y }));
    rel.locked = false;
  }
  return { id: "", label, group, elements, relationships, images: usedImages(diagram, elements) };
}

// New elements and relationships of a block at (x, y), with ids that are free
// in `diagram`. Pictures of the block are added to the diagram.
export function placeBlock(block, diagram, x, y, uniqueId) {
  const copy = (value) => JSON.parse(JSON.stringify(value));
  const origin = blockBounds(block);
  const dx = Math.round(x) - origin.x;
  const dy = Math.round(y) - origin.y;
  const elementIds = new Set(diagram.elements.map((el) => el.id));
  const relIds = new Set(diagram.relationships.map((rel) => rel.id));
  const map = new Map();
  for (const el of block.elements) {
    const id = uniqueId(el.kind, elementIds);
    elementIds.add(id);
    map.set(el.id, id);
  }
  const elements = block.elements.map((source) => {
    const el = {
      name: "", text: "", stereotype: null, color: null, ...copy(source),
      attributes: [...(source.attributes || [])], methods: [...(source.methods || [])], props: { ...(source.props || {}) },
      locked: false, id: map.get(source.id), parent: map.get(source.parent) || null,
    };
    el.x += dx;
    el.y += dy;
    if (el.props.image) {
      const uri = block.images?.[el.props.image];
      if (isPicture(uri)) el.props.image = addImage(diagram, uri);
      else delete el.props.image;
    }
    return el;
  });
  let order = diagram.relationships.reduce((max, rel) => Math.max(max, rel.order ?? 0), 0);
  const relationships = (block.relationships || []).map((source) => {
    const rel = {
      label: null, stereotype: null, sourceMultiplicity: null, targetMultiplicity: null, color: null,
      lineWeight: null, sourceSide: null, targetSide: null, order: null, ...copy(source), locked: false,
    };
    rel.id = uniqueId(rel.kind.startsWith("message_") ? "msg" : rel.kind, relIds);
    relIds.add(rel.id);
    rel.from = map.get(source.from);
    rel.to = map.get(source.to);
    rel.props = { ...(source.props || {}) };
    rel.waypoints = (source.waypoints || []).map((p) => ({ x: p.x + dx, y: p.y + dy }));
    if (rel.order !== null) rel.order = ++order;
    return rel;
  });
  return { elements, relationships };
}

export function blocksFile(blocks) {
  return `${JSON.stringify({ format: BLOCK_FILE_FORMAT, version: 1, blocks }, null, 2)}\n`;
}

// The blocks of a file. Bad entries are refused with a message each.
export function parseBlocksFile(content, known, normalize) {
  let data;
  try {
    data = JSON.parse(content);
  } catch {
    throw new Error("The file is not valid JSON");
  }
  if (!data || data.format !== BLOCK_FILE_FORMAT || !Array.isArray(data.blocks)) throw new Error("The file is not a FlexUML block file");
  const blocks = [];
  const errors = [];
  for (const raw of data.blocks) {
    try {
      blocks.push(validateBlock(raw, known, normalize));
    } catch (error) {
      errors.push(error.message);
    }
  }
  return { blocks, errors };
}
