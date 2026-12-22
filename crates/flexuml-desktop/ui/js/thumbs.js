// Decorative mini previews for the 23 diagram kinds shown on the welcome
// screen. They are small schematic drawings in the colours of the diagram
// families (see styles.css). They are not renderings of real documents.
// Every thumbnail uses the same margins, stroke widths and arrowhead size.

const LINE = 'fill="none" stroke="var(--c-edge)" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"';
const DASH = 'stroke-dasharray="4 3"';
const LIFE = 'stroke="var(--c-border-strong)" stroke-width="1.3" stroke-dasharray="3 3"';

function svg(inner) {
  return `<svg viewBox="0 0 220 110" xmlns="http://www.w3.org/2000/svg" aria-hidden="true">${inner}</svg>`;
}

// Wrap shapes in a colour family. The family class sets the --k-* variables.
function fam(name, inner) {
  return `<g class="k-${name}">${inner}</g>`;
}

// A tiny grey bar stands in for text.
function bar(x1, x2, y) {
  return `<line x1="${x1}" y1="${y}" x2="${x2}" y2="${y}" stroke="var(--c-muted)" stroke-width="2" stroke-linecap="round" opacity=".5"/>`;
}

// A box with an optional header band, text bars and a centred name bar.
function box(x, y, w, h, o = {}) {
  const rx = o.rx ?? 4;
  const dash = o.dash ? ` ${DASH}` : '';
  let s = `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${rx}" fill="${o.fill ?? 'var(--c-surface)'}" stroke="var(--k-border)" stroke-width="1.4"${dash}/>`;
  if (o.head !== false) {
    s += `<path d="M${x} ${y + 12} V${y + rx} Q${x} ${y} ${x + rx} ${y} H${x + w - rx} Q${x + w} ${y} ${x + w} ${y + rx} V${y + 12} Z" fill="var(--k-soft)" stroke="var(--k-border)" stroke-width="1.4"/>`;
    s += bar(x + w * 0.3, x + w * 0.7, y + 6);
  }
  if (o.bar) s += bar(x + w * 0.25, x + w * 0.75, y + h / 2 + (o.head === false ? 0 : 6));
  for (let i = 0; i < (o.rows ?? 0); i++) {
    s += bar(x + 7, x + w - 7 - (i % 2) * 12, y + 18 + i * 6);
  }
  return s;
}

// A package: a tab above a body.
function pkg(x, y, w, h) {
  return `<rect x="${x}" y="${y - 8}" width="28" height="10" rx="3" fill="var(--k-soft)" stroke="var(--k-border)" stroke-width="1.4"/>` + box(x, y, w, h, { head: false, bar: true });
}

// Stacked sheets of a feature map, the back one first.
function sheetStack(x, y, w, h) {
  return [2, 1, 0].map((i) => `<rect x="${x + i * 3}" y="${y + (2 - i) * 4}" width="${w}" height="${h}" rx="2" fill="var(--k-soft)" stroke="var(--k-border)" stroke-width="1.4"/>`).join("");
}

// A UML actor with its hand at (cx + 8, cy - 6).
function actor(cx, cy) {
  return `<g fill="none" stroke="var(--k-ink)" stroke-width="1.6" stroke-linecap="round">
    <circle cx="${cx}" cy="${cy - 14}" r="4.5"/>
    <path d="M${cx} ${cy - 9.5} V${cy + 6} M${cx - 8} ${cy - 6} H${cx + 8} M${cx} ${cy + 6} L${cx - 7} ${cy + 16} M${cx} ${cy + 6} L${cx + 7} ${cy + 16}"/>
  </g>`;
}

// A database cylinder. Its top is at y.
function cyl(x, y, w, h) {
  const rx = w / 2, ry = 4;
  return `<path d="M${x} ${y + ry} V${y + h - ry} A${rx} ${ry} 0 0 0 ${x + w} ${y + h - ry} V${y + ry} Z" fill="var(--k-soft)" stroke="var(--k-border)" stroke-width="1.4"/>
    <ellipse cx="${x + rx}" cy="${y + ry}" rx="${rx}" ry="${ry}" fill="var(--k-soft)" stroke="var(--k-border)" stroke-width="1.4"/>`;
}

// A 3D node. The front face is at (x, y + d). The right side is at x + w + d.
function cube(x, y, w, h, d = 8) {
  const f = y + d;
  return `<polygon points="${x},${f} ${x + d},${y} ${x + w + d},${y} ${x + w + d},${y + h} ${x + w},${f + h} ${x + w},${f}" fill="var(--k-border)" stroke="var(--k-border)" stroke-width="1.4" stroke-linejoin="round"/>
    <rect x="${x}" y="${f}" width="${w}" height="${h}" fill="var(--k-soft)" stroke="var(--k-border)" stroke-width="1.4"/>`;
}

// Round a polyline with small quadratic bends. The line keeps its end points.
function route(pts, r = 4) {
  let d = `M${pts[0][0]} ${pts[0][1]}`;
  for (let i = 1; i < pts.length - 1; i++) {
    const [px, py] = pts[i - 1], [x, y] = pts[i], [nx, ny] = pts[i + 1];
    const d1 = Math.hypot(x - px, y - py), d2 = Math.hypot(nx - x, ny - y);
    const k = Math.min(r, d1 / 2, d2 / 2);
    const ax = x + ((px - x) * k) / d1, ay = y + ((py - y) * k) / d1;
    const bx = x + ((nx - x) * k) / d2, by = y + ((ny - y) * k) / d2;
    d += ` L${ax.toFixed(2)} ${ay.toFixed(2)} Q${x} ${y} ${bx.toFixed(2)} ${by.toFixed(2)}`;
  }
  const last = pts[pts.length - 1];
  return `${d} L${last[0]} ${last[1]}`;
}

// An arrowhead whose tip is the last point. It points away from the previous point.
function arrow([x, y], [px, py], kind = 'filled') {
  const len = Math.hypot(x - px, y - py);
  const ux = (x - px) / len, uy = (y - py) / len;
  const L = 8, W = 4.5;
  const bx = x - ux * L, by = y - uy * L;
  const ax = bx - uy * W, ay = by + ux * W;
  const cx = bx + uy * W, cy = by - ux * W;
  if (kind === 'open') {
    return `<path d="M${ax.toFixed(2)} ${ay.toFixed(2)} L${x} ${y} L${cx.toFixed(2)} ${cy.toFixed(2)}" ${LINE}/>`;
  }
  const fill = kind === 'hollow' ? 'var(--c-surface)' : 'var(--c-edge)';
  return `<path d="M${x} ${y} L${ax.toFixed(2)} ${ay.toFixed(2)} L${cx.toFixed(2)} ${cy.toFixed(2)} Z" fill="${fill}" stroke="var(--c-edge)" stroke-width="1.5" stroke-linejoin="round"/>`;
}

// A connector. Pass the end points on the edges of shapes.
function edge(pts, o = {}) {
  const n = pts.length;
  let out = `<path d="${route(pts)}" ${LINE}${o.dash ? ` ${DASH}` : ''}/>`;
  if (o.head) out += arrow(pts[n - 1], pts[n - 2], o.head);
  return out;
}

const THUMBS = {
  class: () => svg(
    fam('blue', box(12, 12, 60, 38, { rows: 2 }) + box(146, 12, 62, 38, { rows: 2 }) + box(79, 62, 62, 38, { rows: 2 })) +
    edge([[72, 31], [146, 31]]) +
    edge([[42, 50], [42, 80], [79, 80]], { head: 'open' }) +
    edge([[177, 50], [177, 80], [141, 80]], { head: 'hollow' })
  ),
  object: () => svg(
    fam('blue', box(12, 30, 64, 44, { rows: 2 }) + box(140, 12, 68, 30) + box(140, 68, 68, 30)) +
    edge([[76, 44], [108, 44], [108, 27], [140, 27]]) +
    edge([[76, 60], [108, 60], [108, 83], [140, 83]])
  ),
  component: () => svg(
    fam('blue',
      box(12, 28, 72, 48, { rows: 2 }) +
      `<rect x="8" y="38" width="8" height="6" rx="1" fill="var(--k-soft)" stroke="var(--k-border)" stroke-width="1.2"/>` +
      `<rect x="8" y="52" width="8" height="6" rx="1" fill="var(--k-soft)" stroke="var(--k-border)" stroke-width="1.2"/>` +
      box(136, 28, 72, 48, { rows: 2 }) +
      `<rect x="204" y="38" width="8" height="6" rx="1" fill="var(--k-soft)" stroke="var(--k-border)" stroke-width="1.2"/>` +
      `<rect x="204" y="52" width="8" height="6" rx="1" fill="var(--k-soft)" stroke="var(--k-border)" stroke-width="1.2"/>`
    ) +
    edge([[84, 52], [104, 52]]) +
    edge([[116, 52], [136, 52]]) +
    fam('teal', `<circle cx="110" cy="52" r="6" fill="var(--k-soft)" stroke="var(--k-border)" stroke-width="1.4"/>`)
  ),
  composite: () => svg(
    fam('blue',
      `<rect x="10" y="12" width="124" height="84" rx="8" fill="var(--k-soft)" fill-opacity=".35" stroke="var(--k-border)" stroke-width="1.4"/>` +
      box(22, 28, 44, 34, { rows: 1 }) + box(74, 28, 44, 34, { rows: 1 }) + box(160, 30, 48, 30, { rows: 1 })
    ) +
    edge([[66, 45], [74, 45]]) +
    edge([[118, 45], [160, 45]], { head: 'filled' })
  ),
  package: () => svg(
    fam('blue', pkg(12, 22, 72, 44) + pkg(136, 22, 72, 44) + pkg(74, 74, 72, 28)) +
    edge([[84, 44], [136, 44]], { dash: true, head: 'open' }) +
    edge([[48, 66], [48, 88], [74, 88]], { dash: true, head: 'open' }) +
    edge([[172, 66], [172, 88], [146, 88]], { head: 'hollow' })
  ),
  deployment: () => svg(
    fam('slate', cube(12, 16, 62, 44) + cube(138, 16, 62, 44) +
      `<rect x="96" y="84" width="40" height="18" rx="2" fill="var(--k-soft)" stroke="var(--k-border)" stroke-width="1.4"/>` + bar(106, 126, 93)) +
    edge([[82, 46], [138, 46]]) +
    edge([[169, 68], [169, 93], [136, 93]], { dash: true, head: 'open' })
  ),
  profile: () => svg(
    fam('blue', pkg(12, 30, 68, 50) + box(140, 14, 68, 30, { rows: 1 })) +
    fam('violet', box(140, 64, 68, 30, { rows: 1 })) +
    edge([[80, 44], [110, 44], [110, 29], [140, 29]], { head: 'hollow' }) +
    edge([[80, 70], [110, 70], [110, 79], [140, 79]], { dash: true, head: 'open' })
  ),
  usecase: () => svg(
    `<rect x="68" y="10" width="142" height="84" rx="8" fill="none" stroke="var(--c-border-strong)" stroke-width="1.4"/>` +
    fam('slate', actor(30, 54)) +
    fam('blue',
      `<ellipse cx="118" cy="34" rx="34" ry="12" fill="var(--k-soft)" stroke="var(--k-border)" stroke-width="1.4"/>` +
      `<ellipse cx="118" cy="76" rx="34" ry="12" fill="var(--k-soft)" stroke="var(--k-border)" stroke-width="1.4"/>`
    ) +
    edge([[118, 46], [118, 64]], { dash: true, head: 'open' }) +
    edge([[38, 48], [58, 48], [58, 34], [84, 34]]) +
    edge([[38, 48], [58, 48], [58, 76], [84, 76]])
  ),
  activity: () => svg(
    `<circle cx="22" cy="54" r="6" fill="var(--c-ink)"/>` +
    fam('blue', box(44, 38, 50, 32, { rx: 10, head: false, bar: true }) +
      box(160, 18, 46, 24, { rx: 8, head: false, bar: true }) +
      box(160, 68, 46, 24, { rx: 8, head: false, bar: true })) +
    fam('amber', `<polygon points="126,42 138,54 126,66 114,54" fill="var(--k-soft)" stroke="var(--k-border)" stroke-width="1.4" stroke-linejoin="round"/>`) +
    edge([[28, 54], [44, 54]], { head: 'filled' }) +
    edge([[94, 54], [114, 54]], { head: 'filled' }) +
    edge([[126, 42], [126, 30], [160, 30]], { head: 'filled' }) +
    edge([[126, 66], [126, 80], [160, 80]], { head: 'filled' })
  ),
  state: () => svg(
    `<circle cx="20" cy="54" r="5" fill="var(--c-ink)"/>` +
    fam('blue', box(40, 38, 56, 32, { rx: 12, head: false, bar: true }) +
      box(124, 38, 56, 32, { rx: 12, head: false, bar: true })) +
    `<circle cx="200" cy="54" r="7" fill="var(--c-surface)" stroke="var(--c-ink)" stroke-width="1.5"/><circle cx="200" cy="54" r="3.5" fill="var(--c-ink)"/>` +
    edge([[25, 54], [40, 54]], { head: 'filled' }) +
    edge([[96, 54], [124, 54]], { head: 'filled' }) +
    edge([[180, 54], [193, 54]], { head: 'filled' })
  ),
  sequence: () => svg(
    `<line x1="42" y1="28" x2="42" y2="102" ${LIFE}/>` +
    `<line x1="110" y1="28" x2="110" y2="102" ${LIFE}/>` +
    `<line x1="178" y1="28" x2="178" y2="102" ${LIFE}/>` +
    fam('blue', box(22, 10, 40, 18, { rx: 5, head: false, bar: true }) +
      box(90, 10, 40, 18, { rx: 5, head: false, bar: true }) +
      box(158, 10, 40, 18, { rx: 5, head: false, bar: true }) +
      `<rect x="106" y="40" width="8" height="46" rx="1.5" fill="var(--k-soft)" stroke="var(--k-border)" stroke-width="1.2"/>` +
      `<rect x="174" y="56" width="8" height="30" rx="1.5" fill="var(--k-soft)" stroke="var(--k-border)" stroke-width="1.2"/>`) +
    edge([[42, 46], [106, 46]], { head: 'filled' }) +
    edge([[114, 62], [174, 62]], { head: 'filled' }) +
    edge([[174, 80], [114, 80]], { dash: true, head: 'open' })
  ),
  communication: () => svg(
    fam('blue', box(84, 38, 56, 34, { head: false, bar: true }) +
      box(12, 14, 52, 26, { head: false, bar: true }) +
      box(152, 14, 56, 26, { head: false, bar: true }) +
      box(152, 70, 56, 26, { head: false, bar: true })) +
    edge([[64, 27], [74, 27], [74, 55], [84, 55]], { head: 'filled' }) +
    edge([[140, 46], [146, 46], [146, 27], [152, 27]], { head: 'filled' }) +
    edge([[140, 62], [146, 62], [146, 83], [152, 83]], { head: 'filled' })
  ),
  "interaction-overview": () => svg(
    `<circle cx="20" cy="54" r="6" fill="var(--c-ink)"/>` +
    fam('blue', box(36, 36, 50, 36, { rows: 1 }) + box(144, 36, 52, 36, { rows: 1 }) + box(84, 82, 52, 20, { head: false, bar: true })) +
    fam('amber', `<polygon points="100,54 110,44 120,54 110,64" fill="var(--k-soft)" stroke="var(--k-border)" stroke-width="1.4" stroke-linejoin="round"/>`) +
    edge([[26, 54], [36, 54]], { head: 'filled' }) +
    edge([[86, 54], [100, 54]], { head: 'filled' }) +
    edge([[120, 54], [144, 54]], { head: 'filled' }) +
    edge([[110, 64], [110, 82]], { head: 'filled' })
  ),
  timing: () => svg(
    fam('blue', box(10, 14, 200, 24, { rx: 5, head: false })) +
    fam('teal', box(10, 46, 200, 24, { rx: 5, head: false })) +
    fam('green', box(10, 78, 200, 24, { rx: 5, head: false })) +
    edge([[10, 31], [60, 31], [60, 21], [130, 21], [130, 31], [210, 31]]) +
    edge([[10, 63], [90, 63], [90, 53], [180, 53], [180, 63], [210, 63]]) +
    edge([[10, 95], [40, 95], [40, 85], [110, 85], [110, 95], [210, 95]])
  ),
  "c4-context": () => svg(
    fam('slate', actor(28, 54)) +
    fam('blue', box(84, 20, 64, 56, { rows: 2 })) +
    fam('slate', box(168, 14, 42, 28, { rows: 1, dash: true }) + box(168, 66, 42, 28, { rows: 1, dash: true })) +
    edge([[36, 48], [84, 48]], { head: 'filled' }) +
    edge([[148, 38], [158, 38], [158, 28], [168, 28]], { head: 'filled' }) +
    edge([[148, 64], [158, 64], [158, 80], [168, 80]], { head: 'filled' })
  ),
  "c4-container": () => svg(
    fam('blue',
      `<rect x="10" y="8" width="200" height="94" rx="9" fill="var(--k-soft)" fill-opacity=".3" stroke="var(--k-border)" stroke-width="1.4" ${DASH}/>` +
      box(22, 22, 70, 34, { rows: 2 }) + box(126, 22, 70, 34, { rows: 2 })) +
    fam('green', cyl(136, 68, 50, 28)) +
    edge([[92, 38], [126, 38]], { head: 'filled' }) +
    edge([[161, 56], [161, 68]], { head: 'filled' })
  ),
  "c4-component": () => svg(
    fam('blue',
      `<rect x="10" y="8" width="200" height="94" rx="9" fill="none" stroke="var(--k-border)" stroke-width="1.4" ${DASH}/>` +
      box(22, 22, 68, 32, { rows: 1 }) + box(124, 22, 74, 32, { rows: 1 }) + box(70, 68, 80, 28, { head: false, bar: true })) +
    edge([[90, 38], [124, 38]], { head: 'filled' }) +
    edge([[56, 54], [56, 82], [70, 82]], { head: 'filled' }) +
    edge([[160, 54], [160, 82], [150, 82]], { head: 'filled' })
  ),
  "c4-code": () => svg(
    fam('blue', box(14, 14, 70, 38, { rows: 2 }) + box(72, 68, 76, 30, { rows: 1 })) +
    fam('teal', box(136, 14, 70, 38, { rows: 1 })) +
    edge([[84, 33], [136, 33]], { dash: true, head: 'hollow' }) +
    edge([[49, 52], [49, 83], [72, 83]], { head: 'open' }) +
    edge([[148, 83], [170, 83], [170, 52]], { head: 'open' })
  ),
  dag: () => svg(
    fam('green', box(12, 42, 46, 26, { rx: 13, head: false, bar: true }) + box(162, 42, 46, 26, { rx: 13, head: false, bar: true })) +
    fam('blue', box(80, 14, 58, 26, { rx: 6, head: false, bar: true }) + box(80, 70, 58, 26, { rx: 6, head: false, bar: true })) +
    edge([[58, 55], [68, 55], [68, 27], [80, 27]], { head: 'filled' }) +
    edge([[58, 55], [68, 55], [68, 83], [80, 83]], { head: 'filled' }) +
    edge([[138, 27], [150, 27], [150, 55], [162, 55]], { head: 'filled' }) +
    edge([[138, 83], [150, 83], [150, 55]])
  ),
  dfd: () => svg(
    fam('slate', box(12, 40, 48, 30, { head: false, bar: true })) +
    fam('blue',
      `<ellipse cx="112" cy="28" rx="34" ry="16" fill="var(--k-soft)" stroke="var(--k-border)" stroke-width="1.4"/>` +
      `<ellipse cx="112" cy="82" rx="34" ry="16" fill="var(--k-soft)" stroke="var(--k-border)" stroke-width="1.4"/>` +
      bar(98, 126, 28) + bar(98, 126, 82)) +
    fam('green', box(164, 46, 44, 28, { head: false, bar: true })) +
    edge([[60, 46], [70, 46], [70, 28], [78, 28]], { head: 'filled' }) +
    edge([[60, 64], [70, 64], [70, 82], [78, 82]], { head: 'filled' }) +
    edge([[146, 28], [156, 28], [156, 50], [164, 50]], { head: 'filled' }) +
    edge([[146, 82], [156, 82], [156, 66], [164, 66]], { head: 'filled' })
  ),
  graph: () => svg(
    fam('slate', `<circle cx="34" cy="54" r="13" fill="var(--k-soft)" stroke="var(--k-border)" stroke-width="1.4"/>`) +
    fam('blue', box(96, 16, 50, 26, { rx: 7, head: false, bar: true }) + box(164, 44, 44, 28, { rx: 7, head: false, bar: true })) +
    fam('green', box(96, 68, 50, 26, { rx: 7, head: false, bar: true })) +
    edge([[47, 54], [70, 54], [70, 29], [96, 29]], { head: 'filled' }) +
    edge([[34, 67], [34, 81], [96, 81]], { head: 'filled' }) +
    edge([[146, 29], [156, 29], [156, 58], [164, 58]], { head: 'filled' })
  ),
  "ai-architecture": () => svg(
    fam('slate', actor(26, 54)) +
    fam('blue', box(62, 20, 52, 32, { rx: 8 })) +
    fam('violet', box(148, 14, 58, 28, { rx: 6, head: false, bar: true })) +
    fam('teal', box(148, 62, 58, 28, { rx: 6, head: false, bar: true })) +
    fam('green', cyl(62, 68, 52, 30)) +
    edge([[34, 48], [48, 48], [48, 36], [62, 36]], { head: 'filled' }) +
    edge([[114, 36], [131, 36], [131, 28], [148, 28]], { head: 'filled' }) +
    edge([[114, 44], [131, 44], [131, 76], [148, 76]], { head: 'filled' }) +
    edge([[88, 52], [88, 68]], { head: 'filled' })
  ),
  "neural-architecture": () => svg(
    fam('green', [0, 1, 2].map((i) => `<rect x="8" y="${33 + i * 15}" width="22" height="12" rx="2" fill="var(--k-soft)" stroke="var(--k-border)" stroke-width="1.4"/>`).join("")) +
    fam('blue', sheetStack(46, 30, 26, 40)) +
    fam('teal', `<polygon points="96,34 122,44 122,64 96,74" fill="var(--k-soft)" stroke="var(--k-border)" stroke-width="1.4" stroke-linejoin="round"/>`) +
    fam('violet', box(138, 40, 36, 28, { rx: 7, head: false, bar: true })) +
    fam('slate', `<circle cx="198" cy="54" r="10" fill="var(--k-soft)" stroke="var(--k-border)" stroke-width="1.4"/><path d="M198 49V59M193 54H203" ${LINE}/>`) +
    edge([[30, 54], [46, 54]], { head: 'filled' }) +
    edge([[78, 54], [96, 54]], { head: 'filled' }) +
    edge([[122, 54], [138, 54]], { head: 'filled' }) +
    edge([[174, 54], [188, 54]], { head: 'filled' }) +
    edge([[87, 54], [87, 14], [198, 14], [198, 44]], { dash: true, head: 'filled' })
  ),
};

export function welcomeThumb(kind) {
  const fn = THUMBS[kind];
  return fn ? fn() : svg(fam('blue', box(60, 30, 100, 50, { rows: 2 })));
}
