// The "Library" and "My blocks" sections of the palette, with one search box.

import { escapeHtml as esc } from "./icons.js";
import { paletteGlyph } from "./shapes.js";

export const BLOCK_DRAG_TYPE = "application/x-flexuml-block";

// Kept for the session: the search text and which sections and groups are open.
const state = { query: "", open: new Set(["own"]) };
let context = null;

const DEFAULT_GROUP = "Blocks";

const matches = (block, query) => !query || `${block.label} ${block.group}`.toLowerCase().includes(query);

function blockButton({ block, key }) {
  const first = block.elements.find((el) => !el.parent) || block.elements[0];
  return `<button type="button" class="block-item" draggable="true" data-block="${esc(key)}" title="Drag onto the canvas or click to add: ${esc(block.label)}">
    <span class="bi-icon">${paletteGlyph(first.kind)}</span><span class="bi-label">${esc(block.label)}</span></button>`;
}

function ownRow(entry) {
  const action = (name, label, sign) => `<button type="button" class="block-action" data-block-action="${name}" data-block="${esc(entry.key)}" title="${label}" aria-label="${label}: ${esc(entry.block.label)}">${sign}</button>`;
  return `<div class="block-row">${blockButton(entry)}${action("rename", "Rename", "✎")}${action("export", "Export", "⇩")}${action("delete", "Delete", "×")}</div>`;
}

function details(id, title, body, count, forced, extra = "") {
  return `<details class="${extra}" data-open="${esc(id)}"${forced || state.open.has(id) ? " open" : ""}>
    <summary>${esc(title)}<span class="block-count">${count}</span></summary>${body}</details>`;
}

function section(name, title, entries, row, footer = "") {
  const query = state.query.trim().toLowerCase();
  const shown = entries.filter((entry) => matches(entry.block, query));
  const groups = new Map();
  for (const entry of shown) {
    const group = entry.block.group || DEFAULT_GROUP;
    if (!groups.has(group)) groups.set(group, []);
    groups.get(group).push(entry);
  }
  let body = [...groups].map(([group, list]) => (name === "own" && groups.size === 1 && group === DEFAULT_GROUP
    ? list.map(row).join("")
    : details(`${name}/${group}`, group, list.map(row).join(""), list.length, Boolean(query), "block-group"))).join("");
  if (!shown.length) body = `<p class="block-empty">${query ? "No match" : name === "own" ? "Select elements and choose Save as block." : "No blocks for this diagram."}</p>`;
  return details(name, title, body + footer, shown.length, Boolean(query) && shown.length > 0, "block-section");
}

function renderList() {
  const list = context.container.querySelector(".block-list");
  const footer = `<div class="block-foot">
    <button type="button" class="btn btn-ghost btn-small" data-block-action="import">Import</button>
    <button type="button" class="btn btn-ghost btn-small" data-block-action="export-all"${context.own.length ? "" : " disabled"}>Export all</button></div>`;
  list.innerHTML = (context.hasLibrary ? section("library", "Library", context.library, blockButton) : "")
    + section("own", "My blocks", context.own, ownRow, footer);
  for (const node of list.querySelectorAll("details")) {
    node.addEventListener("toggle", () => {
      // A search opens the matches without changing what was open.
      if (state.query.trim()) return;
      if (node.open) state.open.add(node.dataset.open);
      else state.open.delete(node.dataset.open);
    });
  }
}

const items = () => [...context.container.querySelectorAll(".block-item")].filter((node) => node.checkVisibility?.() ?? node.offsetParent !== null);

function bind(container) {
  container.addEventListener("input", (event) => {
    if (!event.target.matches(".block-search")) return;
    state.query = event.target.value;
    renderList();
  });
  container.addEventListener("click", (event) => {
    const action = event.target.closest("[data-block-action]");
    if (action) {
      context.action(action.dataset.blockAction, action.dataset.block || null);
      return;
    }
    const item = event.target.closest(".block-item");
    if (item) context.insert(item.dataset.block);
  });
  container.addEventListener("dragstart", (event) => {
    const item = event.target.closest(".block-item");
    if (!item) return;
    event.dataTransfer.setData(BLOCK_DRAG_TYPE, item.dataset.block);
    event.dataTransfer.effectAllowed = "copy";
    context.drag(item.dataset.block);
  });
  container.addEventListener("dragend", () => context.drag(null));
  container.addEventListener("keydown", (event) => {
    const searching = event.target.matches(".block-search");
    if (searching && event.key === "Enter") {
      event.preventDefault();
      const first = items()[0];
      if (first && state.query.trim()) context.insert(first.dataset.block);
      return;
    }
    if (searching && event.key === "Escape" && state.query) {
      event.stopPropagation();
      state.query = event.target.value = "";
      renderList();
      return;
    }
    if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
    // Arrows walk the blocks and never nudge the selection.
    event.preventDefault();
    event.stopPropagation();
    const all = items();
    const at = all.indexOf(document.activeElement);
    const next = event.key === "ArrowDown" ? at + 1 : at - 1;
    if (next < 0) container.querySelector(".block-search").focus();
    else all[Math.min(next, all.length - 1)]?.focus();
  });
}

// `next`: { library, own: [{ block, key }], hasLibrary, insert, drag, action }.
export function renderBlockPalette(container, next) {
  const first = !context;
  context = { ...next, container };
  if (first) {
    container.innerHTML = `<input type="search" class="input block-search" placeholder="Search blocks" aria-label="Search blocks by name or group" /><div class="block-list"></div>`;
    container.querySelector(".block-search").value = state.query;
    bind(container);
  }
  const focused = document.activeElement?.closest?.(".block-item")?.dataset.block;
  renderList();
  if (focused) container.querySelector(`.block-item[data-block="${focused}"]`)?.focus();
}
