// The "Style" and "Layer" sections of the inspector. They edit the props of the
// selected elements or relationship. Default values are not written, so files
// stay clean.

import { escapeHtml as esc } from "./icons.js";
import { shapeGlyph } from "./shapes.js";
import {
  ELEMENT_STYLE_KEYS, RELATIONSHIP_STYLE_KEYS, SHAPE_NAMES, DIRECTIONS, ARROWS, NN_LAYER_KINDS,
  isShapeable, isRounded, shapeOf, hexValue, parsePoints, DEFAULT_POINTS,
} from "./style.js";
import { prop, tensorLook, MATRIX_PATTERNS } from "./nn.js";

const MIXED = Symbol("mixed");

// Kept for the session: which sections are open and the copied style.
const state = { open: { style: false, layer: true }, clipboard: null, point: 0 };

const SHAPE_LABELS = { pill: "Pill", ellipse: "Ellipse", cuboid: "Cuboid" };
const label = (value) => SHAPE_LABELS[value] || `${value[0].toUpperCase()}${value.slice(1).replace("_", " ")}`;

// The value of a prop shared by all `items`, "" when unset, or MIXED.
function shared(items, key) {
  const values = new Set(items.map((item) => String((item.props && item.props[key]) ?? "").trim()));
  return values.size === 1 ? [...values][0] : MIXED;
}

function applies(item, key) {
  const element = item.from === undefined;
  if (!element) return true;
  const shape = shapeOf(item);
  if (key === "shape") return isShapeable(item.kind);
  if (key === "radius") return isRounded(item.kind) && (!shape || ["box", "rounded", "pill"].includes(shape));
  if (key === "taper" || key === "direction") return shape === "trapezoid";
  if (key === "points") return isShapeable(item.kind) && item.props?.shape === "polygon";
  if (key === "depth") return shape === "cuboid" || (item.kind === "nn_tensor" && tensorLook(item) === "volume");
  return true;
}

// Writes a prop, or removes it for an empty value.
function writeProp(item, key, value) {
  const props = { ...(item.props || {}) };
  if (value === "" || value === null) delete props[key];
  else props[key] = String(value);
  item.props = props;
}

// ---------------------------------------------------------------------------
// Controls
// ---------------------------------------------------------------------------

function selectField(id, text, value, options) {
  const mixed = value === MIXED ? `<option value="__mixed" selected disabled>Mixed</option>` : "";
  const known = options.some(([v]) => v === value);
  return `<div class="field"><label for="${id}">${text}</label>
    <select id="${id}" class="select" data-key="${id.slice(3)}">${mixed}${options.map(([v, t]) =>
      `<option value="${v}"${v === value || (!known && value !== MIXED && v === "") ? " selected" : ""}>${t}</option>`).join("")}</select></div>`;
}

function inputField(id, text, value, { type = "text", placeholder = "", attrs = "" } = {}) {
  const mixed = value === MIXED;
  return `<div class="field"><label for="${id}">${text}</label>
    <input id="${id}" class="input" type="${type}" data-key="${id.slice(3)}" value="${mixed ? "" : esc(value)}" placeholder="${mixed ? "Mixed" : esc(placeholder)}" ${attrs}/></div>`;
}

function paintField(key, text, value, { none = true } = {}) {
  const mixed = value === MIXED;
  const hex = !mixed && hexValue(value) && value.length === 7 ? value : "#ffffff";
  const note = mixed ? "Mixed" : value === "" ? "Default" : value === "none" ? "None" : value;
  return `<div class="field paint-field"><label for="sp-${key}">${text}</label>
    <div class="paint-row">
      <input type="color" id="sp-${key}" class="color-swatch small${value === "" || value === "none" || mixed ? " is-unset" : ""}" data-key="${key}" value="${hex}" />
      <span class="paint-value" data-value-of="${key}">${esc(note)}</span>
      ${none ? `<button type="button" class="btn btn-ghost btn-small" data-set="${key}" data-to="none" aria-pressed="${value === "none"}" aria-label="${text}: none">None</button>` : ""}
      <button type="button" class="btn btn-ghost btn-small" data-set="${key}" data-to="" aria-label="${text}: default">Default</button>
    </div></div>`;
}

function actionsMarkup(type) {
  return `<div class="style-actions">
    <button type="button" class="btn btn-outline btn-small" data-style-action="reset">Reset style</button>
    <button type="button" class="btn btn-outline btn-small" data-style-action="copy">Copy style</button>
    <button type="button" class="btn btn-outline btn-small" data-style-action="paste"${state.clipboard?.type === type ? "" : " disabled"}>Paste style</button>
  </div>`;
}

function elementStyleBody(items) {
  const all = (key) => items.every((item) => applies(item, key));
  const at = (key) => shared(items, key);
  const opacity = at("fill_opacity");
  let out = paintField("fill", "Fill", at("fill"));
  out += `<div class="field"><label for="sp-fill_opacity">Fill opacity <span class="paint-value" data-value-of="fill_opacity">${opacity === MIXED ? "Mixed" : opacity === "" ? "Default" : `${Math.round(Number(opacity) * 100)}%`}</span></label>
    <input id="sp-fill_opacity" class="range" type="range" min="0" max="1" step="0.05" data-key="fill_opacity" value="${opacity === MIXED || opacity === "" ? 1 : esc(opacity)}" /></div>`;
  out += paintField("stroke", "Outline", at("stroke"));
  out += `<div class="field-row">${inputField("sp-stroke_width", "Width", at("stroke_width"), { type: "number", placeholder: "Default", attrs: 'min="0" max="12" step="0.5" ' })}
    ${selectField("sp-stroke_style", "Dash", at("stroke_style"), [["", "Default"], ["solid", "Solid"], ["dashed", "Dashed"], ["dotted", "Dotted"]])}</div>`;
  // Pictures have no shadow unless one is asked for.
  const picture = items.every((item) => item.kind === "image");
  const shadows = picture ? [["", "None (default)"], ["soft", "Soft"], ["strong", "Strong"]] : [["", "Soft (default)"], ["none", "None"], ["strong", "Strong"]];
  const shadowValue = at("shadow") === (picture ? "none" : "soft") ? "" : at("shadow");
  out += `<div class="field-row">${selectField("sp-shadow", "Shadow", shadowValue, shadows)}
    ${all("radius") ? inputField("sp-radius", "Corner radius", at("radius"), { type: "number", placeholder: "Default", attrs: 'min="0" max="80" step="1" ' }) : ""}</div>`;
  if (all("shape")) {
    const current = at("shape");
    const choice = (value, content, name) => `<button type="button" role="radio" class="shape-choice" data-set="shape" data-to="${value}" aria-checked="${current === value}" title="${name}" aria-label="${name}">${content}</button>`;
    out += `<div class="field"><span class="field-label" id="sp-shape-label">Shape${current === MIXED ? " (mixed)" : ""}</span>
      <div class="shape-picker" role="radiogroup" aria-labelledby="sp-shape-label">
        ${choice("", "Auto", "Default shape")}${SHAPE_NAMES.map((name) => choice(name, shapeGlyph(name), label(name))).join("")}
      </div></div>`;
  }
  if (all("taper")) {
    out += `<div class="field-row">${inputField("sp-taper", "Taper", at("taper"), { type: "number", placeholder: "0.22", attrs: 'min="0" max="0.45" step="0.01" ' })}
      ${selectField("sp-direction", "Short side", at("direction"), [["", "Default"], ...DIRECTIONS.map((d) => [d, label(d)])])}</div>`;
  }
  if (all("depth")) {
    out += inputField("sp-depth", "Depth", at("depth"), { type: "number", placeholder: "Auto", attrs: 'min="0" step="1" ' });
  }
  if (all("points")) out += polygonField(at("points"));
  return out + paintField("text_color", "Text color", at("text_color"), { none: false }) + actionsMarkup("element");
}

// The polygon editor: a miniature with draggable corners and the raw text.
const PAD = 12;
const PW = 200;
const PH = 130;
const toView = ([x, y]) => [PAD + x * PW, PAD + y * PH];
const pointsText = (points) => points.map(([x, y]) => `${Number(x.toFixed(3))},${Number(y.toFixed(3))}`).join(" ");

function polygonField(value) {
  const points = value === MIXED ? null : parsePoints(value);
  let editor = "";
  if (points) {
    editor = `<svg class="poly-editor" viewBox="0 0 ${PW + 2 * PAD} ${PH + 2 * PAD}" role="group" aria-label="Polygon corners. Arrows move a corner, Delete removes it.">
      <rect x="${PAD}" y="${PAD}" width="${PW}" height="${PH}" class="poly-frame"/>
      <polygon class="poly-area" points="${points.map((p) => toView(p).join(",")).join(" ")}"/>
      ${points.map((p, i) => {
        const [cx, cy] = toView(p);
        return `<circle class="poly-point${i === state.point ? " is-current" : ""}" data-point="${i}" cx="${cx}" cy="${cy}" r="6" tabindex="0" role="button" aria-label="Corner ${i + 1}"/>`;
      }).join("")}</svg>
    <div class="style-actions">
      <button type="button" class="btn btn-outline btn-small" data-poly="add"${points.length >= 24 ? " disabled" : ""}>Add point</button>
      <button type="button" class="btn btn-outline btn-small" data-poly="remove"${points.length <= 3 ? " disabled" : ""}>Remove point</button>
    </div>`;
  }
  return `<div class="field">${editor}</div>${inputField("sp-points", "Points", value, { placeholder: DEFAULT_POINTS })}`;
}

function relationshipStyleBody(items) {
  const at = (key) => shared(items, key);
  const markers = [["", "Default"], ...ARROWS.map((name) => [name, name === "diamond_filled" ? "Diamond, filled" : label(name)])];
  return `<div class="field-row">${selectField("sp-stroke_style", "Dash", at("stroke_style"), [["", "Default"], ["solid", "Solid"], ["dashed", "Dashed"], ["dotted", "Dotted"]])}
      ${inputField("sp-stroke_width", "Width", at("stroke_width"), { type: "number", placeholder: "Default", attrs: 'min="0.5" max="8" step="0.1" ' })}</div>
    <div class="field-row">${selectField("sp-arrow_start", "Start marker", at("arrow_start"), markers)}
      ${selectField("sp-arrow_end", "End marker", at("arrow_end"), markers)}</div>
    ${inputField("sp-radius", "Bend radius", at("radius"), { type: "number", placeholder: "9", attrs: 'min="0" max="60" step="1" ' })}
    ${paintField("text_color", "Text color", at("text_color"), { none: false })}
    ${actionsMarkup("relationship")}`;
}

// ---------------------------------------------------------------------------
// Layer fields of the neural architecture kinds
// ---------------------------------------------------------------------------

function layerFields(el) {
  const kind = el.kind;
  const value = (key) => prop(el, key);
  const text = (key, name, placeholder) => inputField(`lp-${key}`, name, value(key), { placeholder });
  const number = (key, name, placeholder, attrs) => inputField(`lp-${key}`, name, value(key), { type: "number", placeholder, attrs });
  const select = (key, name, options) => selectField(`lp-${key}`, name, value(key), options);
  const dims = () => text("dims", "Dimensions", "64×112×112");
  const textDirection = () => select("text_orientation", "Text", [["", "Horizontal"], ["vertical", "Vertical"]]);
  const weights = () => select("state", "Weights", [["", "Default"], ["frozen", "Frozen"], ["trainable", "Trainable"]]);
  if (NN_LAYER_KINDS.has(kind) || kind === "nn_loss" || kind === "nn_data") {
    // One line per `|` in the stored value.
    const lines = value("params").split(" | ").join("\n");
    return `<div class="field"><label for="lp-params">Parameters</label>
        <textarea id="lp-params" class="textarea" rows="${Math.min(4, Math.max(2, lines.split("\n").length))}" data-key="params" placeholder="3×3, s=2">${esc(lines)}</textarea>
        <span class="hint">Up to 4 lines.</span></div>`
      + dims() + textDirection() + (NN_LAYER_KINDS.has(kind) ? weights() : "");
  }
  if (kind === "nn_tensor") {
    return dims() + select("look", "Look", [["", "Volume"], ["sheets", "Sheets"], ["flat", "Flat"]])
      + (tensorLook(el) === "sheets" ? number("count", "Sheets", "4", 'min="2" max="8" ') : "") + weights();
  }
  if (kind === "nn_matrix") {
    return `<div class="field-row">${number("rows", "Rows", "5", 'min="1" max="24" ')}${number("cols", "Columns", "5", 'min="1" max="24" ')}</div>`
      + select("pattern", "Pattern", MATRIX_PATTERNS.map((p) => [p === "random" ? "" : p, label(p)])) + dims();
  }
  if (kind === "nn_tokens") {
    return text("cells", "Cells", "The, cat, sat") + number("count", "Empty cells", "5", 'min="1" max="32" ')
      + select("orientation", "Orientation", [["", "Horizontal"], ["vertical", "Vertical"]]) + dims() + weights();
  }
  if (kind === "nn_neurons") {
    return `<div class="field-row">${number("count", "Circles", "5", 'min="1" max="16" ')}${number("units", "Units", "512", 'min="1" ')}</div>`
      + select("orientation", "Orientation", [["", "Vertical"], ["horizontal", "Horizontal"]]) + dims();
  }
  if (kind === "nn_op") {
    const ops = ["add", "subtract", "multiply", "concat", "dot", "mean", "sample", "wave", "split", "hadamard", "sigmoid", "softmax", "max"];
    return inputField("lp-op", "Operator", value("op"), { placeholder: "add", attrs: 'list="lp-op-list" ' })
      + `<datalist id="lp-op-list">${ops.map((op) => `<option value="${op}"></option>`).join("")}</datalist>
        <span class="hint">Pick one or type up to 3 characters.</span>`;
  }
  if (kind === "image") {
    return select("fit", "Fit", [["", "Contain"], ["cover", "Cover"], ["stretch", "Stretch"]])
      + number("opacity", "Opacity", "1", 'min="0" max="1" step="0.05" ')
      + text("alt", "Alternative text", "What the picture shows") + dims();
  }
  if (kind === "nn_group") return text("repeat", "Repeat", "×6") + weights();
  return "";
}

// ---------------------------------------------------------------------------
// Sections
// ---------------------------------------------------------------------------

function section(name, title, body) {
  return `<details class="insp-group" data-group="${name}"${state.open[name] ? " open" : ""}>
    <summary>${title}</summary><div class="insp-group-body">${body}</div></details>`;
}

// Fills the `[data-slot]` placeholders of the inspector with the sections.
// `ctx` gives the editing steps of the editor:
//   type "element" or "relationship", items, pushUndo, bindLive, changed.
// Returns a function that redraws the sections after the props changed
// elsewhere.
export function mountStylePanel(panel, ctx) {
  const { type, items, pushUndo, bindLive, changed } = ctx;
  const single = items.length === 1 ? items[0] : null;
  const layerBody = () => {
    if (!single) return "";
    if (type === "element") return layerFields(single);
    if (single.kind !== "nn_gradient") return "";
    return `<label class="check-row"><input type="checkbox" id="lp-stop" data-key="stop"${prop(single, "stop") === "true" ? " checked" : ""} /> Stop gradient</label>`;
  };

  const propsArea = () => panel.querySelector("#f-props, #f-rel-props");
  const syncProps = () => {
    const area = propsArea();
    if (area && area !== document.activeElement && single) {
      area.value = Object.entries(single.props || {}).map(([key, value]) => `${key}: ${value}`).join("\n");
    }
  };

  // Every change shows at once in the values, the free text and the canvas.
  const set = (key, value) => {
    for (const item of items) if (value === "" || applies(item, key)) writeProp(item, key, value);
  };
  const commit = () => {
    changed();
    syncProps();
  };

  const draw = () => {
    const focused = document.activeElement;
    const mark = focused && panel.contains(focused) && focused.closest("[data-slot]")
      ? focused.id ? `#${focused.id}` : focused.dataset.set ? `[data-set="${focused.dataset.set}"][data-to="${focused.dataset.to}"]`
        : focused.dataset.styleAction ? `[data-style-action="${focused.dataset.styleAction}"]` : ""
      : "";
    const style = panel.querySelector('[data-slot="style"]');
    if (style) {
      style.innerHTML = section("style", "Style", type === "element" ? elementStyleBody(items) : relationshipStyleBody(items));
    }
    const layer = panel.querySelector('[data-slot="layer"]');
    if (layer) {
      const body = layerBody();
      layer.innerHTML = body ? section("layer", single.kind === "image" ? "Picture" : "Layer", body) : "";
    }
    bind();
    if (mark) panel.querySelector(mark)?.focus();
  };

  const bind = () => {
    for (const slot of panel.querySelectorAll("[data-slot]")) {
      slot.querySelector("details")?.addEventListener("toggle", (event) => {
        state.open[event.target.dataset.group] = event.target.open;
      });
      // Typed values and drags are one undo step per focus.
      slot.querySelectorAll("input[data-key], textarea[data-key]").forEach((input) => {
        const key = input.dataset.key;
        const live = input.type !== "checkbox";
        bindLive(input, (node) => {
          let value = node.type === "checkbox" ? (node.checked ? "true" : "") : node.value;
          if (node.tagName === "TEXTAREA") value = value.split("\n").map((line) => line.trim()).filter(Boolean).slice(0, 4).join(" | ");
          else if (node.type !== "text") value = value.trim();
          set(key, value);
          const shown = slot.querySelector(`[data-value-of="${key}"]`);
          if (shown) shown.textContent = key === "fill_opacity" ? `${Math.round(Number(value) * 100)}%` : value || "Default";
          node.classList.remove("is-unset");
          queueMicrotask(syncProps);
        }, live ? undefined : { event: "change", coalesce: false });
      });
      slot.querySelectorAll("select[data-key]").forEach((select) => {
        select.addEventListener("change", () => {
          pushUndo();
          set(select.dataset.key, select.value);
          commit();
          draw();
        });
      });
      slot.querySelectorAll("[data-set]").forEach((button) => {
        button.addEventListener("click", () => {
          pushUndo();
          set(button.dataset.set, button.dataset.to);
          // A polygon starts from a default outline.
          if (button.dataset.set === "shape" && button.dataset.to === "polygon") {
            for (const item of items) if (applies(item, "points") && !parsePoints(item.props.points)) writeProp(item, "points", DEFAULT_POINTS);
          }
          commit();
          draw();
        });
      });
      // Arrows walk the shape picker and never nudge the element.
      slot.querySelector('[role="radiogroup"]')?.addEventListener("keydown", (event) => {
        const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[event.key];
        if (!step) return;
        event.preventDefault();
        event.stopPropagation();
        const choices = [...event.currentTarget.querySelectorAll(".shape-choice")];
        choices[(choices.indexOf(document.activeElement) + step + choices.length) % choices.length]?.focus();
      });
      bindPolygon(slot);
      slot.querySelectorAll("[data-style-action]").forEach((button) => {
        button.addEventListener("click", () => styleAction(button.dataset.styleAction));
      });
    }
  };

  const bindPolygon = (slot) => {
    const svg = slot.querySelector(".poly-editor");
    if (!svg) return;
    const read = () => parsePoints(shared(items, "points"));
    const clamp = (n) => Math.min(1, Math.max(0, n));
    const paint = (points) => {
      svg.querySelector(".poly-area").setAttribute("points", points.map((p) => toView(p).join(",")).join(" "));
      svg.querySelectorAll(".poly-point").forEach((circle, i) => {
        if (!points[i]) return;
        const [cx, cy] = toView(points[i]);
        circle.setAttribute("cx", cx);
        circle.setAttribute("cy", cy);
      });
      const field = slot.querySelector("#sp-points");
      if (field) field.value = pointsText(points);
    };
    const write = (points) => {
      set("points", pointsText(points));
      commit();
      paint(points);
    };
    const redraw = (focus) => {
      draw();
      if (focus) panel.querySelector(`.poly-point[data-point="${state.point}"]`)?.focus();
    };
    const remove = () => {
      const points = read();
      if (!points || points.length <= 3) return;
      pushUndo();
      points.splice(state.point, 1);
      state.point = Math.max(0, state.point - 1);
      write(points);
      redraw(true);
    };
    svg.querySelectorAll(".poly-point").forEach((circle) => {
      const index = Number(circle.dataset.point);
      const select = () => {
        state.point = index;
        svg.querySelectorAll(".poly-point").forEach((other) => other.classList.toggle("is-current", other === circle));
      };
      circle.addEventListener("focus", select);
      // One drag is one undo step.
      circle.addEventListener("pointerdown", (event) => {
        event.preventDefault();
        circle.focus();
        const points = read();
        let pushed = false;
        const move = (e) => {
          const at = new DOMPoint(e.clientX, e.clientY).matrixTransform(svg.getScreenCTM().inverse());
          if (!pushed) {
            pushUndo();
            pushed = true;
          }
          points[index] = [clamp((at.x - PAD) / PW), clamp((at.y - PAD) / PH)];
          write(points);
        };
        const up = () => {
          window.removeEventListener("pointermove", move);
          window.removeEventListener("pointerup", up);
          window.removeEventListener("pointercancel", up);
        };
        window.addEventListener("pointermove", move);
        window.addEventListener("pointerup", up);
        window.addEventListener("pointercancel", up);
      });
      let held = false;
      circle.addEventListener("keydown", (event) => {
        const delta = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[event.key];
        if (event.key === "Delete" || event.key === "Backspace") {
          event.preventDefault();
          event.stopPropagation();
          remove();
          return;
        }
        if (!delta) return;
        event.preventDefault();
        event.stopPropagation();
        const points = read();
        const step = event.shiftKey ? 0.01 : 0.05;
        // A held key is one undo step.
        if (!held) pushUndo();
        held = true;
        points[index] = [clamp(points[index][0] + delta[0] * step), clamp(points[index][1] + delta[1] * step)];
        write(points);
      });
      circle.addEventListener("keyup", () => { held = false; });
    });
    slot.querySelector('[data-poly="add"]')?.addEventListener("click", () => {
      const points = read();
      if (!points || points.length >= 24) return;
      pushUndo();
      // In the middle of the side that starts at the current corner.
      const a = points[state.point] || points[0];
      const b = points[(state.point + 1) % points.length];
      points.splice(state.point + 1, 0, [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2]);
      state.point += 1;
      write(points);
      redraw(true);
    });
    slot.querySelector('[data-poly="remove"]')?.addEventListener("click", remove);
  };

  const styleAction = (action) => {
    const keys = type === "element" ? ELEMENT_STYLE_KEYS : RELATIONSHIP_STYLE_KEYS;
    if (action === "copy") {
      const source = items.find((item) => item.id === ctx.primaryId) || items[0];
      const values = Object.fromEntries(keys.filter((key) => source.props?.[key] !== undefined).map((key) => [key, source.props[key]]));
      state.clipboard = { type, values, color: source.color || null };
      ctx.notify("Style copied");
      draw();
      return;
    }
    const copied = action === "paste" ? state.clipboard : null;
    if (action === "paste" && copied?.type !== type) return;
    pushUndo();
    for (const item of items) {
      for (const key of keys) writeProp(item, key, "");
      if (!copied) continue;
      item.color = copied.color;
      // The shape first: the other keys depend on it.
      for (const key of ["shape", ...keys.filter((name) => name !== "shape")]) {
        if (copied.values[key] !== undefined && applies(item, key)) writeProp(item, key, copied.values[key]);
      }
    }
    commit();
    ctx.rerender();
  };

  draw();
  return draw;
}
