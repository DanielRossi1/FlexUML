// Decorative mini previews for the 21 diagram kinds shown on the welcome
// screen. They are stylised thumbnails, not renderings of real documents.

const S = 'fill="var(--c-surface)" stroke="var(--c-border)" stroke-width="1.4"';
const ACC = 'fill="var(--c-accent-soft)" stroke="var(--c-accent)" stroke-width="1.3"';
const LINE = 'fill="none" stroke="var(--c-edge)" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"';

function svg(inner) {
  return `<svg viewBox="0 0 220 110" xmlns="http://www.w3.org/2000/svg" aria-hidden="true">${inner}</svg>`;
}

function box(x, y, w, h, lines = 2, rx = 5, accentHeader = true) {
  let out = `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${rx}" ${S}/>`;
  if (accentHeader) {
    out += `<path d="M${x} ${y + rx} Q${x} ${y} ${x + rx} ${y} H${x + w - rx} Q${x + w} ${y} ${x + w} ${y + rx} V${y + 10} H${x} Z" ${ACC} stroke="none"/>`;
  }
  for (let i = 0; i < lines; i++) {
    const ly = y + 19 + i * 7;
    if (ly < y + h - 4) out += `<line x1="${x + 6}" y1="${ly}" x2="${x + w - 6 - (i % 2 ? 8 : 0)}" y2="${ly}" stroke="var(--c-muted)" stroke-width="1.6" stroke-linecap="round" opacity=".55"/>`;
  }
  return out;
}

function actor(cx, cy) {
  return `<g fill="none" stroke="var(--c-actor)" stroke-width="1.7" stroke-linecap="round">
    <circle cx="${cx}" cy="${cy - 14}" r="5"/>
    <line x1="${cx}" y1="${cy - 9}" x2="${cx}" y2="${cy + 5}"/>
    <line x1="${cx - 9}" y1="${cy - 4}" x2="${cx + 9}" y2="${cy - 4}"/>
    <line x1="${cx}" y1="${cy + 5}" x2="${cx - 7}" y2="${cy + 15}"/>
    <line x1="${cx}" y1="${cy + 5}" x2="${cx + 7}" y2="${cy + 15}"/>
  </g>`;
}

const THUMBS = {
  class: () => svg(`
    ${box(14, 12, 58, 36, 1)}
    ${box(88, 44, 58, 36, 1)}
    ${box(150, 12, 56, 36, 1)}
    <path d="M72 30 H150" ${LINE}/>
    <path d="M43 48 V72 H117 V80" ${LINE}/>
    <path d="M146 62 H178 V48" ${LINE}/>
    <path d="M140 26 l6 -4 l6 4" ${LINE}/>
  `),
  object: () => svg(`
    ${box(18, 20, 66, 38, 1).replace('stroke-width="1.4"', 'stroke-width="1.4"')}
    <line x1="32" y1="34" x2="70" y2="34" stroke="var(--c-ink)" stroke-width="1.8"/>
    ${box(128, 14, 72, 34, 1)}
    <line x1="142" y1="28" x2="186" y2="28" stroke="var(--c-ink)" stroke-width="1.8"/>
    ${box(128, 62, 72, 34, 1)}
    <line x1="142" y1="76" x2="186" y2="76" stroke="var(--c-ink)" stroke-width="1.8"/>
    <path d="M84 40 H128" ${LINE}/>
    <path d="M84 40 C104 40 104 78 128 78" ${LINE}/>
    <circle cx="84" cy="40" r="2" fill="var(--c-accent)"/>
  `),
  component: () => svg(`
    <rect x="20" y="22" width="74" height="44" rx="7" ${S}/>
    <rect x="68" y="28" width="9" height="14" rx="1.5" fill="var(--c-accent-soft)" stroke="var(--c-accent)" stroke-width="1.2"/>
    <rect x="64" y="32" width="8" height="4" fill="var(--c-accent-soft)" stroke="var(--c-accent)" stroke-width="1.1"/>
    <rect x="64" y="38" width="8" height="4" fill="var(--c-accent-soft)" stroke="var(--c-accent)" stroke-width="1.1"/>
    <line x1="32" y1="40" x2="58" y2="40" stroke="var(--c-muted)" stroke-width="1.8" stroke-linecap="round" opacity=".55"/>
    <rect x="130" y="22" width="74" height="44" rx="7" ${S}/>
    <rect x="178" y="28" width="9" height="14" rx="1.5" fill="var(--c-accent-soft)" stroke="var(--c-accent)" stroke-width="1.2"/>
    <circle cx="105" cy="40" r="7" fill="var(--c-surface)" stroke="var(--c-accent)" stroke-width="1.6"/>
    <path d="M94 44 V74 H165 V66" ${LINE}/>
    <path d="M105 33 V22 H130" ${LINE}/>
    ${box(150, 78, 54, 22, 0, 4)}
  `),
  composite: () => svg(`
    <rect x="16" y="14" width="104" height="80" rx="9" fill="var(--c-accent-soft)" fill-opacity=".45" stroke="var(--c-accent)" stroke-width="1.4"/>
    <rect x="28" y="26" width="46" height="10" rx="4" fill="var(--c-accent)" opacity=".55"/>
    <rect x="108" y="30" width="10" height="10" rx="2" fill="var(--c-surface)" stroke="var(--c-accent)" stroke-width="1.5"/>
    ${box(140, 10, 64, 32, 1)}
    ${box(140, 64, 64, 32, 1)}
    <path d="M118 35 H140" ${LINE}/>
    <path d="M113 35 C126 35 126 80 140 80" ${LINE}/>
    <circle cx="118" cy="35" r="2.2" fill="var(--c-accent)"/>
    <circle cx="118" cy="80" r="2.2" fill="var(--c-accent)"/>
  `),
  package: () => svg(`
    <path d="M22 24 V16 Q22 12 26 12 H52 L58 18 H84 Q88 18 88 22 V24 Z" fill="var(--c-accent)" opacity=".35"/>
    <rect x="22" y="24" width="66" height="68" rx="5" ${S} fill="var(--c-accent-soft)"/>
    <rect x="96" y="10" width="60" height="40" rx="5" ${S}/>
    <rect x="96" y="60" width="60" height="38" rx="5" ${S}/>
    <rect x="168" y="34" width="42" height="42" rx="5" ${S}/>
    <path d="M88 46 H96" ${LINE}/>
    <path d="M156 30 H174 V34" ${LINE}/>
    <path d="M156 78 H190 V76" ${LINE}/>
  `),
  deployment: () => svg(`
    <path d="M24 30 L34 20 H104 L94 30 Z" fill="var(--c-accent-soft)" stroke="var(--c-border)" stroke-width="1.3"/>
    <path d="M94 30 L104 20 V64 L94 74 Z" fill="var(--c-accent-soft)" stroke="var(--c-border)" stroke-width="1.3"/>
    <rect x="24" y="30" width="70" height="44" rx="2" ${S}/>
    <path d="M138 42 L148 32 H206 L196 42 Z" fill="var(--c-accent-soft)" stroke="var(--c-border)" stroke-width="1.3"/>
    <rect x="138" y="42" width="58" height="44" rx="2" ${S}/>
    <path d="M94 54 H138" ${LINE}/>
    <path d="M188 64 H182 V82 H64 V74" ${LINE} stroke-dasharray="4 3"/>
    <circle cx="64" cy="74" r="2.2" fill="var(--c-accent)"/>
  `),
  profile: () => svg(`
    ${box(16, 20, 72, 56, 2)}
    <text x="52" y="66" text-anchor="middle" font-size="7" font-weight="700" fill="var(--c-accent)">«stereotype»</text>
    ${box(134, 14, 70, 46, 1)}
    ${box(134, 66, 70, 32, 1)}
    <path d="M88 48 H112 V38 H134" ${LINE}/>
    <path d="M128 34 l6 4 l-6 4" ${LINE}/>
    <path d="M88 62 H110 V82 H134" ${LINE} stroke-dasharray="4 3"/>
    <path d="M128 78 l6 4 l-6 4" ${LINE}/>
  `),
  usecase: () => svg(`
    <rect x="74" y="12" width="130" height="86" rx="8" fill="var(--c-accent)" fill-opacity=".05" stroke="var(--c-accent)" stroke-opacity=".5" stroke-width="1.3"/>
    ${actor(34, 48)}
    <ellipse cx="124" cy="36" rx="34" ry="14" fill="var(--c-surface)" stroke="var(--c-accent)" stroke-width="1.4"/>
    <ellipse cx="166" cy="74" rx="32" ry="13" fill="var(--c-surface)" stroke="var(--c-accent)" stroke-width="1.4"/>
    <path d="M42 44 H88" ${LINE}/>
    <path d="M46 54 C60 66 112 78 134 74" ${LINE}/>
    <path d="M146 50 L156 62" ${LINE} stroke-dasharray="4 3"/>
    <path d="M150 58 l4 6 l6 -4" ${LINE}/>
  `),
  activity: () => svg(`
    <circle cx="36" cy="30" r="7" fill="var(--c-ink)"/>
    <rect x="66" y="16" width="54" height="26" rx="10" ${S}/>
    <path d="M43 30 H66" ${LINE}/>
    <path d="M120 29 H140" ${LINE}/>
    <path d="M156 18 L174 30 L156 42 L138 30 Z" fill="var(--c-surface)" stroke="var(--c-accent)" stroke-width="1.4"/>
    <rect x="178" y="8" width="36" height="20" rx="8" ${S}/>
    <rect x="178" y="58" width="36" height="20" rx="8" ${S}/>
    <path d="M174 26 L184 18" ${LINE}/>
    <path d="M174 34 L184 68" ${LINE}/>
    <circle cx="162" cy="88" r="8" fill="var(--c-surface)" stroke="var(--c-ink)" stroke-width="1.6"/>
    <circle cx="162" cy="88" r="3.6" fill="var(--c-ink)"/>
    <path d="M194 78 V84 H168" ${LINE}/>
  `),
  state: () => svg(`
    <circle cx="24" cy="54" r="6" fill="var(--c-ink)"/>
    <rect x="48" y="38" width="54" height="32" rx="12" ${S}/>
    <rect x="118" y="38" width="52" height="32" rx="12" fill="var(--c-accent-soft)" stroke="var(--c-accent)" stroke-width="1.4"/>
    <line x1="130" y1="55" x2="158" y2="55" stroke="var(--c-accent)" stroke-width="1.6" stroke-linecap="round" opacity=".7"/>
    <path d="M30 54 H48" ${LINE}/>
    <path d="M102 54 H118" ${LINE}/>
    <path d="M170 48 H188 V28" ${LINE}/>
    <path d="M170 60 H186 V84" ${LINE}/>
    <circle cx="188" cy="20" r="8" fill="var(--c-surface)" stroke="var(--c-ink)" stroke-width="1.7"/>
    <circle cx="188" cy="20" r="3.6" fill="var(--c-ink)"/>
    <circle cx="186" cy="88" r="8" fill="var(--c-surface)" stroke="var(--c-ink)" stroke-width="1.7"/>
    <circle cx="186" cy="88" r="3.6" fill="var(--c-ink)"/>
  `),
  sequence: () => svg(`
    <rect x="16" y="12" width="46" height="20" rx="5" ${S}/>
    <rect x="86" y="12" width="46" height="20" rx="5" ${S}/>
    <rect x="156" y="12" width="46" height="20" rx="5" ${S}/>
    <line x1="39" y1="32" x2="39" y2="102" stroke="var(--c-border)" stroke-width="1.4" stroke-dasharray="4 3"/>
    <line x1="109" y1="32" x2="109" y2="102" stroke="var(--c-border)" stroke-width="1.4" stroke-dasharray="4 3"/>
    <line x1="179" y1="32" x2="179" y2="102" stroke="var(--c-border)" stroke-width="1.4" stroke-dasharray="4 3"/>
    <line x1="39" y1="48" x2="109" y2="48" stroke="var(--c-edge)" stroke-width="1.5"/>
    <path d="M102 44 l7 4 l-7 4" ${LINE}/>
    <line x1="109" y1="64" x2="179" y2="64" stroke="var(--c-edge)" stroke-width="1.5"/>
    <path d="M172 60 l7 4 l-7 4" ${LINE}/>
    <line x1="179" y1="82" x2="109" y2="82" stroke="var(--c-accent)" stroke-width="1.5" stroke-dasharray="4 3"/>
    <path d="M116 78 l-7 4 l7 4" fill="none" stroke="var(--c-accent)" stroke-width="1.5"/>
    <rect x="92" y="42" width="5" height="34" rx="1.5" fill="var(--c-accent-soft)" stroke="var(--c-accent)" stroke-width="1"/>
    <rect x="162" y="58" width="5" height="30" rx="1.5" fill="var(--c-accent-soft)" stroke="var(--c-accent)" stroke-width="1"/>
  `),
  communication: () => svg(`
    ${box(84, 38, 62, 34, 1)}
    ${box(18, 10, 48, 26, 0)}
    ${box(156, 12, 50, 26, 0)}
    ${box(156, 74, 50, 26, 0)}
    <path d="M66 26 L84 46" ${LINE}/>
    <path d="M146 52 L160 32" ${LINE}/>
    <path d="M146 60 L160 84" ${LINE}/>
    <text x="64" y="32" font-size="7" font-weight="700" fill="var(--c-accent)">1</text>
    <text x="152" y="36" font-size="7" font-weight="700" fill="var(--c-accent)">2</text>
    <text x="150" y="76" font-size="7" font-weight="700" fill="var(--c-accent)">3</text>
  `),
  "interaction-overview": () => svg(`
    <circle cx="22" cy="54" r="6.5" fill="var(--c-ink)"/>
    <rect x="42" y="36" width="50" height="36" rx="5" ${S}/>
    <path d="M42 49 H58 V36" fill="none" stroke="var(--c-accent)" stroke-width="1.1"/>
    <rect x="108" y="36" width="50" height="36" rx="5" ${S}/>
    <path d="M108 49 H124 V36" fill="none" stroke="var(--c-accent)" stroke-width="1.1"/>
    <path d="M178 30 L194 46 L178 62 L162 46 Z" fill="var(--c-surface)" stroke="var(--c-accent)" stroke-width="1.4"/>
    <path d="M28 54 H42" ${LINE}/>
    <path d="M92 54 H108" ${LINE}/>
    <path d="M158 46 H150" ${LINE}/>
    <path d="M194 46 H208 V18 H92 V36" ${LINE}/>
    <path d="M194 46 H208 V88 H92 V72" ${LINE}/>
    <circle cx="92" cy="88" r="5" fill="var(--c-surface)" stroke="var(--c-ink)" stroke-width="1.5"/>
  `),
  timing: () => svg(`
    <rect x="12" y="16" width="196" height="20" rx="6" fill="var(--c-accent-soft)" stroke="var(--c-border)" stroke-width="1"/>
    <rect x="18" y="19" width="30" height="14" rx="4" fill="var(--c-surface)" stroke="var(--c-border)" stroke-width="1"/>
    <rect x="58" y="20" width="40" height="12" rx="4" fill="#94a3b8"/>
    <rect x="98" y="20" width="54" height="12" rx="4" fill="var(--c-accent)"/>
    <rect x="152" y="20" width="44" height="12" rx="4" fill="#10b981"/>
    <rect x="12" y="45" width="196" height="20" rx="6" fill="var(--c-accent-soft)" stroke="var(--c-border)" stroke-width="1"/>
    <rect x="18" y="48" width="30" height="14" rx="4" fill="var(--c-surface)" stroke="var(--c-border)" stroke-width="1"/>
    <rect x="58" y="49" width="66" height="12" rx="4" fill="#94a3b8"/>
    <rect x="124" y="49" width="44" height="12" rx="4" fill="#f59e0b"/>
    <rect x="168" y="49" width="28" height="12" rx="4" fill="#94a3b8"/>
    <rect x="12" y="74" width="196" height="20" rx="6" fill="var(--c-accent-soft)" stroke="var(--c-border)" stroke-width="1"/>
    <rect x="18" y="77" width="30" height="14" rx="4" fill="var(--c-surface)" stroke="var(--c-border)" stroke-width="1"/>
    <rect x="58" y="78" width="58" height="12" rx="4" fill="#94a3b8"/>
    <rect x="116" y="78" width="42" height="12" rx="4" fill="#ec4899"/>
    <rect x="158" y="78" width="38" height="12" rx="4" fill="#94a3b8"/>
  `),
  "c4-context": () => svg(`
    ${actor(30, 46)}
    <path d="M42 46 H76" ${LINE}/>
    ${box(80, 20, 66, 52, 2)}
    <rect x="132" y="12" width="76" height="32" rx="5" ${S} stroke-dasharray="4 3"/>
    <rect x="132" y="66" width="76" height="32" rx="5" ${S} stroke-dasharray="4 3"/>
    <path d="M146 46 V28 H132" ${LINE}/>
    <path d="M146 60 V82 H132" ${LINE}/>
    <path d="M125 26 l7 2 l-7 2" fill="none" stroke="var(--c-edge)" stroke-width="1.4"/>
    <path d="M125 80 l7 2 l-7 2" fill="none" stroke="var(--c-edge)" stroke-width="1.4"/>
  `),
  "c4-container": () => svg(`
    <rect x="10" y="8" width="200" height="94" rx="9" fill="var(--c-accent-soft)" fill-opacity=".3" stroke="var(--c-accent)" stroke-width="1.3" stroke-dasharray="6 4"/>
    <text x="18" y="22" font-size="7" font-weight="700" fill="var(--c-accent)">Software system</text>
    ${box(22, 30, 64, 40, 2)}
    ${box(104, 30, 64, 40, 2)}
    <path d="M86 50 H104" ${LINE}/>
    <path d="M97 46 l7 4 l-7 4" ${LINE}/>
    <path d="M54 70 V84 H64" ${LINE}/>
    <rect x="152" y="66" width="44" height="30" rx="16" ${S}/>
    <path d="M136 50 H152" ${LINE}/>
  `),
  "c4-component": () => svg(`
    <rect x="10" y="8" width="200" height="94" rx="9" fill="none" stroke="var(--c-accent)" stroke-width="1.3" stroke-dasharray="6 4"/>
    ${box(20, 22, 70, 32, 1)}
    ${box(120, 22, 80, 32, 1)}
    <rect x="62" y="66" width="96" height="26" rx="5" ${ACC}/>
    <line x1="72" y1="78" x2="148" y2="78" stroke="var(--c-muted)" stroke-width="1.6" stroke-linecap="round" opacity=".55"/>
    <path d="M90 54 V66" ${LINE}/>
    <path d="M86 58 l4 -7 l4 7" ${LINE}/>
    <path d="M120 38 H90" ${LINE}/>
    <path d="M97 34 l-7 4 l7 4" ${LINE}/>
    <path d="M160 54 V66" ${LINE} stroke-dasharray="4 3"/>
  `),
  "c4-code": () => svg(`
    ${box(14, 12, 76, 42, 2)}
    ${box(130, 12, 76, 42, 2)}
    <text x="152" y="34" text-anchor="middle" font-size="6.5" font-weight="700" fill="var(--c-accent)">«interface»</text>
    ${box(72, 70, 76, 32, 2)}
    <path d="M90 54 V70" ${LINE}/>
    <path d="M86 60 l4 -7 l4 7" ${LINE}/>
    <path d="M130 34 H90" ${LINE} stroke-dasharray="4 3"/>
    <path d="M97 30 l-7 4 l7 4" ${LINE}/>
    <path d="M148 54 V70 H148" ${LINE}/>
  `),
  dag: () => svg(`
    <rect x="12" y="42" width="48" height="24" rx="12" ${S}/>
    <rect x="80" y="14" width="58" height="26" rx="6" ${ACC}/>
    <rect x="80" y="70" width="58" height="26" rx="6" ${ACC}/>
    <rect x="164" y="42" width="44" height="24" rx="12" ${S}/>
    <line x1="88" y1="27" x2="130" y2="27" stroke="var(--c-muted)" stroke-width="1.6" stroke-linecap="round" opacity=".55"/>
    <line x1="88" y1="83" x2="130" y2="83" stroke="var(--c-muted)" stroke-width="1.6" stroke-linecap="round" opacity=".55"/>
    <path d="M60 54 H80" ${LINE}/>
    <path d="M60 52 C70 52 70 27 80 27" ${LINE}/>
    <path d="M60 56 C70 56 70 83 80 83" ${LINE}/>
    <path d="M138 27 C150 27 150 50 164 52" ${LINE}/>
    <path d="M138 83 C150 83 150 60 164 58" ${LINE}/>
    <path d="M157 48 l7 4 l-7 4" ${LINE}/>
    <circle cx="36" cy="54" r="2.2" fill="var(--c-accent)"/>
    <circle cx="186" cy="54" r="2.2" fill="var(--c-accent)"/>
  `),
  dfd: () => svg(`
    <rect x="12" y="40" width="48" height="30" rx="2" ${S}/>
    <ellipse cx="112" cy="28" rx="34" ry="16" fill="var(--c-accent-soft)" stroke="var(--c-accent)" stroke-width="1.4"/>
    <ellipse cx="112" cy="82" rx="34" ry="16" fill="var(--c-accent-soft)" stroke="var(--c-accent)" stroke-width="1.4"/>
    <line x1="164" y1="52" x2="206" y2="52" stroke="var(--c-border)" stroke-width="1.4"/>
    <line x1="164" y1="72" x2="206" y2="72" stroke="var(--c-border)" stroke-width="1.4"/>
    <line x1="170" y1="52" x2="170" y2="72" stroke="var(--c-border)" stroke-width="1.4"/>
    <path d="M60 46 H78 V28 H78" ${LINE}/>
    <path d="M60 64 H78 V82 H78" ${LINE}/>
    <path d="M146 28 H158 V46 H164" ${LINE}/>
    <path d="M146 82 H158 V58 H164" ${LINE}/>
    <path d="M70 22 l7 4 l-7 4" fill="none" stroke="var(--c-edge)" stroke-width="1.4"/>
    <path d="M70 80 l7 4 l-7 4" fill="none" stroke="var(--c-edge)" stroke-width="1.4"/>
  `),
  graph: () => svg(`
    <rect x="88" y="8" width="124" height="94" rx="10" fill="var(--c-accent-soft)" fill-opacity=".35" stroke="var(--c-accent)" stroke-width="1.3" stroke-dasharray="6 4"/>
    <circle cx="30" cy="36" r="13" ${S}/>
    <polygon points="30,70 42,77 42,91 30,98 18,91 18,77" ${ACC}/>
    <rect x="104" y="28" width="46" height="26" rx="7" ${S}/>
    <rect x="164" y="60" width="38" height="28" rx="4" ${ACC}/>
    <path d="M43 36 C60 36 74 40 104 40" ${LINE}/>
    <path d="M97 36 l7 4 l-7 4" ${LINE}/>
    <path d="M44 74 C62 74 110 70 164 72" ${LINE} stroke-dasharray="4 3"/>
    <path d="M30 49 V63" ${LINE}/>
    <circle cx="150" cy="41" r="2.2" fill="var(--c-accent)"/>
    <circle cx="184" cy="74" r="2.2" fill="var(--c-accent)"/>
  `),
};

export function welcomeThumb(kind) {
  const fn = THUMBS[kind];
  return fn ? fn() : svg(box(60, 30, 100, 50, 2));
}
