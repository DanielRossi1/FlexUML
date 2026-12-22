// Colour inheritance, palette mock and abstraction notation checks for the GUI
// modules. Run: gjs -m tests/colors.mjs (or node tests/colors.mjs).

import {
  effectiveElementColor, effectiveRelationshipColor, elementFrontMarkup,
  relationshipMarkup, isAbstractElement, effectiveLineWeight, lineWeightSpec, paletteColorAt,
  nestedShade, noteSize, noteText, noteLines,
} from "../js/shapes.js";
import { mockInvoke } from "../js/mock.js";

if (typeof structuredClone === "undefined") globalThis.structuredClone = (v) => JSON.parse(JSON.stringify(v));
// The mock loads catalog.json with fetch(); provide a file-based one.
if (typeof fetch === "undefined" || typeof process !== "undefined") {
  const path = import.meta.url.replace(/^file:\/\//, "").replace(/tests\/[^/]*$/, "catalog.json");
  let text;
  if (typeof process !== "undefined" && process.versions?.node) {
    text = (await import("node:fs")).readFileSync(path, "utf8");
  } else {
    const { default: Gio } = await import("gi://Gio");
    text = new TextDecoder().decode(Gio.File.new_for_path(path).load_contents(null)[1]);
  }
  globalThis.fetch = async () => ({ ok: true, json: async () => JSON.parse(text) });
}

let failed = 0;
function check(name, ok) {
  if (!ok) failed += 1;
  print_(`${ok ? "ok  " : "FAIL"} ${name}`);
}
function print_(s) {
  if (typeof print === "function") print(s); else console.log(s);
}

const el = (id, kind, extra = {}) => ({
  id, kind, name: id, x: 0, y: 0, width: 160, height: 90,
  stereotype: null, attributes: [], methods: [], color: null, parent: null, locked: false, props: {}, ...extra,
});
const diagram = {
  id: "d", title: "t", kind: "component", description: "",
  elements: [
    el("p", "package", { color: "#ff0000", width: 400, height: 300 }),
    el("c", "component", { parent: "p" }),
    el("i", "interface", { x: 300, parent: "p" }),
    el("x", "class", { x: 600, props: { abstract: "true" } }),
  ],
  relationships: [
    { id: "r1", kind: "realization", from: "c", to: "i", color: null, waypoints: [], props: {} },
    { id: "r2", kind: "dependency", from: "c", to: "x", color: "#00aa00", waypoints: [], props: {} },
  ],
};

check("child inherits container colour", effectiveElementColor(diagram, diagram.elements[1]) === "#ff0000");
check("relationship inherits source colour", effectiveRelationshipColor(diagram, diagram.relationships[0]) === "#ff0000");
check("own relationship colour wins", effectiveRelationshipColor(diagram, diagram.relationships[1]) === "#00aa00");
check("uncoloured root has none", effectiveElementColor(diagram, diagram.elements[3]) === null);

const ctx = { diagram };
check("inherited colour is rendered", elementFrontMarkup(diagram.elements[1], ctx).includes("#ff0000"));
check("interface keyword", elementFrontMarkup(diagram.elements[2], ctx).includes("«interface»"));
const abstractMarkup = elementFrontMarkup(diagram.elements[3], ctx);
check("abstract name is italic", isAbstractElement(diagram.elements[3]) && abstractMarkup.includes('font-style="italic"'));
const rel = relationshipMarkup(diagram.relationships[0], diagram, { skipLabels: true });
check("edge carries colour", rel.includes("--c-edge:#ff0000"));
check("realization dashed + triangle", rel.includes("stroke-dasharray") && rel.includes("<polygon"));

const result = await mockInvoke("apply_palette_command", { diagram, palette: "default", overwrite: false });
check("palette skips explicit colour", result.assignments.length === 0 || result.assignments.every((a) => a.elementId !== "p"));
const noColor = structuredClone(diagram);
noColor.elements[0].color = null;
const applied = await mockInvoke("apply_palette_command", { diagram: noColor, palette: "default", overwrite: false });
check("palette colours the container", applied.assignments.length === 1 && applied.assignments[0].elementId === "p");

// Line weight: intra-container edges are thin, others normal, explicit wins.
const weighted = structuredClone(diagram);
weighted.elements.push(el("q", "component", { x: 600, parent: "p" }));
weighted.relationships.push({ id: "r3", kind: "dependency", from: "c", to: "q", color: null, lineWeight: "bold", waypoints: [], props: {} });
check("intra-container edge is thin", effectiveLineWeight(weighted, weighted.relationships[0]) === "thin");
check("cross-container edge is normal", effectiveLineWeight(weighted, weighted.relationships[1]) === "normal");
check("explicit line weight wins", effectiveLineWeight(weighted, weighted.relationships[2]) === "bold");
check("unknown line weight falls back to automatic", effectiveLineWeight(weighted, { ...weighted.relationships[1], lineWeight: "heavy" }) === "normal");
check("bold spec stroke and scale", lineWeightSpec(weighted, weighted.relationships[2]).stroke === 2.6);
const thinMarkup = relationshipMarkup(weighted.relationships[0], weighted, { skipLabels: true });
check("thin edge uses stroke-width 1.3", thinMarkup.includes('style="stroke-width:1.3"'));
const boldMarkup = relationshipMarkup(weighted.relationships[2], weighted, { skipLabels: true });
check("bold edge uses stroke-width 2.6", boldMarkup.includes('style="stroke-width:2.6"'));

// Palette extension: first 8 unchanged; generated values pinned to the Rust domain output.
const BASE = ["#584fe6", "#0891b2", "#059669", "#d97706", "#db2777", "#7c3aed", "#dc2626", "#576981"];
const RUST_GENERATED = ["#834fe6", "#096eca", "#059692", "#a78a05", "#db2744", "#af3aed", "#dc5a26", "#616890",
  "#ae4fe6", "#2b5bf5", "#057196", "#808f04", "#db3d27", "#e13aed", "#c87f20", "#686190"];
const generated = Array.from({ length: 16 }, (_, i) => paletteColorAt(BASE, 8 + i));
check("first palette colours unchanged", BASE.every((c, i) => paletteColorAt(BASE, i) === c));
check("generated palette colours match the domain", generated.every((c, i) => c === RUST_GENERATED[i]));

function contrastRatio(a, b) {
  const lum = (hex) => {
    const v = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255)
      .map((c) => (c <= 0.03928 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4)));
    return 0.2126 * v[0] + 0.7152 * v[1] + 0.0722 * v[2];
  };
  const [la, lb] = [lum(a), lum(b)];
  return (Math.max(la, lb) + 0.05) / (Math.min(la, lb) + 0.05);
}

// Nested package shades: pinned to the Rust domain output (nested_shade).
check("nested shade, dark parent goes lighter", nestedShade("#584fe6", 1) === "#8b85ee");
check("nested shade, even depth falls back to the readable side", nestedShade("#584fe6", 2) === "#8b85ee");
check("nested shade, light parent goes darker", nestedShade("#d97706", 1) === "#9d5604");
check("nested shade, third level", nestedShade("#0891b2", 3) === "#09a1c6");
check("nested shade leaves short colours alone", nestedShade("#abc", 1) === "#abc");

const nestedDiagram = {
  id: "n", title: "t", kind: "package", description: "",
  elements: [
    el("top", "package", { width: 600, height: 400 }),
    el("mid", "package", { parent: "top", width: 400, height: 300 }),
    el("low", "package", { parent: "mid", width: 300, height: 200 }),
    el("leaf", "class", { parent: "low" }),
    el("fixed", "package", { parent: "top", color: "#123456" }),
  ],
  relationships: [],
};
const nested = await mockInvoke("apply_palette_command", { diagram: nestedDiagram, palette: "default", overwrite: false });
const colorOf = (id) => nested.diagram.elements.find((e) => e.id === id).color;
check("palette colours the top container", colorOf("top") === BASE[0]);
check("nested package gets its own shade", colorOf("mid") && colorOf("mid") !== colorOf("top"));
check("deeper package differs from its parent", colorOf("low") && colorOf("low") !== colorOf("mid"));
check("explicit nested colour is kept", colorOf("fixed") === "#123456");
check("leaf keeps inheriting", colorOf("leaf") === null && effectiveElementColor(nested.diagram, nested.diagram.elements[3]) === colorOf("low"));
check("nested shades keep 3:1 contrast", ["mid", "low"].every((id) => [colorOf(id)].every((c) =>
  [contrastRatio(c, "#ffffff"), contrastRatio(c, "#131b2e")].every((ratio) => ratio >= 3))));

// Notes: the body wins over the name, is wrapped and never cut; the size mirrors text.rs.
const NOTE_BODY = "Retries use exponential backoff and stop after five attempts.\nFailed messages stay in the dead letter queue for seven days.";
const noteSizeResult = noteSize(NOTE_BODY);
check("note size matches the domain", noteSizeResult.width === 257 && noteSizeResult.height === 86);
check("short note size matches the domain", noteSize("Cache is optional").width === 121 && noteSize("Cache is optional").height === 37);
check("note width is capped", noteSize("word ".repeat(120)).width === 279 && noteSize("word ".repeat(120)).height === 268);
const note = el("n1", "note", { name: "retry-note", text: NOTE_BODY, width: 257, height: 86 });
check("note shows the body, not the name", noteText(note) === NOTE_BODY && noteLines(note, 257).length === 4);
const noteMarkup = elementFrontMarkup(note, { diagram });
check("note body is drawn in full", noteMarkup.includes("queue for seven days.") && !noteMarkup.includes("…") && !noteMarkup.includes("retry-note"));
const oldNote = el("n2", "note", { name: "Cache is optional" });
check("note without a body shows its name", elementFrontMarkup(oldNote, { diagram }).includes("Cache is optional"));

// Abstract flag.
const flagged = el("f", "class", { isAbstract: true });
check("isAbstract flag is abstract", isAbstractElement(flagged) && elementFrontMarkup(flagged, { diagram }).includes('font-style="italic"'));
check("plain class is not abstract", !isAbstractElement(el("g", "class")));

if (failed) {
  if (typeof imports !== "undefined") { const { default: System } = await import("system"); System.exit(1); }
  else process.exit(1);
}
