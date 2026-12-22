// Layout of the neural architecture figures (tensor, tokens, neuron layer),
// shared by the drawing code and the outlines. Mirrors flexuml-domain.

import { truncateWidth, wrapLines } from "./metrics.js";
import { numberProp } from "./style.js";

// Kinds drawn as a figure with a caption below.
export const NN_FIGURES = new Set(["nn_tensor", "nn_tokens", "nn_neurons", "nn_matrix", "image"]);
export const MATRIX_PATTERNS = ["random", "none", "causal", "diagonal", "banded", "full"];

export function prop(el, key) {
  const value = el.props ? el.props[key] : null;
  return value === undefined || value === null ? "" : String(value).trim();
}

// A whole number prop, clamped to lo..hi, or `fallback`.
function countProp(el, key, lo, hi, fallback) {
  const text = prop(el, key);
  return /^\+?\d+$/.test(text) ? Math.min(hi, Math.max(lo, Number(text))) : fallback;
}

// Caption under a figure and the area left for the figure itself.
export function captionOf(el) {
  const name = wrapLines(el.name, el.width - 4, 12.5, 2, true);
  let dims = prop(el, "dims");
  if (!dims && el.kind === "nn_neurons") dims = prop(el, "units");
  const line = dims ? truncateWidth(dims, el.width - 4, 11) : "";
  const height = name.length || line ? 8 + 15.6 * name.length + (line ? 14.5 : 0) : 0;
  return { name, dims: line, height };
}

export function figureArea(el) {
  const caption = captionOf(el);
  return { x: el.x, y: el.y, w: el.width, h: Math.max(16, el.height - caption.height), caption };
}

// The square cells of a matrix, centred in the figure area. `level` is the
// opacity of the fill of a cell, 0 for an empty one.
export function matrixOf(el, area = figureArea(el)) {
  const rows = countProp(el, "rows", 1, 24, 5);
  const cols = countProp(el, "cols", 1, 24, 5);
  const size = Math.max(0, Math.min(area.w / cols, area.h / rows));
  const grid = { x: area.x + (area.w - cols * size) / 2, y: area.y + (area.h - rows * size) / 2, w: cols * size, h: rows * size };
  const own = prop(el, "pattern");
  const pattern = MATRIX_PATTERNS.includes(own) ? own : "random";
  const level = (row, col) => {
    if (pattern === "full") return 0.55;
    if (pattern === "causal") return col <= row ? 0.55 : 0;
    if (pattern === "diagonal") return col === row ? 0.55 : 0;
    if (pattern === "banded") return Math.abs(col - row) <= 1 ? 0.55 : 0;
    if (pattern === "none") return 0;
    return (((row * 7 + col * 13 + row * col * 5) % 5) / 5) * 0.7 + 0.1;
  };
  const cells = [];
  for (let row = 0; row < rows; row += 1) {
    for (let col = 0; col < cols; col += 1) cells.push({ x: grid.x + col * size, y: grid.y + row * size, size, level: level(row, col) });
  }
  return { rows, cols, size, grid, cells };
}

export function tensorLook(el) {
  const look = prop(el, "look");
  return look === "sheets" || look === "flat" ? look : "volume";
}

export function sheetsOf(el, area = figureArea(el)) {
  const n = countProp(el, "count", 2, 8, 4);
  const s = Math.max(0, Math.min(10, (0.5 * area.w) / (n - 1), (0.5 * area.h) / (n - 1)));
  const w = area.w - (n - 1) * s;
  const h = area.h - (n - 1) * s;
  // Sheet i, the first one in front.
  const sheets = Array.from({ length: n }, (_, i) => ({ x: area.x + i * s, y: area.y + (n - 1 - i) * s, w, h }));
  return { n, s, sheets };
}

export function tokenCells(el, area = figureArea(el)) {
  const list = prop(el, "cells");
  const texts = list
    ? list.split(",").map((cell) => cell.trim()).slice(0, 32)
    : Array.from({ length: countProp(el, "count", 1, 32, 5) }, () => "");
  const vertical = prop(el, "orientation") === "vertical";
  const n = texts.length;
  const size = Math.max(0, ((vertical ? area.h : area.w) - 3 * (n - 1)) / n);
  return texts.map((text, i) => (vertical
    ? { text, x: area.x, y: area.y + i * (size + 3), w: area.w, h: size }
    : { text, x: area.x + i * (size + 3), y: area.y, w: size, h: area.h }));
}

// Circles of a neuron layer. The dots slot stands for the units not drawn.
export function neuronsOf(el, area = figureArea(el)) {
  const n = countProp(el, "count", 1, 16, 5);
  const units = numberProp(el, "units");
  const horizontal = prop(el, "orientation") === "horizontal";
  const length = horizontal ? area.w : area.h;
  const across = horizontal ? area.h : area.w;
  const pitch = length / n;
  const r = Math.max(3, Math.min(0.38 * pitch, across / 2 - 6, 16));
  const cx = area.x + area.w / 2;
  const cy = area.y + area.h / 2;
  const dots = units !== null && units > n ? Math.floor(n / 2) : -1;
  const slots = Array.from({ length: n }, (_, i) => {
    const at = (horizontal ? area.x : area.y) + pitch * (i + 0.5);
    return { x: horizontal ? at : cx, y: horizontal ? cy : at, r, dots: i === dots };
  });
  const capsule = horizontal
    ? { x: area.x, y: cy - r - 6, w: area.w, h: 2 * r + 12 }
    : { x: cx - r - 6, y: area.y, w: 2 * r + 12, h: area.h };
  capsule.rx = Math.min(r + 6, 14);
  return { slots, capsule, horizontal, pitch };
}
