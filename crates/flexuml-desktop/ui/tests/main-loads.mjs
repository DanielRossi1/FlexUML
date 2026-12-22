// Loads js/main.js: a syntax or import error fails the check; the missing DOM
// of a headless runtime (ReferenceError/TypeError at start-up) is expected.
// Also checks the browser mock keeps the front matter metadata.
// Run: gjs -m tests/main-loads.mjs (CI runs it with node)

import { mockInvoke } from "../js/mock.js";
import { livePathFor } from "../js/live-document.js";
import {
  alignMoves, distributeMoves, topLevelIds, boxesInside,
  canContain, innerWaypoints, containerChoices, containerAtPoint, parentAfterMove, innerArea, insideArea, freeSpot, dropOutcome, spotIn,
} from "../js/arrange.js";
import { relationshipPoints } from "../js/geometry.js";

let failed = 0;
const say = (text) => (typeof print === "function" ? print(text) : console.log(text));
const check = (name, ok) => { if (!ok) failed += 1; say(`${ok ? "ok  " : "FAIL"} ${name}`); };

try {
  await import("../js/main.js");
  check("main.js loads", true);
} catch (error) {
  const name = error && error.name;
  check(`main.js parses (stopped at start-up: ${name})`, name !== "SyntaxError" && !/Cannot find module|does not provide an export/i.test(String(error)));
}

const diagram = {
  id: "d1", title: "Billing", kind: "component", description: "", elements: [], relationships: [],
  meta: { subtitle: "Draft", project: "Shop", author: "A. Writer", organization: "", version: "1.2", status: "", date: "2026-01-31", frame: false, showTitle: true, titleBlock: false },
};
const markdown = await mockInvoke("encode_markdown", { diagram });
check("mock front matter has metadata", /author: A\. Writer/.test(markdown) && /frame: false/.test(markdown) && /titleBlock: false/.test(markdown) && !/showTitle/.test(markdown));
const parsed = await mockInvoke("parse_markdown", { markdown });
const back = parsed.diagram || parsed;
check("mock metadata round-trips", back.meta.author === "A. Writer" && back.meta.frame === false && back.meta.titleBlock === false && back.meta.showTitle === true && back.meta.date === "2026-01-31");
const plain = await mockInvoke("encode_markdown", { diagram: { ...diagram, meta: undefined } });
check("defaults stay out of the file", !/author:|frame:|titleBlock:|layout:/.test(plain));
const spaced = await mockInvoke("encode_markdown", { diagram: { ...diagram, layout: { nodeNode: 30, nodeEdge: 24, edgeEdge: 32 } } });
check("mock writes layout spacing", /layout:\n  nodeSpacing: 30\n  nodeClearance: 24\n  edgeClearance: 32/.test(spaced));
const spacedBack = await mockInvoke("parse_markdown", { markdown: spaced });
const spacedLayout = (spacedBack.diagram || spacedBack).layout;
check("mock layout spacing round-trips", spacedLayout && spacedLayout.nodeNode === 30 && spacedLayout.edgeEdge === 32);


// Note body (multi-line) and abstract flag survive the mock Markdown codec.
const body = "Line one: with colon\nLine two";
const noted = {
  id: "d2", title: "Notes", kind: "class", description: "",
  elements: [
    { id: "n", kind: "note", name: "n-note", text: body, x: 0, y: 0, width: 200, height: 80, attributes: [], methods: [], props: {}, isAbstract: false },
    { id: "c", kind: "class", name: "Base", text: "", x: 300, y: 0, width: 200, height: 80, attributes: [], methods: [], props: {}, isAbstract: true },
  ],
  relationships: [],
};
const notedMarkdown = await mockInvoke("encode_markdown", { diagram: noted });
check("mock writes text and abstract", /text: /.test(notedMarkdown) && /abstract: true/.test(notedMarkdown));
const notedBack = await mockInvoke("parse_markdown", { markdown: notedMarkdown });
const notedDiagram = notedBack.diagram || notedBack;
check("mock note text round-trips", notedDiagram.elements[0].text === body && notedDiagram.elements[1].isAbstract === true && notedDiagram.elements[0].isAbstract === false);


// A document opened or created through MCP never inherits the previous file path.
check("opened document without path drops the old path", livePathFor("/docs/old_flexuml.md", { open: true, path: null }) === null);
check("opened document takes the payload path", livePathFor("/docs/old_flexuml.md", { open: true, path: "/docs/new.md" }) === "/docs/new.md");
check("plain edits keep the current path", livePathFor("/docs/old_flexuml.md", { open: false, path: null }) === "/docs/old_flexuml.md");
check("missing current path stays null", livePathFor(undefined, {}) === null);

// Multi-selection geometry: align, distribute, container reduction, marquee.
const boxes = [
  { id: "a", x: 0, y: 0, w: 100, h: 40 },
  { id: "b", x: 50, y: 100, w: 60, h: 60, locked: false },
  { id: "c", x: 300, y: 30, w: 100, h: 20 },
];
const left = alignMoves(boxes, "left");
check("align left moves to the bounds", left.get("b").dx === -50 && left.get("c").dx === -300 && !left.has("a"));
const bottom = alignMoves(boxes, "bottom");
check("align bottom uses the bounds", bottom.get("a").dy === 120 && bottom.get("c").dy === 110 && !bottom.has("b"));
const centred = alignMoves(boxes, "hcenter");
check("align centres to the bounds centre", centred.get("a").dx === 150 && centred.get("c").dx === -150);
const lockedBoxes = boxes.map((b) => (b.id === "a" ? { ...b, locked: true } : b));
check("locked boxes stay put but count for the bounds", !alignMoves(lockedBoxes, "right").has("a") && alignMoves(lockedBoxes, "right").get("b").dx === 290);
const row = [
  { id: "p", x: 0, y: 0, w: 100, h: 10 },
  { id: "q", x: 120, y: 0, w: 50, h: 10 },
  { id: "r", x: 400, y: 0, w: 100, h: 10 },
];
const spread = distributeMoves(row, "x");
check("distribute gives equal gaps", spread.get("q").dx === 105 && !spread.has("p") && !spread.has("r"));
check("distribute needs three boxes", distributeMoves(row.slice(0, 2), "x").size === 0);
const parents = { child: "box", grand: "child", other: null, box: null };
const roots = topLevelIds(["box", "child", "grand", "other"], (id) => parents[id] || null);
check("selected children of a selected container are not moved twice", roots.join(",") === "box,other");
check("marquee selects boxes fully inside", boxesInside(boxes, { x: -5, y: -5, w: 130, h: 200 }).map((b) => b.id).join(",") === "a,b");


// Containment: who may hold whom, and the parent an element gets after a move.
const isBack = (kind) => ["architecture_boundary", "system_boundary", "partition", "fragment", "graph_group", "state_region", "timing_lifeline", "nn_group"].includes(kind);
const at = (id, kind, x, y, width, height, parent = null) => ({ id, kind, x, y, width, height, parent, locked: false });
check("containers accept the right children", canContain("package", "class", isBack) && canContain("ai_agent", "ai_tool", isBack)
  && !canContain("class", "class", isBack) && !canContain("package", "port", isBack) && !canContain("timing_lifeline", "timing_state", isBack)
  && canContain("composite_state", "state_region", isBack) && !canContain("package", "state_region", isBack) && !canContain("fragment", "lifeline", isBack));
const outer = at("outer", "package", 0, 0, 900, 600);
const nested = at("nested", "package", 300, 200, 400, 300, "outer");
const item = at("item", "class", 350, 260, 200, 100);
const tree = [outer, nested, item];
const none = new Set(["item"]);
const far = { x: 1200, y: 0, width: 200, height: 100 };
check("a move takes the innermost container", parentAfterMove(tree, item, far, none, isBack) === "nested");
check("a container is never put into its own content", containerChoices(tree, outer, isBack).length === 0);
check("elements moving together never adopt each other", parentAfterMove(tree, item, far, new Set(["item", "nested", "outer"]), isBack) === null);
check("moving out clears the parent", parentAfterMove(tree, { ...item, x: 1200, parent: "nested" }, { ...item }, none, isBack) === null);
check("a child already outside its parent is left alone", parentAfterMove(tree, { ...item, x: 1210, parent: "nested" }, far, none, isBack) === "nested");
check("overhanging the parent keeps it", parentAfterMove(tree, { ...item, x: 550, parent: "nested" }, { ...item }, none, isBack) === "nested");
check("locked elements keep their parent", parentAfterMove(tree, { ...item, locked: true }, far, none, isBack) === null);
check("drop point picks the innermost container", containerAtPoint(tree, "class", { x: 310, y: 210 }, isBack).id === "nested" && containerAtPoint(tree, "class", { x: 2000, y: 0 }, isBack) === null);
const area = innerArea(outer, { nodeNode: 24, nodeEdge: 24, edgeEdge: 16 }, isBack);
const sibling = at("s", "class", area.x, area.y, 200, 100, "outer");
const spot = freeSpot(area, { width: 200, height: 100 }, [sibling], 24);
check("free spot sits inside and beside the sibling", insideArea({ ...spot, width: 200, height: 100 }, area) && spot.x === sibling.x + 224 && spot.y === area.y);


// Dropping with the pointer, also into containers smaller than the element.
const margins = { nodeNode: 24, nodeEdge: 24, edgeEdge: 16 };
const small = at("small", "package", 0, 0, 200, 120);
const big = at("big", "class", 40, 20, 230, 150);
const drop = (host, child, pointer) => dropOutcome([host, child], child, far, new Set([child.id]), isBack, margins, pointer);
check("an oversize box follows the pointer", drop(small, big, { x: 60, y: 30 }).parent === "small" && drop(small, big, { x: 60, y: 30 }).place);
check("an oversize box needs the pointer inside", drop(small, big, { x: 260, y: 150 }).parent === null);
check("without a pointer the box must be inside", drop(small, big, null).parent === null);
check("a locked container that is too small refuses", drop({ ...small, locked: true }, big, { x: 60, y: 30 }).parent === null);
const roomy = at("roomy", "package", 0, 0, 500, 400);
const jutting = at("jut", "class", 350, 100, 230, 150);
check("centre and pointer inside are enough", drop(roomy, jutting, { x: 400, y: 120 }).parent === "roomy" && drop(roomy, jutting, { x: 400, y: 120 }).place);
check("centre inside without the pointer is not", drop(roomy, jutting, { x: 560, y: 120 }).parent === null);
check("a box fully inside stays where it is", drop(roomy, at("in", "class", 100, 100, 230, 150), { x: 110, y: 110 }).place === false);
const placedAt = spotIn([roomy, jutting], roomy, jutting, margins, isBack);
check("the placed box ends inside", insideArea({ ...placedAt, width: 230, height: 150 }, innerArea(roomy, margins, isBack)));


// Bends of arrows inside a container follow a move or are dropped.
const held = [outer, nested, { ...item, parent: "nested" }];
const bent = { elements: held, relationships: [
  { id: "in", from: "nested", to: "item", waypoints: [{ x: 320, y: 300 }] },
  { id: "pinned", from: "nested", to: "item", locked: true, waypoints: [{ x: 320, y: 300 }] },
  { id: "aside", from: "item", to: "other", waypoints: [{ x: 1, y: 1 }] },
] };
const shifted = (ids) => held.map((el) => (ids.includes(el.id) ? { ...el, x: el.x + 10, y: el.y + 20 } : el));
const together = innerWaypoints(shifted(["nested", "item"]), bent, new Set(["nested", "item"]));
check("inner bends travel with both ends", together.size === 1 && together.get("in")[0].x === 330 && together.get("in")[0].y === 320);
check("inner bends are dropped when one end moves alone", innerWaypoints(shifted(["item"]), bent, new Set(["item"])).get("in").length === 0);
check("inner bends stay when nothing moved", innerWaypoints(held, bent, new Set(["item"])).get("in")[0].x === 320);


// Route ends on the drawn outlines: the same cases as the Rust tests.
const casesPath = import.meta.url.replace(/^file:\/\//, "").replace(/flexuml-desktop\/ui\/tests\/[^/]*$/, "flexuml-domain/src/layout/outline_cases.txt");
let casesText;
if (typeof process !== "undefined" && process.versions?.node) {
  casesText = (await import("node:fs")).readFileSync(casesPath, "utf8");
} else {
  const { default: Gio } = await import("gi://Gio");
  casesText = new TextDecoder().decode(Gio.File.new_for_path(casesPath).load_contents(null)[1]);
}
// The shape field of a case: the shape or `-`, then `;key=value` props.
const caseProps = (field) => {
  const [shape, ...entries] = field.split(";");
  // `_` stands for a space, a field has none.
  const props = Object.fromEntries(entries.map((entry) => entry.split(/=(.*)/s).slice(0, 2))
    .map(([key, value]) => [key, value.replace(/_/g, " ")]));
  return shape === "-" ? props : { ...props, shape };
};
const outlineFailures = [];
let outlineCount = 0;
for (const line of casesText.split("\n")) {
  if (!line.trim() || line.startsWith("#") || line.startsWith("bent ") || line.startsWith("inside ")) continue;
  const [, kind, shape, name, width, height, side, latText, endText] = line.trim().split(/\s+/);
  const lat = Number(latText);
  const waypoint = { left: { x: 0, y: lat }, right: { x: 1000, y: lat }, top: { x: lat, y: 0 }, bottom: { x: lat, y: 1000 } }[side];
  const element = { id: "a", kind, name, x: 100, y: 200, width: Number(width), height: Number(height), props: caseProps(shape) };
  const other = { id: "b", kind: "class", name: "b", x: 900, y: 900, width: 100, height: 60, props: {} };
  const [end] = relationshipPoints({ elements: [element, other] }, { from: "a", to: "b", waypoints: [waypoint] });
  const lateral = side === "left" || side === "right";
  if (Math.abs((lateral ? end.y : end.x) - lat) > 1e-6 || Math.abs((lateral ? end.x : end.y) - Number(endText)) > 1e-3) {
    outlineFailures.push(`${line} -> ${end.x},${end.y}`);
  }
  outlineCount += 1;
}
outlineFailures.forEach((line) => say(line));
check(`route ends meet the outline like Rust (${outlineCount} cases)`, outlineCount > 0 && outlineFailures.length === 0);

// Lines between a container and its content match Rust.
const insideFailures = [];
let insideCount = 0;
for (const line of casesText.split("\n")) {
  if (!line.startsWith("inside ")) continue;
  const [, kind, width, height, innerKind, x, y, w, h, waypoint, ...pairs] = line.trim().split(/\s+/);
  const point = (text) => {
    const [px, py] = text.split(",").map(Number);
    return { x: px, y: py };
  };
  const outer = { id: "a", kind, name: "a", x: 100, y: 200, width: Number(width), height: Number(height), props: {} };
  const inner = { id: "b", kind: innerKind, name: "b", parent: "a", x: Number(x), y: Number(y), width: Number(w), height: Number(h), props: {} };
  const rel = { id: "r", from: "a", to: "b", waypoints: waypoint === "-" ? [] : [point(waypoint)] };
  const points = relationshipPoints({ kind: "class", elements: [outer, inner], relationships: [rel] }, rel);
  const wrong = points.length !== pairs.length || pairs.some((pair, i) => Math.abs(points[i].x - point(pair).x) > 1e-3 || Math.abs(points[i].y - point(pair).y) > 1e-3);
  if (wrong) insideFailures.push(`${line} -> ${JSON.stringify(points)}`);
  insideCount += 1;
}
insideFailures.forEach((line) => say(line));
check(`container lines match Rust (${insideCount} cases)`, insideCount > 0 && insideFailures.length === 0);

// Ends whose leg passes beside the figure are bent like in Rust.
const bentFailures = [];
let bentCount = 0;
for (const line of casesText.split("\n")) {
  if (!line.startsWith("bent ")) continue;
  const [, kind, shape, name, width, height, side, latText, ...pairs] = line.trim().split(/\s+/);
  const lat = Number(latText);
  const waypoints = {
    left: [{ x: 0, y: lat }, { x: 0, y: 930 }],
    right: [{ x: 1100, y: lat }, { x: 1100, y: 930 }],
    top: [{ x: lat, y: 0 }, { x: 950, y: 0 }],
    bottom: [{ x: lat, y: 1100 }, { x: 950, y: 1100 }],
  }[side];
  const element = { id: "a", kind, name, x: 100, y: 200, width: Number(width), height: Number(height), props: caseProps(shape) };
  const other = { id: "b", kind: "class", name: "b", x: 900, y: 900, width: 100, height: 60, props: {} };
  const points = relationshipPoints({ elements: [element, other] }, { from: "a", to: "b", waypoints });
  const wrong = pairs.some((pair, i) => {
    const [x, y] = pair.split(",").map(Number);
    return !points[i] || Math.abs(points[i].x - x) > 1e-3 || Math.abs(points[i].y - y) > 1e-3;
  });
  if (wrong) bentFailures.push(`${line} -> ${JSON.stringify(points)}`);
  bentCount += 1;
}
bentFailures.forEach((line) => say(line));
check(`ends beside a figure are bent like Rust (${bentCount} cases)`, bentCount > 0 && bentFailures.length === 0);

if (failed) throw new Error(`${failed} check(s) failed`);
