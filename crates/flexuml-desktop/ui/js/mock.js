// Browser development bridge: emulates the Tauri commands when the UI is
// opened in a plain browser (useful for design work and automated tests).
// The desktop build never uses this module; there the Rust backend handles
// every command.

import { effectiveElementColor, nestedShade, paletteColorAt, rectOf } from "./shapes.js";
import { relationshipPoints } from "./geometry.js";

// Layout, routing and layout checks run only in the Rust backend. In a plain
// browser there is no backend, so those commands degrade gracefully: positions
// and waypoints stay as given, the checks report nothing and auto layout says
// it is unavailable.
const AUTO_LAYOUT_UNAVAILABLE = "Auto layout, routing and layout checks need the desktop app; the browser preview keeps positions as given.";

let catalogCache = null;
const FILE_KEY = "flexuml.mock.files";
const SETTINGS_KEY = "flexuml.mock.appSettings";

// Front matter metadata (mirrors the Rust codec; defaults are never written).
const META_TEXT_KEYS = ["subtitle", "project", "author", "organization", "version", "status", "date"];
const META_FLAG_KEYS = ["frame", "showTitle", "titleBlock"];

export function defaultMeta() {
  return {
    subtitle: "", project: "", author: "", organization: "", version: "", status: "", date: "",
    frame: true, showTitle: true, titleBlock: true,
  };
}

function loadFiles() {
  try { return JSON.parse(localStorage.getItem(FILE_KEY) || "{}"); } catch { return {}; }
}
function saveFiles(files) {
  localStorage.setItem(FILE_KEY, JSON.stringify(files));
}

// --------------------------------------------------------------------------
// Tiny indentation-based YAML subset parser (enough for FlexUML blocks)
// --------------------------------------------------------------------------

function parseScalar(raw) {
  const text = raw.trim();
  if (text === "" || text === "null" || text === "~") return null;
  if (text === "true") return true;
  if (text === "false") return false;
  if ((text.startsWith("[") && text.endsWith("]")) || (text.startsWith("{") && text.endsWith("}"))) {
    try { return JSON.parse(text); } catch { /* fall through to string */ }
  }
  if (text.startsWith("'") && text.endsWith("'")) return text.slice(1, -1).replace(/''/g, "'");
  if (text.startsWith('"') && text.endsWith('"')) {
    try { return JSON.parse(text); } catch { return text.slice(1, -1); }
  }
  if (/^-?\d+(\.\d+)?([eE][+-]?\d+)?$/.test(text)) return Number(text);
  return text;
}

function splitKey(text) {
  const idx = text.indexOf(":");
  if (idx < 0) return [text, ""];
  return [text.slice(0, idx).trim(), text.slice(idx + 1).trim()];
}

export function parseYamlSubset(source) {
  const lines = source
    .split(/\r?\n/)
    .map((line) => ({ raw: line, indent: line.length - line.trimStart().length, text: line.trim(), blank: !line.trim() || line.trim().startsWith("#") }))
    .filter((line) => !line.blank);
  let pos = 0;

  function parseNode(indent) {
    if (pos >= lines.length) return null;
    if (lines[pos].indent === indent && /^-\s|^-$/.test(lines[pos].text)) return parseSequence(indent);
    return parseMap(indent);
  }

  function parseSequence(indent) {
    const seq = [];
    while (pos < lines.length && lines[pos].indent === indent && /^-\s|^-$/.test(lines[pos].text)) {
      const rest = lines[pos].text.replace(/^-\s?/, "");
      if (rest === "") {
        pos++;
        if (pos < lines.length && lines[pos].indent > indent) seq.push(parseNode(lines[pos].indent));
        else seq.push(null);
        continue;
      }
      const colon = rest.indexOf(":");
      const valuePart = colon > 0 ? rest.slice(colon + 1) : "";
      const looksLikeMap = colon > 0 && !/^['"]/.test(rest) && (valuePart === "" || /^\s/.test(valuePart)) && !rest.includes("://");
      if (looksLikeMap) {
        pos++;
        const item = {};
        const itemIndent = indent + 2;
        const [key, value] = splitKey(rest);
        item[key] = emptyOrChild(value, itemIndent);
        while (pos < lines.length && lines[pos].indent === itemIndent && !/^-\s|^-$/.test(lines[pos].text)) {
          const [k, v] = splitKey(lines[pos].text);
          pos++;
          item[k] = emptyOrChild(v, itemIndent);
        }
        seq.push(item);
      } else {
        pos++;
        seq.push(parseScalar(rest));
      }
    }
    return seq;
  }

  function emptyOrChild(value, mapIndent) {
    if (value !== "") return parseScalar(value);
    if (pos < lines.length) {
      const next = lines[pos];
      if (next.indent === mapIndent && /^-\s|^-$/.test(next.text)) return parseSequence(mapIndent);
      if (next.indent > mapIndent) return parseNode(next.indent);
    }
    return null;
  }

  function parseMap(indent) {
    const obj = {};
    while (pos < lines.length && lines[pos].indent === indent && !/^-\s|^-$/.test(lines[pos].text)) {
      const [key, value] = splitKey(lines[pos].text);
      pos++;
      obj[key] = emptyOrChild(value, indent);
    }
    return obj;
  }

  return parseNode(lines.length ? lines[0].indent : 0) || {};
}

// --------------------------------------------------------------------------
// Minimal Markdown codec for the mock (JSON block is valid YAML)
// --------------------------------------------------------------------------

function yamlScalar(value) {
  const text = String(value ?? "");
  if (text.includes("\n") || text.includes("\r") || text.includes("\t")) return JSON.stringify(text);
  const needsQuote =
    text === "" ||
    /^[\s\-?:,[\]{}#&*!|>'"%@`]/.test(text) ||
    /[\s:]$/.test(text) ||
    text.includes(": ") ||
    text.includes(" #") ||
    /^(true|false|null|~|yes|no|on|off)$/i.test(text) ||
    /^-?\d+(\.\d+)?([eE][+-]?\d+)?$/.test(text);
  return needsQuote ? `'${text.replace(/'/g, "''")}'` : text;
}

function floatText(value) {
  const n = Number(value);
  if (!Number.isFinite(n)) return "0.0";
  return Number.isInteger(n) ? `${n}.0` : String(n);
}

// Serialises the diagram as canonical "FlexUML Markdown": YAML frontmatter,
// Markdown heading/description and a ```flexuml YAML block. This mirrors the
// Rust codec so the browser mock produces the same files as the desktop app.
function encodeMarkdown(diagram) {
  const title = String(diagram.title ?? "").replace(/[\r\n]+/g, " ").trim();
  const frontLines = ["---", "flexuml: 1", `type: ${diagram.kind}`, `title: ${yamlScalar(title)}`];
  const meta = { ...defaultMeta(), ...(diagram.meta || {}) };
  for (const key of META_TEXT_KEYS) {
    const value = String(meta[key] ?? "").trim();
    if (value) frontLines.push(`${key}: ${yamlScalar(value)}`);
  }
  for (const key of META_FLAG_KEYS) if (meta[key] === false) frontLines.push(`${key}: false`);
  const margins = diagram.layout;
  if (margins && typeof margins === "object") {
    frontLines.push("layout:");
    frontLines.push(`  nodeSpacing: ${margins.nodeNode}`);
    frontLines.push(`  nodeClearance: ${margins.nodeEdge}`);
    frontLines.push(`  edgeClearance: ${margins.edgeEdge}`);
  }
  frontLines.push("---");
  const front = frontLines.join("\n");
  const lines = [`id: ${yamlScalar(diagram.id || `diagram-${Date.now().toString(16)}`)}`];
  const elements = Array.isArray(diagram.elements) ? diagram.elements : [];
  if (!elements.length) {
    lines.push("elements: []");
  } else {
    lines.push("elements:");
    for (const el of elements) {
      lines.push(`- id: ${yamlScalar(el.id)}`);
      lines.push(`  kind: ${yamlScalar(el.kind)}`);
      lines.push(`  name: ${yamlScalar(el.name ?? "")}`);
      if (String(el.text ?? "").trim()) lines.push(`  text: ${yamlScalar(el.text)}`);
      if (el.isAbstract) lines.push("  abstract: true");
      lines.push(`  x: ${floatText(el.x)}`);
      lines.push(`  y: ${floatText(el.y)}`);
      lines.push(`  width: ${floatText(el.width)}`);
      lines.push(`  height: ${floatText(el.height)}`);
      if (el.stereotype) lines.push(`  stereotype: ${yamlScalar(el.stereotype)}`);
      if (Array.isArray(el.attributes) && el.attributes.length) {
        lines.push("  attributes:");
        for (const item of el.attributes) lines.push(`  - ${yamlScalar(item)}`);
      }
      if (Array.isArray(el.methods) && el.methods.length) {
        lines.push("  methods:");
        for (const item of el.methods) lines.push(`  - ${yamlScalar(item)}`);
      }
      if (el.color) lines.push(`  color: ${yamlScalar(el.color)}`);
      if (el.parent) lines.push(`  parent: ${yamlScalar(el.parent)}`);
      if (el.locked) lines.push("  locked: true");
      if (el.props && typeof el.props === "object" && Object.keys(el.props).length) {
        lines.push("  props:");
        for (const key of Object.keys(el.props).sort()) lines.push(`    ${yamlScalar(key)}: ${yamlScalar(el.props[key])}`);
      }
    }
  }
  const relationships = Array.isArray(diagram.relationships) ? diagram.relationships : [];
  if (!relationships.length) {
    lines.push("relationships: []");
  } else {
    lines.push("relationships:");
    for (const rel of relationships) {
      lines.push(`- id: ${yamlScalar(rel.id)}`);
      lines.push(`  kind: ${yamlScalar(rel.kind)}`);
      lines.push(`  from: ${yamlScalar(rel.from)}`);
      lines.push(`  to: ${yamlScalar(rel.to)}`);
      if (rel.label) lines.push(`  label: ${yamlScalar(rel.label)}`);
      if (rel.sourceMultiplicity) lines.push(`  source_multiplicity: ${yamlScalar(rel.sourceMultiplicity)}`);
      if (rel.targetMultiplicity) lines.push(`  target_multiplicity: ${yamlScalar(rel.targetMultiplicity)}`);
      if (rel.stereotype) lines.push(`  stereotype: ${yamlScalar(rel.stereotype)}`);
      if (rel.order !== undefined && rel.order !== null) lines.push(`  order: ${Math.round(Number(rel.order))}`);
      if (Array.isArray(rel.waypoints) && rel.waypoints.length) {
        lines.push("  waypoints:");
        for (const point of rel.waypoints) {
          lines.push(`  - x: ${floatText(point.x)}`);
          lines.push(`    y: ${floatText(point.y)}`);
        }
      }
      if (rel.color) lines.push(`  color: ${yamlScalar(rel.color)}`);
      if (rel.lineWeight) lines.push(`  line_weight: ${yamlScalar(rel.lineWeight)}`);
      if (rel.locked) lines.push("  locked: true");
      if (rel.sourceSide) lines.push(`  source_side: ${yamlScalar(rel.sourceSide)}`);
      if (rel.targetSide) lines.push(`  target_side: ${yamlScalar(rel.targetSide)}`);
      if (rel.props && typeof rel.props === "object" && Object.keys(rel.props).length) {
        lines.push("  props:");
        for (const key of Object.keys(rel.props).sort()) lines.push(`    ${yamlScalar(key)}: ${yamlScalar(rel.props[key])}`);
      }
    }
  }
  const used = new Set((diagram.elements || []).map((el) => el.props?.image).filter(Boolean));
  const images = Object.keys(diagram.images || {}).filter((id) => used.has(id)).sort();
  if (images.length) {
    lines.push("images:");
    for (const id of images) lines.push(`  ${yamlScalar(id)}: ${yamlScalar(diagram.images[id])}`);
  }
  const description = String(diagram.description ?? "").trim();
  const body = `# ${title}\n\n${description ? `${description}\n\n` : ""}\`\`\`flexuml\n${lines.join("\n")}\n\`\`\`\n`;
  return `${front}\n\n${body}`;
}

function parseMarkdown(markdown) {
  const text = String(markdown ?? "").replace(/^\uFEFF/, "").replace(/\r\n?/g, "\n");
  if (!text.startsWith("---")) throw "missing YAML front matter: the file must start with a `---` line";
  const frontEnd = text.indexOf("\n---", 3);
  if (frontEnd < 0) throw "unclosed YAML front matter";
  const frontRaw = text.slice(4, frontEnd);
  const front = {};
  for (const line of frontRaw.split("\n")) {
    if (!line.trim()) continue;
    const [k, v] = splitKey(line.trim());
    front[k] = parseScalar(v);
  }
  if (Number(front.flexuml) !== 1 && front.flexuml !== "1") throw "unsupported FlexUML format: expected `flexuml: 1`";
  if (!front.type) throw "missing `type` field in front matter";
  if (!front.title) throw "missing `title` field in front matter";
  const body = text.slice(frontEnd + 4);
  const fenceRe = /^```flexuml\s*$/m;
  const match = fenceRe.exec(body);
  if (!match) throw "missing ```flexuml code block in the Markdown body";
  const blockStart = match.index + match[0].length;
  const closeIdx = body.indexOf("\n```", blockStart);
  if (closeIdx < 0) throw "unterminated ```flexuml block (missing closing ``` line)";
  const blockText = body.slice(blockStart, closeIdx);
  let block;
  try { block = JSON.parse(blockText); } catch { block = parseYamlSubset(blockText); }
  if (!block || typeof block !== "object") throw "invalid ```flexuml block";
  const before = body.slice(0, match.index).replace(/^\s*\n/, "").split("\n");
  if (before.length && before[0].startsWith("# ")) before.shift();
  const description = before.join("\n").trim();
  const elements = (Array.isArray(block.elements) ? block.elements : []).map((el) => ({
    id: String(el.id), kind: String(el.kind), name: String(el.name ?? ""),
    text: el.text != null ? String(el.text) : "", isAbstract: el.abstract === true,
    x: Number(el.x) || 0, y: Number(el.y) || 0, width: Number(el.width) || 100, height: Number(el.height) || 60,
    stereotype: el.stereotype != null ? String(el.stereotype) : null,
    attributes: Array.isArray(el.attributes) ? el.attributes.map(String) : [],
    methods: Array.isArray(el.methods) ? el.methods.map(String) : [],
    color: el.color != null ? String(el.color) : null,
    parent: el.parent != null ? String(el.parent) : null,
    locked: el.locked === true,
    props: el.props && typeof el.props === "object" ? Object.fromEntries(Object.entries(el.props).map(([k, v]) => [k, String(v)])) : {},
  }));
  const relationships = (Array.isArray(block.relationships) ? block.relationships : []).map((rel) => ({
    id: String(rel.id), kind: String(rel.kind), from: String(rel.from), to: String(rel.to),
    label: rel.label != null ? String(rel.label) : null,
    sourceMultiplicity: rel.source_multiplicity != null ? String(rel.source_multiplicity) : null,
    targetMultiplicity: rel.target_multiplicity != null ? String(rel.target_multiplicity) : null,
    stereotype: rel.stereotype != null ? String(rel.stereotype) : null,
    order: rel.order != null ? Number(rel.order) : null,
    waypoints: Array.isArray(rel.waypoints)
      ? rel.waypoints.map((point) => ({ x: Number(point.x) || 0, y: Number(point.y) || 0 }))
      : [],
    color: rel.color != null ? String(rel.color) : null,
    lineWeight: rel.line_weight != null ? String(rel.line_weight) : null,
    locked: rel.locked === true,
    sourceSide: rel.source_side != null ? String(rel.source_side) : null,
    targetSide: rel.target_side != null ? String(rel.target_side) : null,
    props: rel.props && typeof rel.props === "object" ? Object.fromEntries(Object.entries(rel.props).map(([k, v]) => [k, String(v)])) : {},
  }));
  const meta = defaultMeta();
  for (const key of META_TEXT_KEYS) if (front[key] != null) meta[key] = String(front[key]).trim();
  for (const key of META_FLAG_KEYS) if (front[key] === false) meta[key] = false;
  // The mock front-matter reader is flat, so the nested `layout:` keys appear at the top.
  const hasLayout = ["nodeSpacing", "nodeClearance", "edgeClearance"].some((key) => front[key] != null);
  const margin = (value, fallback) => (Number.isFinite(Number(value)) && value != null ? Number(value) : fallback);
  const layout = hasLayout
    ? { nodeNode: margin(front.nodeSpacing, 24), nodeEdge: margin(front.nodeClearance, 24), edgeEdge: margin(front.edgeClearance, 16) }
    : null;
  return {
    id: String(block.id || `diagram-${Date.now().toString(16)}`),
    title: String(front.title),
    kind: String(front.type),
    description,
    meta,
    layout,
    elements,
    relationships,
    images: block.images && typeof block.images === "object"
      ? Object.fromEntries(Object.entries(block.images).map(([id, uri]) => [id, String(uri)])) : {},
  };
}

// --------------------------------------------------------------------------
// Mock export (dev preview only — the real exporter lives in Rust)
// --------------------------------------------------------------------------

function mockExport(diagram, format) {
  if (format === "svg") return mockSvg(diagram);
  const elements = diagram.elements || [];
  const rels = diagram.relationships || [];
  const safe = (v) => String(v ?? "").replace(/[\r\n]+/g, " ").replace(/"/g, "'");
  if (format === "mermaid") {
    if (["class", "object", "profile"].includes(diagram.kind)) {
      const lines = ["classDiagram"];
      for (const el of elements) {
        const kw = el.kind === "interface" ? "class" : el.kind === "enum" ? "class" : "class";
        lines.push(`    ${kw} ${safe(el.name).replace(/\s+/g, "_")}`);
      }
      for (const rel of rels) {
        const a = safe(elements.find((e) => e.id === rel.from)?.name || rel.from).replace(/\s+/g, "_");
        const b = safe(elements.find((e) => e.id === rel.to)?.name || rel.to).replace(/\s+/g, "_");
        lines.push(`    ${a} --> ${b}`);
      }
      return lines.join("\n") + "\n";
    }
    if (diagram.kind === "sequence") {
      const lines = ["sequenceDiagram"];
      for (const el of elements.filter((e) => /lifeline/.test(e.kind))) lines.push(`    participant ${safe(el.name).replace(/\s+/g, "_")}`);
      for (const rel of rels) {
        const a = safe(elements.find((e) => e.id === rel.from)?.name || rel.from).replace(/\s+/g, "_");
        const b = safe(elements.find((e) => e.id === rel.to)?.name || rel.to).replace(/\s+/g, "_");
        const arrow = rel.kind === "message_reply" ? "-->>" : rel.kind === "message_async" ? "-)" : "->>";
        lines.push(`    ${a}${arrow}${b}: ${safe(rel.label || "")}`);
      }
      return lines.join("\n") + "\n";
    }
    const lines = ["flowchart LR"];
    const ids = new Map();
    elements.forEach((el, i) => { ids.set(el.id, `n${i}`); lines.push(`    n${i}["${safe(el.name || el.kind)}"]`); });
    rels.forEach((rel) => {
      const a = ids.get(rel.from), b = ids.get(rel.to);
      if (a && b) lines.push(`    ${a} -->${rel.label ? `|${safe(rel.label)}|` : ""} ${b}`);
    });
    return lines.join("\n") + "\n";
  }
  const lines = ["@startuml", `title ${safe(diagram.title)}`];
  if (diagram.kind === "sequence") {
    for (const el of elements.filter((e) => /lifeline/.test(e.kind))) lines.push(`participant "${safe(el.name)}" as ${el.id.replace(/[^A-Za-z0-9_]/g, "_")}`);
    for (const rel of rels.filter((r) => r.kind.startsWith("message_")).sort((a, b) => (a.order ?? 0) - (b.order ?? 0))) {
      const a = rel.from.replace(/[^A-Za-z0-9_]/g, "_"), b = rel.to.replace(/[^A-Za-z0-9_]/g, "_");
      lines.push(`${a} -> ${b} : ${safe(rel.label || "message")}`);
    }
  } else {
    for (const el of elements) lines.push(`rectangle "${safe(el.name || el.kind)}" as ${el.id.replace(/[^A-Za-z0-9_]/g, "_")}`);
    for (const rel of rels) {
      const a = rel.from.replace(/[^A-Za-z0-9_]/g, "_"), b = rel.to.replace(/[^A-Za-z0-9_]/g, "_");
      lines.push(`${a} --> ${b}${rel.label ? ` : ${safe(rel.label)}` : ""}`);
    }
  }
  lines.push("@enduml");
  return lines.join("\n") + "\n";
}

// Minimal SVG preview: element boxes with labels and relationship polylines
// (geometry from geometry.js). The Rust exporter renders the full styling.
function xmlEscape(value) {
  return String(value ?? "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

function mockSvg(diagram) {
  const elements = diagram.elements || [];
  const rels = diagram.relationships || [];
  const boxes = elements.map(rectOf);
  let minX = 0;
  let minY = 0;
  let maxX = 200;
  let maxY = 120;
  for (const box of boxes) {
    minX = Math.min(minX, box.x);
    minY = Math.min(minY, box.y);
    maxX = Math.max(maxX, box.x + box.w);
    maxY = Math.max(maxY, box.y + box.h);
  }
  const pad = 24;
  const x0 = minX - pad;
  const y0 = minY - pad;
  const width = maxX - x0 + pad;
  const height = maxY - y0 + pad;
  const parts = [
    '<?xml version="1.0" encoding="UTF-8"?>',
    `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="${x0} ${y0} ${width} ${height}">`,
    `<rect x="${x0}" y="${y0}" width="${width}" height="${height}" fill="#ffffff"/>`,
  ];
  for (const rel of rels) {
    const points = relationshipPoints(diagram, rel);
    if (points.length < 2) continue;
    const path = points.map((p) => `${p.x},${p.y}`).join(" ");
    parts.push(`<polyline points="${path}" fill="none" stroke="#333333" stroke-width="1.5"/>`);
  }
  elements.forEach((el, index) => {
    const box = boxes[index];
    parts.push(`<rect x="${box.x}" y="${box.y}" width="${box.w}" height="${box.h}" fill="#ffffff" stroke="#333333" stroke-width="1.5"/>`);
    parts.push(`<text x="${box.x + box.w / 2}" y="${box.y + box.h / 2}" text-anchor="middle" dominant-baseline="middle" font-family="sans-serif" font-size="13">${xmlEscape(el.name || el.kind)}</text>`);
  });
  parts.push("</svg>");
  return parts.join("\n") + "\n";
}

function toBase64(text) {
  let binary = "";
  for (const byte of new TextEncoder().encode(text)) binary += String.fromCharCode(byte);
  return btoa(binary);
}

function exportFormatId(format) {
  const id = String(format ?? "").trim().toLowerCase();
  if (id === "mermaid" || id === "mmd") return "mermaid";
  if (id === "plantuml" || id === "puml") return "plantuml";
  if (id === "svg" || id === "png" || id === "pdf") return id;
  throw `unknown export format \`${format}\``;
}

// Binary formats need the Rust renderer.
const UNSUPPORTED = {
  png: "PNG export is not available in the browser preview. Use the desktop app",
  pdf: "PDF export is not available in the browser preview. Use the desktop app",
};

// The browser preview has no embedded MCP server: the panel shows a static,
// disabled status and every command is accepted without side effects.
const MCP_DEFAULT_PORT = 3927;
const MCP_TOOLS = [
  "get_catalog", "get_example", "get_document", "list_elements", "list_relationships",
  "create_diagram", "import_mermaid", "open_document", "save_document", "apply_markdown",
  "add_element", "update_element", "remove_element", "add_relationship", "update_relationship",
  "remove_relationship", "validate_diagram", "layout_diagram", "route_diagram", "export_diagram",
  "apply_batch", "render_diagram", "preview_batch", "diff_document", "apply_palette",
  "update_document", "undo", "redo",
];
const MCP_RESOURCES = [
  "flexuml://guide",
  "flexuml://markdown-format",
  "flexuml://uml-support",
  "flexuml://document",
  "flexuml://examples/{kind}",
];
const mcpState = { enabled: false, port: MCP_DEFAULT_PORT, token: null, attached: false };

function randomToken() {
  const bytes = new Uint8Array(32);
  crypto.getRandomValues(bytes);
  return Array.from(bytes, (byte) => byte.toString(16).padStart(2, "0")).join("");
}

function mcpStatusDto() {
  if (!mcpState.token) mcpState.token = randomToken();
  return {
    enabled: mcpState.enabled,
    running: false,
    host: "127.0.0.1",
    port: mcpState.port,
    endpoint: `http://127.0.0.1:${mcpState.port}/mcp`,
    token: mcpState.token,
    attached: mcpState.attached,
    error: null,
    tools: [...MCP_TOOLS],
    resources: [...MCP_RESOURCES],
  };
}

// --------------------------------------------------------------------------
// Command handlers
// --------------------------------------------------------------------------

// Mirror of the nested-package step of flexuml_domain::plan_palette: packages inside
// another element get a shade of the colour their parent ends up with.
function mockNestedPackages(diagram, overwrite) {
  const depthOf = (el) => {
    let depth = 0;
    for (let cur = el; cur.parent && depth <= diagram.elements.length; depth++) {
      cur = diagram.elements.find((e) => e.id === cur.parent);
      if (!cur) break;
    }
    return depth;
  };
  const nested = diagram.elements
    .filter((el) => el.parent && (el.kind === "package" || el.kind === "profile"))
    .map((el) => ({ el, depth: depthOf(el) }))
    .sort((a, b) => a.depth - b.depth);
  const assigned = [];
  for (const { el, depth } of nested) {
    if (el.color && !overwrite) continue;
    const parent = diagram.elements.find((e) => e.id === el.parent);
    const parentColor = parent ? effectiveElementColor(diagram, parent) : null;
    if (!parentColor) continue;
    const color = nestedShade(parentColor, depth);
    if (color.toLowerCase() === parentColor.toLowerCase()) continue;
    el.color = color;
    assigned.push({ elementId: el.id, color });
  }
  return assigned;
}

// Mirror of flexuml_domain::apply_palette (targets, order, skipping explicit colours).
async function mockApplyPalette(diagram, paletteId, overwrite) {
  const catalog = await mockInvoke("get_catalog");
  const palette = (catalog.palettes || []).find((p) => p.id.toLowerCase() === String(paletteId).trim().toLowerCase());
  if (!palette) throw `unknown palette \`${paletteId}\``;
  const out = structuredClone(diagram);
  const hex = (c) => (c && /^#([0-9a-fA-F]{3,4}|[0-9a-fA-F]{6}|[0-9a-fA-F]{8})$/.test(String(c).trim()) ? String(c).trim() : null);
  const top = out.elements.filter((el) => !el.parent && el.kind !== "note");
  const containers = top.filter((el) => out.elements.some((c) => c.parent === el.id));
  const used = new Set();
  const pending = [];
  for (const el of containers.length ? containers : top) {
    const own = hex(el.color);
    if (own && !overwrite) used.add(own.toLowerCase());
    else pending.push(el);
  }
  // Base colours first (skipping used ones), then generated ones, never repeated.
  const pool = [];
  for (let index = 0; pool.length < pending.length && index < 4096; index++) {
    const color = paletteColorAt(palette.colors, index);
    if (!used.has(color) && !pool.includes(color)) pool.push(color);
  }
  if (!pool.length) pool.push(...palette.colors);
  const assignments = pending.map((el, i) => {
    el.color = pool[i % pool.length];
    return { elementId: el.id, color: el.color };
  });
  assignments.push(...mockNestedPackages(out, overwrite));
  return { diagram: out, assignments };
}

export async function mockInvoke(command, args = {}) {
  switch (command) {
    case "get_catalog": {
      if (!catalogCache) {
        const response = await fetch("catalog.json");
        if (!response.ok) throw "catalog not found (catalog.json)";
        catalogCache = await response.json();
      }
      return structuredClone(catalogCache);
    }
    case "import_mermaid":
    case "import_mermaid_file":
      throw "Mermaid import is not available in the browser preview. Use the desktop app.";
    case "new_diagram": {
      const catalog = await mockInvoke("get_catalog");
      const spec = catalog.diagrams.find((d) => d.id === args.kind);
      if (!spec) throw `unknown diagram kind \`${args.kind}\``;
      return {
        id: `diagram-${Date.now().toString(16)}-1`,
        title: (args.title || "").trim() || spec.label,
        kind: spec.id,
        description: "",
        elements: [],
        relationships: [],
      };
    }
    case "encode_markdown":
      return encodeMarkdown(args.diagram);
    case "parse_markdown":
      return parseMarkdown(args.markdown);
    case "open_document": {
      const files = loadFiles();
      const markdown = files[args.path];
      if (markdown == null) throw `file not found: ${args.path}`;
      return { path: args.path, markdown, diagram: parseMarkdown(markdown), modifiedMs: Date.now() };
    }
    case "save_document": {
      const markdown = encodeMarkdown(args.diagram);
      const files = loadFiles();
      files[args.path] = markdown;
      saveFiles(files);
      return { path: args.path, markdown, modifiedMs: Date.now() };
    }
    case "export_diagram": {
      const format = exportFormatId(args.format);
      if (UNSUPPORTED[format]) throw UNSUPPORTED[format];
      return mockExport(args.diagram, format);
    }
    case "export_diagram_bytes": {
      const format = exportFormatId(args.format);
      if (UNSUPPORTED[format]) throw UNSUPPORTED[format];
      const text = mockExport(args.diagram, format);
      return {
        format,
        mimeType: format === "svg" ? "image/svg+xml" : "text/plain; charset=utf-8",
        base64: toBase64(text),
        byteLength: new TextEncoder().encode(text).length,
      };
    }
    case "save_export_file": {
      const format = exportFormatId(args.format);
      if (UNSUPPORTED[format]) throw UNSUPPORTED[format];
      const contents = mockExport(args.diagram, format);
      if (args.path && args.path.startsWith("/mock/")) {
        const files = loadFiles();
        files[args.path] = contents;
        saveFiles(files);
      }
      return args.path;
    }
    case "settings_get": {
      try { return JSON.parse(localStorage.getItem(SETTINGS_KEY) || "{}") || {}; } catch { return {}; }
    }
    case "settings_save": {
      localStorage.setItem(SETTINGS_KEY, JSON.stringify(args.settings || {}));
      return args.settings || {};
    }
    case "get_example": {
      const response = await fetch(`examples/sample-${args.kind}.md`);
      if (!response.ok) throw `example not found for ${args.kind}`;
      const markdown = await response.text();
      return { path: null, markdown, diagram: parseMarkdown(markdown), modifiedMs: null };
    }
    case "apply_palette_command":
      return mockApplyPalette(args.diagram, args.palette, args.overwrite === true);
    case "layout_diagram":
      throw AUTO_LAYOUT_UNAVAILABLE;
    case "analyze_layout":
      return { issues: [], errors: [], labelAnchors: {} };
    case "settle_move":
      return { diagram: args.diagram, conflicts: [] };
    case "fit_container_command":
      return null;
    case "route_relationship_command":
      return null;
    case "find_free_position_command":
      return { x: args.x, y: args.y };
    case "poll_document":
      // Mock paths (/mock/...) and empty paths are never watched on disk,
      // matching the Rust `poll_document` command.
      return { exists: false, modifiedMs: null, changed: false };
    case "mcp_status":
      return mcpStatusDto();
    case "mcp_attach":
      mcpState.attached = true;
      return mcpStatusDto();
    case "mcp_detach":
      mcpState.attached = false;
      return mcpStatusDto();
    case "mcp_set_enabled":
      mcpState.enabled = args.enabled === true;
      return mcpStatusDto();
    case "mcp_set_port": {
      const port = Number(args.port);
      if (!Number.isInteger(port) || port < 1 || port > 65535) throw `invalid MCP port: ${args.port}`;
      mcpState.port = port;
      return mcpStatusDto();
    }
    case "mcp_regenerate_token":
      mcpState.token = randomToken();
      return mcpStatusDto();
    case "mcp_guide":
      return "FlexUML MCP guide: the embedded MCP server runs only in the desktop app.";
    case "mcp_respond":
      return null;
    default:
      throw `unknown mock command: ${command}`;
  }
}

export function mockOpenDialog() {
  return new Promise((resolve) => {
    const input = document.createElement("input");
    input.type = "file";
    input.accept = ".md,.markdown,text/markdown,text/plain";
    input.style.display = "none";
    document.body.appendChild(input);
    let settled = false;
    const finish = (value) => {
      if (settled) return;
      settled = true;
      input.remove();
      resolve(value);
    };
    input.addEventListener("change", async () => {
      const file = input.files && input.files[0];
      if (!file) return finish(null);
      const markdown = await file.text();
      const path = `/mock/${file.name}`;
      const files = loadFiles();
      files[path] = markdown;
      saveFiles(files);
      finish(path);
    });
    input.addEventListener("cancel", () => finish(null));
    input.click();
  });
}

export function mockSaveDialog(defaultName) {
  const name = window.prompt("Save as (file name)", defaultName);
  if (!name) return null;
  return name.startsWith("/mock/") || name.startsWith("/") ? name : `/mock/${name}`;
}

