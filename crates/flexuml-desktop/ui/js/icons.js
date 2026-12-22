// Inline SVG icon set (stroke-based, 24x24 grid) — no external dependency.

const STROKE = 'fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"';

const ICONS = {
  folder: `<path ${STROKE} d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>`,
  save: `<path ${STROKE} d="M5 3h11l3 3v13a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z"/><path ${STROKE} d="M7 3v6h8V3"/><rect ${STROKE} x="7" y="13" width="10" height="8" rx="1"/>`,
  share: `<circle ${STROKE} cx="18" cy="5" r="3"/><circle ${STROKE} cx="6" cy="12" r="3"/><circle ${STROKE} cx="18" cy="19" r="3"/><path ${STROKE} d="m8.6 10.5 6.8-4M8.6 13.5l6.8 4"/>`,
  export: `<path ${STROKE} d="M12 3v12"/><path ${STROKE} d="m7 10 5 5 5-5"/><path ${STROKE} d="M4 19h16"/>`,
  undo: `<path ${STROKE} d="M9 14 4 9l5-5"/><path ${STROKE} d="M4 9h10.5a5.5 5.5 0 0 1 0 11H11"/>`,
  redo: `<path ${STROKE} d="m15 14 5-5-5-5"/><path ${STROKE} d="M20 9H9.5a5.5 5.5 0 0 0 0 11H13"/>`,
  sun: `<circle ${STROKE} cx="12" cy="12" r="4"/><path ${STROKE} d="M12 2v2M12 20v2M4.93 4.93l1.42 1.42M17.66 17.66l1.41 1.41M2 12h2M20 12h2M4.93 19.07l1.42-1.42M17.66 6.34l1.41-1.41"/>`,
  moon: `<path ${STROKE} d="M21 12.8A8.5 8.5 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8z"/>`,
  plus: `<path ${STROKE} d="M12 5v14M5 12h14"/>`,
  minus: `<path ${STROKE} d="M5 12h14"/>`,
  check: `<path ${STROKE} d="m4 12.5 5.5 5.5L20 6.5"/>`,
  refresh: `<path ${STROKE} d="M20 11a8 8 0 0 0-14.9-3.5L4 9"/><path ${STROKE} d="M4 4v5h5"/><path ${STROKE} d="M4 13a8 8 0 0 0 14.9 3.5L20 15"/><path ${STROKE} d="M20 20v-5h-5"/>`,
  copy: `<rect ${STROKE} x="9" y="9" width="12" height="12" rx="2"/><path ${STROKE} d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/>`,
  trash: `<path ${STROKE} d="M4 7h16M9 7V4h6v3M6 7l1 13a2 2 0 0 0 2 2h6a2 2 0 0 0 2-2l1-13"/><path ${STROKE} d="M10 11v6M14 11v6"/>`,
  sliders: `<path ${STROKE} d="M4 21v-7M4 10V3M12 21v-9M12 8V3M20 21v-5M20 12V3M1 14h6M9 8h6M17 16h6"/>`,
  close: `<path ${STROKE} d="M6 6l12 12M18 6 6 18"/>`,
  sparkles: `<path ${STROKE} d="m12 3 1.9 5.1L19 10l-5.1 1.9L12 17l-1.9-5.1L5 10l5.1-1.9z"/><path ${STROKE} d="m19 15 .8 2.2L22 18l-2.2.8L19 21l-.8-2.2L16 18l2.2-.8z"/>`,
  download: `<path ${STROKE} d="M12 3v12"/><path ${STROKE} d="m7 10 5 5 5-5"/><path ${STROKE} d="M4 19h16"/>`,
  upload: `<path ${STROKE} d="M12 21V9"/><path ${STROKE} d="m7 14 5-5 5 5"/><path ${STROKE} d="M4 4h16"/>`,
  file: `<path ${STROKE} d="M14 3H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9z"/><path ${STROKE} d="M14 3v6h6"/>`,
  code: `<path ${STROKE} d="m8 8-4 4 4 4M16 8l4 4-4 4M14 5l-4 14"/>`,
  link: `<path ${STROKE} d="M10 14a4 4 0 0 0 5.66 0l3-3a4 4 0 0 0-5.66-5.66l-1.5 1.5"/><path ${STROKE} d="M14 10a4 4 0 0 0-5.66 0l-3 3a4 4 0 0 0 5.66 5.66l1.5-1.5"/>`,
  layers: `<path ${STROKE} d="m12 3 9 5-9 5-9-5z"/><path ${STROKE} d="m3 13 9 5 9-5"/><path ${STROKE} d="m3 17 9 4 9-4"/>`,
  info: `<circle ${STROKE} cx="12" cy="12" r="9"/><path ${STROKE} d="M12 11v5M12 8h.01"/>`,
  alert: `<path ${STROKE} d="M12 3 2.5 20h19z"/><path ${STROKE} d="M12 10v4M12 17h.01"/>`,
  edit: `<path ${STROKE} d="M4 20h4L19 9l-4-4L4 16z"/><path ${STROKE} d="m13.5 6.5 4 4"/>`,
  mouse: `<rect ${STROKE} x="6" y="3" width="12" height="18" rx="6"/><path ${STROKE} d="M12 7v4"/>`,
  search: `<circle ${STROKE} cx="11" cy="11" r="7"/><path ${STROKE} d="m20 20-4-4"/>`,
  home: `<path ${STROKE} d="m3 11 9-8 9 8"/><path ${STROKE} d="M5 10v10h14V10"/>`,
  sidebar: `<rect ${STROKE} x="3" y="4" width="18" height="16" rx="2"/><path ${STROKE} d="M9 4v16"/>`,
  square: `<rect ${STROKE} x="4" y="4" width="16" height="16" rx="3"/>`,
  circle: `<circle ${STROKE} cx="12" cy="12" r="8"/>`,
  rows: `<rect ${STROKE} x="3" y="4" width="18" height="16" rx="2"/><path ${STROKE} d="M3 10h18M3 15h18"/>`,
  diamond: `<path ${STROKE} d="m12 3 9 9-9 9-9-9z"/>`,
  network: `<circle ${STROKE} cx="5" cy="6" r="2"/><circle ${STROKE} cx="5" cy="18" r="2"/><circle ${STROKE} cx="19" cy="12" r="2"/><circle ${STROKE} cx="12" cy="12" r="2"/><path ${STROKE} d="M6.7 7.2 10.3 10.8M6.7 16.8l3.6-3.6M14 12h3"/>`,
  arrow: `<path ${STROKE} d="M4 12h16"/><path ${STROKE} d="m14 6 6 6-6 6"/>`,
  hexagon: `<path ${STROKE} d="M12 2.5 20 7v10l-8 4.5L4 17V7z"/>`,
  diagram: `<rect ${STROKE} x="3" y="3" width="6" height="5" rx="1"/><rect ${STROKE} x="15" y="3" width="6" height="5" rx="1"/><rect ${STROKE} x="9" y="16" width="6" height="5" rx="1"/><path ${STROKE} d="M6 8v4h12V8M12 12v4"/>`,
  chat: `<path ${STROKE} d="M21 12a8 8 0 0 1-8 8H4l2-4a8 8 0 1 1 15-4z"/>`,
  waveform: `<path ${STROKE} d="M3 12h4l2-7 4 14 2-7h6"/>`,
  clock: `<circle ${STROKE} cx="12" cy="12" r="9"/><path ${STROKE} d="M12 7v5l3 2"/>`,
  branch: `<circle ${STROKE} cx="6" cy="5" r="2.5"/><circle ${STROKE} cx="6" cy="19" r="2.5"/><circle ${STROKE} cx="18" cy="9" r="2.5"/><path ${STROKE} d="M6 7.5v9M6 12c8 0 12-1 12-3"/>`,
  grid: `<rect ${STROKE} x="3" y="3" width="7" height="7" rx="1.5"/><rect ${STROKE} x="14" y="3" width="7" height="7" rx="1.5"/><rect ${STROKE} x="3" y="14" width="7" height="7" rx="1.5"/><rect ${STROKE} x="14" y="14" width="7" height="7" rx="1.5"/>`,
  filter: `<path ${STROKE} d="M3 5h18l-7 8v6l-4 2v-8z"/>`,
  bold: `<path ${STROKE} d="M7 4h6a4 4 0 0 1 0 8H7zM7 12h7a4 4 0 0 1 0 8H7z"/>`,
  frame: `<path ${STROKE} d="M8 3v18M16 3v18M3 8h18M3 16h18"/>`,
  eye: `<path ${STROKE} d="M2 12s3.6-7 10-7 10 7 10 7-3.6 7-10 7S2 12 2 12z"/><circle ${STROKE} cx="12" cy="12" r="3"/>`,
  lock: `<rect ${STROKE} x="5" y="11" width="14" height="10" rx="2"/><path ${STROKE} d="M8 11V7a4 4 0 0 1 8 0v4"/>`,
  unlock: `<rect ${STROKE} x="5" y="11" width="14" height="10" rx="2"/><path ${STROKE} d="M8 11V7a4 4 0 0 1 7.7-1.5"/>`,
  mcp: `<path ${STROKE} d="M9 2v4M15 2v4"/><path ${STROKE} d="M6 6h12v4a6 6 0 0 1-12 0z"/><path ${STROKE} d="M12 16v6"/>`,
  layout: `<rect ${STROKE} x="9" y="3" width="6" height="5" rx="1"/><rect ${STROKE} x="3" y="16" width="6" height="5" rx="1"/><rect ${STROKE} x="15" y="16" width="6" height="5" rx="1"/><path ${STROKE} d="M12 8v4M6 16v-4h12v4"/>`,
  route: `<circle ${STROKE} cx="5" cy="18" r="2"/><circle ${STROKE} cx="19" cy="6" r="2"/><path ${STROKE} d="M7 18h6a3 3 0 0 0 3-3V9a3 3 0 0 1 1-1.8"/>`,
  fit: `<path ${STROKE} d="M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5"/><rect ${STROKE} x="9" y="9" width="6" height="6" rx="1"/>`,
  waypoint: `<path ${STROKE} d="M4 18 10 8l10 6"/><circle ${STROKE} cx="10" cy="8" r="2.5"/>`,
  warning: `<path ${STROKE} d="M10.3 4.2 2.5 18a2 2 0 0 0 1.7 3h15.6a2 2 0 0 0 1.7-3L13.7 4.2a2 2 0 0 0-3.4 0z"/><path ${STROKE} d="M12 9v4M12 17h.01"/>`,
  "align-left": `<path ${STROKE} d="M4 3v18"/><rect ${STROKE} x="7" y="6" width="13" height="4" rx="1"/><rect ${STROKE} x="7" y="14" width="8" height="4" rx="1"/>`,
  "align-hcenter": `<path ${STROKE} d="M12 3v18"/><rect ${STROKE} x="5" y="6" width="14" height="4" rx="1"/><rect ${STROKE} x="8" y="14" width="8" height="4" rx="1"/>`,
  "align-right": `<path ${STROKE} d="M20 3v18"/><rect ${STROKE} x="4" y="6" width="13" height="4" rx="1"/><rect ${STROKE} x="9" y="14" width="8" height="4" rx="1"/>`,
  "align-top": `<path ${STROKE} d="M3 4h18"/><rect ${STROKE} x="6" y="7" width="4" height="13" rx="1"/><rect ${STROKE} x="14" y="7" width="4" height="8" rx="1"/>`,
  "align-vcenter": `<path ${STROKE} d="M3 12h18"/><rect ${STROKE} x="6" y="5" width="4" height="14" rx="1"/><rect ${STROKE} x="14" y="8" width="4" height="8" rx="1"/>`,
  "align-bottom": `<path ${STROKE} d="M3 20h18"/><rect ${STROKE} x="6" y="4" width="4" height="13" rx="1"/><rect ${STROKE} x="14" y="9" width="4" height="8" rx="1"/>`,
  "distribute-h": `<path ${STROKE} d="M4 4v16M20 4v16"/><rect ${STROKE} x="9" y="7" width="6" height="10" rx="1"/>`,
  "distribute-v": `<path ${STROKE} d="M4 4h16M4 20h16"/><rect ${STROKE} x="7" y="9" width="10" height="6" rx="1"/>`,
};

export function icon(name, size = 18, extra = "") {
  const body = ICONS[name] || ICONS.square;
  return `<svg class="icon ${extra}" width="${size}" height="${size}" viewBox="0 0 24 24" aria-hidden="true">${body}</svg>`;
}

export function logoMark(size = 30) {
  return `<svg class="logo-svg" width="${size}" height="${size}" viewBox="0 0 40 40" aria-hidden="true">
    <defs>
      <linearGradient id="lg-logo-${size}" x1="0" y1="0" x2="1" y2="1">
        <stop offset="0" stop-color="#4f46e5"/><stop offset="1" stop-color="#8b5cf6"/>
      </linearGradient>
    </defs>
    <rect x="1" y="1" width="38" height="38" rx="11" fill="url(#lg-logo-${size})"/>
    <path d="M20 7.5 30.8 13.7v12.6L20 32.5 9.2 26.3V13.7z" fill="none" stroke="#fff" stroke-opacity=".92" stroke-width="1.9" stroke-linejoin="round"/>
    <circle cx="20" cy="14.6" r="2.7" fill="#fff"/>
    <circle cx="14.6" cy="23.4" r="2.7" fill="#fff"/>
    <circle cx="25.4" cy="23.4" r="2.7" fill="#fff"/>
    <path d="M18.4 16.7 15.6 21.1M21.6 16.7l2.8 4.4M17.2 23.4h5.6" stroke="#fff" stroke-opacity=".85" stroke-width="1.7" stroke-linecap="round"/>
  </svg>`;
}

export function applyIcons(root = document) {
  root.querySelectorAll("[data-icon]").forEach((node) => {
    if (node.dataset.iconBound === "1") return;
    const name = node.getAttribute("data-icon");
    const size = Number(node.getAttribute("data-icon-size") || 17);
    const text = node.textContent.trim();
    node.innerHTML = icon(name, size) + (text ? `<span>${escapeHtml(text)}</span>` : "");
    node.dataset.iconBound = "1";
  });
  root.querySelectorAll("[data-logo]").forEach((node) => {
    if (node.dataset.logoBound === "1") return;
    const size = node.classList.contains("small") ? 26 : 34;
    node.innerHTML = logoMark(size);
    node.dataset.logoBound = "1";
  });
}

export function escapeHtml(value) {
  return String(value ?? "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");
}
