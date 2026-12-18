// Loads js/main.js: a syntax or import error fails the check; the missing DOM
// of a headless runtime (ReferenceError/TypeError at start-up) is expected.
// Also checks the browser mock keeps the front matter metadata.
// Run: gjs -m tests/main-loads.mjs

import { mockInvoke } from "../js/mock.js";
import { livePathFor } from "../js/live-document.js";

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
check("defaults stay out of the file", !/author:|frame:|titleBlock:/.test(plain));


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

if (failed) throw new Error(`${failed} check(s) failed`);
