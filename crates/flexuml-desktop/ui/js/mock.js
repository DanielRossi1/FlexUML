// Browser development bridge: emulates the Tauri commands when the UI is
// opened in a plain browser (useful for design work and automated tests).
// The desktop build never uses this module; in Tauri the Rust backend handles
// all use cases through the hexagonal architecture.

let catalogCache = null;
const FILE_KEY = "flexuml.mock.files";
const RECENT_KEY = "flexuml.mock.recent";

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
  const front = ["---", "flexuml: 1", `type: ${diagram.kind}`, `title: ${yamlScalar(title)}`, "---"].join("\n");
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
      if (el.props && typeof el.props === "object" && Object.keys(el.props).length) {
        lines.push("  props:");
        for (const [key, value] of Object.entries(el.props)) lines.push(`    ${yamlScalar(key)}: ${yamlScalar(value)}`);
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
      if (rel.props && typeof rel.props === "object" && Object.keys(rel.props).length) {
        lines.push("  props:");
        for (const [key, value] of Object.entries(rel.props)) lines.push(`    ${yamlScalar(key)}: ${yamlScalar(value)}`);
      }
    }
  }
  const description = String(diagram.description ?? "").trim();
  const body = `# ${title}\n\n${description ? `${description}\n\n` : ""}\`\`\`flexuml\n${lines.join("\n")}\n\`\`\`\n`;
  return `${front}\n\n${body}`;
}

function parseMarkdown(markdown) {
  const text = String(markdown ?? "").replace(/^\uFEFF/, "").replace(/\r\n?/g, "\n");
  if (!text.startsWith("---")) throw "frontmatter YAML mancante: il file deve iniziare con una riga `---`";
  const frontEnd = text.indexOf("\n---", 3);
  if (frontEnd < 0) throw "frontmatter YAML non chiuso";
  const frontRaw = text.slice(4, frontEnd);
  const front = {};
  for (const line of frontRaw.split("\n")) {
    if (!line.trim()) continue;
    const [k, v] = splitKey(line.trim());
    front[k] = parseScalar(v);
  }
  if (Number(front.flexuml) !== 1 && front.flexuml !== "1") throw "formato FlexUML non supportato: atteso `flexuml: 1`";
  if (!front.type) throw "campo `type` mancante nel frontmatter";
  if (!front.title) throw "campo `title` mancante nel frontmatter";
  const body = text.slice(frontEnd + 4);
  const fenceRe = /^```flexuml\s*$/m;
  const match = fenceRe.exec(body);
  if (!match) throw "blocco di codice ```flexuml mancante nel corpo Markdown";
  const blockStart = match.index + match[0].length;
  const closeIdx = body.indexOf("\n```", blockStart);
  if (closeIdx < 0) throw "blocco ```flexuml non chiuso (manca la riga ``` finale)";
  const blockText = body.slice(blockStart, closeIdx);
  let block;
  try { block = JSON.parse(blockText); } catch { block = parseYamlSubset(blockText); }
  if (!block || typeof block !== "object") throw "blocco ```flexuml non valido";
  const before = body.slice(0, match.index).replace(/^\s*\n/, "").split("\n");
  if (before.length && before[0].startsWith("# ")) before.shift();
  const description = before.join("\n").trim();
  const elements = (Array.isArray(block.elements) ? block.elements : []).map((el) => ({
    id: String(el.id), kind: String(el.kind), name: String(el.name ?? ""),
    x: Number(el.x) || 0, y: Number(el.y) || 0, width: Number(el.width) || 100, height: Number(el.height) || 60,
    stereotype: el.stereotype != null ? String(el.stereotype) : null,
    attributes: Array.isArray(el.attributes) ? el.attributes.map(String) : [],
    methods: Array.isArray(el.methods) ? el.methods.map(String) : [],
    color: el.color != null ? String(el.color) : null,
    parent: el.parent != null ? String(el.parent) : null,
    props: el.props && typeof el.props === "object" ? Object.fromEntries(Object.entries(el.props).map(([k, v]) => [k, String(v)])) : {},
  }));
  const relationships = (Array.isArray(block.relationships) ? block.relationships : []).map((rel) => ({
    id: String(rel.id), kind: String(rel.kind), from: String(rel.from), to: String(rel.to),
    label: rel.label != null ? String(rel.label) : null,
    sourceMultiplicity: rel.source_multiplicity != null ? String(rel.source_multiplicity) : null,
    targetMultiplicity: rel.target_multiplicity != null ? String(rel.target_multiplicity) : null,
    stereotype: rel.stereotype != null ? String(rel.stereotype) : null,
    order: rel.order != null ? Number(rel.order) : null,
    props: rel.props && typeof rel.props === "object" ? Object.fromEntries(Object.entries(rel.props).map(([k, v]) => [k, String(v)])) : {},
  }));
  return {
    id: String(block.id || `diagram-${Date.now().toString(16)}`),
    title: String(front.title),
    kind: String(front.type),
    description,
    elements,
    relationships,
  };
}

// --------------------------------------------------------------------------
// Mock export (dev preview only — the real exporter lives in Rust)
// --------------------------------------------------------------------------

function mockExport(diagram, format) {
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
      lines.push(`${a} -> ${b} : ${safe(rel.label || "messaggio")}`);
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

// --------------------------------------------------------------------------
// Command handlers
// --------------------------------------------------------------------------

export async function mockInvoke(command, args = {}) {
  switch (command) {
    case "get_catalog": {
      if (!catalogCache) {
        const response = await fetch("catalog.json");
        if (!response.ok) throw "catalogo non trovato (catalog.json)";
        catalogCache = await response.json();
      }
      return structuredClone(catalogCache);
    }
    case "new_diagram": {
      const catalog = await mockInvoke("get_catalog");
      const spec = catalog.diagrams.find((d) => d.id === args.kind);
      if (!spec) throw `tipo di diagramma sconosciuto \`${args.kind}\``;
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
      if (markdown == null) throw `file non trovato: ${args.path}`;
      return { path: args.path, markdown, diagram: parseMarkdown(markdown) };
    }
    case "save_document": {
      const markdown = encodeMarkdown(args.diagram);
      const files = loadFiles();
      files[args.path] = markdown;
      saveFiles(files);
      return { path: args.path, markdown };
    }
    case "export_diagram":
      return mockExport(args.diagram, args.format);
    case "save_export_file": {
      const contents = mockExport(args.diagram, args.format);
      if (args.path && args.path.startsWith("/mock/")) {
        const files = loadFiles();
        files[args.path] = contents;
        saveFiles(files);
      }
      return args.path;
    }
    case "get_example": {
      const response = await fetch(`examples/sample-${args.kind}.md`);
      if (!response.ok) throw `esempio non trovato per ${args.kind}`;
      const markdown = await response.text();
      return { path: null, markdown, diagram: parseMarkdown(markdown) };
    }
    default:
      throw `comando mock sconosciuto: ${command}`;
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
  const name = window.prompt("Salva come (nome file)", defaultName);
  if (!name) return null;
  return name.startsWith("/mock/") || name.startsWith("/") ? name : `/mock/${name}`;
}

export function recentFiles() {
  try { return JSON.parse(localStorage.getItem(RECENT_KEY) || "[]"); } catch { return []; }
}

export function rememberFile(entry) {
  const list = recentFiles().filter((item) => item.path !== entry.path);
  list.unshift(entry);
  localStorage.setItem(RECENT_KEY, JSON.stringify(list.slice(0, 6)));
}
