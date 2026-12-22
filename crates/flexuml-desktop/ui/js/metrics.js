// Advance widths of the bundled Inter fonts in font units (2048 per em).
// Same tables as flexuml-domain/src/text/widths.rs.

export const RANGES = [[0x0020, 0x007E], [0x00A0, 0x017F], [0x0370, 0x03FF], [0x0400, 0x045F], [0x2010, 0x2027], [0x2190, 0x2199]];
export const REGULAR = [
    546, 623, 1013, 1308, 1323, 2034, 1338, 641, 755, 755, 1066, 1367,
    621, 947, 621, 757, 1322, 850, 1262, 1284, 1344, 1235, 1290, 1170,
    1289, 1290, 621, 646, 1367, 1367, 1367, 1080, 2012, 1452, 1345, 1502,
    1478, 1235, 1207, 1531, 1525, 558, 1178, 1408, 1158, 1869, 1549, 1570,
    1314, 1574, 1327, 1323, 1337, 1516, 1452, 2054, 1435, 1426, 1312, 755,
    757, 755, 976, 948, 690, 1163, 1266, 1182, 1266, 1203, 777, 1269,
    1232, 516, 516, 1145, 516, 1819, 1232, 1237, 1266, 1266, 792, 1103,
    697, 1232, 1177, 1698, 1141, 1178, 1145, 902, 708, 902, 1367, 546,
    623, 1182, 1270, 1509, 1140, 600, 1164, 1232, 1872, 936, 1246, 1367,
    0, 1361, 952, 936, 1367, 917, 931, 690, 1229, 1231, 621, 615,
    643, 993, 1246, 1673, 1758, 1832, 1080, 1452, 1452, 1452, 1452, 1452,
    1452, 2055, 1502, 1235, 1235, 1235, 1235, 558, 558, 558, 558, 1522,
    1549, 1570, 1570, 1570, 1570, 1570, 1367, 1570, 1516, 1516, 1516, 1516,
    1426, 1325, 1290, 1163, 1163, 1163, 1163, 1163, 1163, 1874, 1182, 1203,
    1203, 1203, 1203, 516, 516, 516, 516, 1204, 1232, 1237, 1237, 1237,
    1237, 1237, 1367, 1237, 1232, 1232, 1232, 1232, 1178, 1266, 1178, 1452,
    1163, 1452, 1163, 1452, 1163, 1502, 1182, 1502, 1182, 1502, 1182, 1502,
    1182, 1478, 1484, 1522, 1266, 1235, 1203, 1235, 1203, 1235, 1203, 1235,
    1203, 1235, 1203, 1531, 1269, 1531, 1269, 1531, 1269, 1531, 1269, 1525,
    1232, 1611, 1232, 558, 516, 558, 516, 558, 516, 558, 516, 558,
    516, 1736, 1032, 1178, 516, 1408, 1145, 1118, 1158, 516, 1158, 516,
    1158, 734, 1162, 797, 1225, 516, 1549, 1232, 1549, 1232, 1549, 1232,
    0, 1549, 1232, 1570, 1237, 1570, 1237, 1570, 1237, 2067, 2039, 1327,
    792, 1327, 792, 1327, 792, 1323, 1103, 1323, 1103, 1323, 1103, 1323,
    1103, 1337, 697, 1337, 815, 1337, 697, 1516, 1232, 1516, 1232, 1516,
    1232, 1516, 1232, 1516, 1232, 1516, 1232, 2054, 1698, 1426, 1178, 1426,
    1312, 1145, 1312, 1145, 1312, 1145, 665, 0, 0, 0, 0, 563,
    567, 1549, 0, 0, 0, 567, 1182, 1182, 1182, 646, 1178, 0,
    0, 0, 0, 601, 1411, 1452, 621, 1551, 1840, 874, 0, 1805,
    0, 1855, 1820, 587, 1452, 1345, 1188, 1437, 1235, 1312, 1525, 1570,
    558, 1408, 1452, 1869, 1549, 1365, 1570, 1525, 1314, 0, 1414, 1337,
    1426, 1812, 1435, 1812, 1585, 558, 1426, 1380, 1114, 1232, 587, 1232,
    1380, 1229, 1177, 1210, 1114, 1060, 1232, 1276, 587, 1118, 1342, 1229,
    1221, 1144, 1237, 1262, 1266, 1178, 1296, 984, 1232, 1529, 1188, 1629,
    1668, 587, 1232, 1237, 1232, 1668, 1408, 1322, 1323, 1401, 1783, 1401,
    1447, 1753, 1118, 0, 0, 0, 0, 1218, 1095, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 1509, 1322, 1182, 516, 1570, 941, 941, 0, 0,
    1502, 1869, 0, 1266, 1502, 1502, 1502, 1235, 1235, 1735, 1188, 1502,
    1323, 558, 558, 1178, 2283, 2305, 1818, 1408, 1549, 1332, 1482, 1452,
    1324, 1345, 1188, 1711, 1235, 2040, 1284, 1549, 1549, 1408, 1533, 1869,
    1525, 1570, 1525, 1314, 1502, 1337, 1332, 1701, 1435, 1508, 1439, 1982,
    2021, 1681, 1832, 1339, 1502, 2097, 1327, 1163, 1227, 1165, 904, 1288,
    1203, 1696, 1029, 1232, 1232, 1138, 1198, 1606, 1228, 1237, 1221, 1266,
    1182, 984, 1178, 1468, 1141, 1263, 1199, 1710, 1749, 1342, 1556, 1165,
    1182, 1743, 1151, 1203, 1203, 1232, 904, 1182, 1103, 516, 516, 516,
    1906, 1855, 1232, 1138, 1232, 1178, 1221, 799, 799, 1327, 1024, 2048,
    2048, 1040, 943, 568, 568, 526, 568, 970, 964, 923, 964, 1069,
    1069, 1092, 1092, 621, 1243, 1864, 621, 1954, 1757, 1954, 1757, 2746,
    1724, 1593, 1593, 1593, 1593,
];
export const BOLD = [
    485, 692, 1130, 1329, 1341, 2080, 1376, 694, 772, 772, 1145, 1390,
    684, 958, 684, 795, 1381, 883, 1290, 1322, 1385, 1274, 1330, 1191,
    1333, 1330, 684, 702, 1390, 1390, 1390, 1146, 2081, 1529, 1355, 1515,
    1479, 1244, 1202, 1537, 1530, 575, 1197, 1473, 1158, 1908, 1561, 1578,
    1327, 1591, 1345, 1341, 1367, 1499, 1529, 2125, 1512, 1497, 1360, 772,
    795, 772, 997, 975, 748, 1189, 1291, 1205, 1291, 1220, 815, 1294,
    1275, 555, 555, 1188, 555, 1869, 1275, 1256, 1291, 1291, 834, 1147,
    750, 1275, 1228, 1741, 1188, 1233, 1173, 960, 761, 960, 1390, 485,
    692, 1205, 1308, 1560, 1168, 694, 1164, 1275, 1872, 950, 1352, 1390,
    0, 1356, 899, 941, 1390, 942, 966, 748, 1286, 1226, 684, 746,
    682, 1003, 1352, 1732, 1805, 1884, 1146, 1529, 1529, 1529, 1529, 1529,
    1529, 2094, 1515, 1244, 1244, 1244, 1244, 575, 575, 575, 575, 1556,
    1561, 1578, 1578, 1578, 1578, 1578, 1390, 1578, 1499, 1499, 1499, 1499,
    1497, 1370, 1346, 1189, 1189, 1189, 1189, 1189, 1189, 1864, 1205, 1220,
    1220, 1220, 1220, 555, 555, 555, 555, 1227, 1275, 1256, 1256, 1256,
    1256, 1256, 1390, 1256, 1275, 1275, 1275, 1275, 1233, 1291, 1233, 1529,
    1189, 1529, 1189, 1529, 1189, 1515, 1205, 1515, 1205, 1515, 1205, 1515,
    1205, 1479, 1545, 1556, 1291, 1244, 1220, 1244, 1220, 1244, 1220, 1244,
    1220, 1244, 1220, 1537, 1294, 1537, 1294, 1537, 1294, 1537, 1294, 1530,
    1275, 1653, 1275, 575, 555, 575, 555, 575, 555, 575, 555, 575,
    555, 1771, 1111, 1197, 555, 1473, 1188, 1201, 1158, 555, 1158, 555,
    1158, 809, 1183, 920, 1240, 555, 1561, 1275, 1561, 1275, 1561, 1275,
    0, 1561, 1275, 1578, 1256, 1578, 1256, 1578, 1256, 2084, 2023, 1345,
    834, 1345, 834, 1345, 834, 1341, 1147, 1341, 1147, 1341, 1147, 1341,
    1147, 1367, 750, 1367, 904, 1367, 750, 1499, 1275, 1499, 1275, 1499,
    1275, 1499, 1275, 1499, 1275, 1499, 1275, 2125, 1741, 1497, 1233, 1497,
    1360, 1173, 1360, 1173, 1360, 1173, 706, 0, 0, 0, 0, 598,
    600, 1561, 0, 0, 0, 602, 1205, 1205, 1205, 702, 1197, 0,
    0, 0, 0, 698, 1477, 1529, 684, 1628, 1914, 959, 0, 1885,
    0, 1967, 1894, 633, 1529, 1355, 1193, 1521, 1244, 1360, 1530, 1578,
    575, 1473, 1529, 1908, 1561, 1408, 1578, 1530, 1327, 0, 1420, 1367,
    1497, 1829, 1512, 1831, 1601, 575, 1497, 1421, 1142, 1275, 633, 1274,
    1421, 1248, 1228, 1239, 1142, 1094, 1275, 1284, 633, 1201, 1398, 1286,
    1259, 1143, 1256, 1309, 1291, 1203, 1333, 1045, 1274, 1635, 1233, 1700,
    1707, 633, 1274, 1256, 1274, 1707, 1473, 1371, 1368, 1452, 1888, 1452,
    1535, 1899, 1201, 0, 0, 0, 0, 1223, 1100, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 1560, 1371, 1205, 555, 1578, 980, 980, 0, 0,
    1515, 1908, 0, 1291, 1515, 1515, 1515, 1244, 1244, 1758, 1193, 1515,
    1341, 575, 575, 1197, 2289, 2307, 1832, 1473, 1561, 1422, 1489, 1529,
    1325, 1355, 1193, 1778, 1244, 2188, 1322, 1561, 1561, 1473, 1535, 1908,
    1530, 1578, 1530, 1327, 1515, 1367, 1422, 1711, 1512, 1571, 1449, 2025,
    2082, 1700, 1881, 1357, 1515, 2135, 1345, 1189, 1248, 1181, 927, 1353,
    1220, 1770, 1063, 1275, 1275, 1194, 1237, 1663, 1272, 1256, 1256, 1291,
    1205, 1045, 1233, 1591, 1188, 1343, 1231, 1761, 1818, 1389, 1652, 1208,
    1205, 1776, 1183, 1220, 1220, 1275, 927, 1205, 1147, 555, 555, 555,
    1933, 1893, 1275, 1194, 1275, 1233, 1256, 929, 929, 1324, 1024, 2048,
    2048, 1158, 975, 636, 636, 591, 636, 1106, 1089, 1044, 1089, 1194,
    1194, 971, 971, 684, 1368, 2052, 684, 1954, 1854, 1954, 1854, 2746,
    1757, 1603, 1603, 1603, 1603,
];

// ---------------------------------------------------------------------------
// Math text. Mirrors `text::rich`. `_{...}` and `^{...}` are sub and
// superscripts, `\name` is a symbol. Each character inside a script becomes a
// private code point, so wrapping and measuring work character by character.
// These code points are never written to a file.
// ---------------------------------------------------------------------------

const SUB = 0xF0000;
const SUP = 0x100000;
const SCRIPT_SCALE = 0.7;
const SUB_SHIFT = 0.22;
const SUP_SHIFT = -0.36;

const SYMBOLS = {
  alpha: "α", beta: "β", gamma: "γ", delta: "δ", epsilon: "ε", varepsilon: "ε", zeta: "ζ", eta: "η",
  theta: "θ", vartheta: "ϑ", iota: "ι", kappa: "κ", lambda: "λ", mu: "μ", nu: "ν", xi: "ξ", omicron: "ο",
  pi: "π", varpi: "ϖ", rho: "ρ", varrho: "ϱ", sigma: "σ", varsigma: "ς", tau: "τ", upsilon: "υ",
  phi: "φ", varphi: "φ", chi: "χ", psi: "ψ", omega: "ω",
  Gamma: "Γ", Delta: "Δ", Theta: "Θ", Lambda: "Λ", Xi: "Ξ", Pi: "Π", Sigma: "Σ", Upsilon: "Υ", Phi: "Φ",
  Psi: "Ψ", Omega: "Ω",
  times: "×", cdot: "·", pm: "±", leq: "≤", geq: "≥", neq: "≠", approx: "≈", in: "∈", sum: "∑", prod: "∏",
  infty: "∞", nabla: "∇", partial: "∂", rightarrow: "→", leftarrow: "←", odot: "⊙", oplus: "⊕",
  otimes: "⊗", ell: "ℓ", sqrt: "√",
};

// A command counts only at the start or after one of these, so Windows paths
// stay as they are.
const OPENS_COMMAND = /^[\s0-9([{,=+\-*/|^_]$/u;

// The [symbol, length] of the command just after a backslash, or null.
function command(rest) {
  for (const [source, symbol] of [["mathbb{R}", "ℝ"], ["mathcal{L}", "ℒ"]]) {
    if (rest.startsWith(source)) return [symbol, source.length];
  }
  const name = /^\p{Alphabetic}*/u.exec(rest)[0];
  return Object.hasOwn(SYMBOLS, name) ? [SYMBOLS[name], name.length] : null;
}

function replaceCommands(text) {
  let out = "";
  let previous = null;
  let i = 0;
  while (i < text.length) {
    const ch = String.fromCodePoint(text.codePointAt(i));
    i += ch.length;
    if (ch === "\\" && (previous === null || OPENS_COMMAND.test(previous))) {
      const found = command(text.slice(i));
      if (found) {
        previous = text[i + found[1] - 1];
        out += found[0];
        i += found[1];
        continue;
      }
    }
    out += ch;
    previous = ch;
  }
  return out;
}

function scripted(text, base) {
  let out = "";
  for (const ch of text) {
    const code = ch.codePointAt(0);
    out += code < 0xFFFE ? String.fromCodePoint(base + code) : ch;
  }
  return out;
}

// The [text, end] of a script whose text starts at `start`, or null when it is
// empty or not closed on this line. A script inside it is written at the same
// height. Mirrors `rich::script_body`.
function scriptBody(text, start) {
  let body = "";
  const open = [true];
  for (let i = start; i < text.length; i += 1) {
    const ch = text[i];
    if (ch === "\n") return null;
    if (ch === "{") {
      const script = body.endsWith("_") || body.endsWith("^");
      body = script ? body.slice(0, -1) : body + ch;
      open.push(script);
    } else if (ch === "}") {
      if (!open.pop()) body += ch;
      if (!open.length) return body ? [body, i + 1] : null;
    } else {
      body += ch;
    }
  }
  return null;
}

// Commands become symbols and the characters of scripts private code points.
// A script inside a script keeps the height of the outer one, and an unclosed
// brace stays as written. Encoding twice changes nothing.
export function encode(value) {
  const text = String(value ?? "");
  if (!text.includes("\\") && !text.includes("_{") && !text.includes("^{")) return text;
  const source = replaceCommands(text);
  let out = "";
  for (let i = 0; i < source.length; i += 1) {
    const mark = source[i];
    const found = (mark === "_" || mark === "^") && source[i + 1] === "{" ? scriptBody(source, i + 2) : null;
    if (found) {
      out += scripted(found[0], mark === "_" ? SUB : SUP);
      i = found[1] - 1;
    } else {
      out += mark;
    }
  }
  return out;
}

// { code, script } of one encoded character: -1 sub, 1 super, 0 plain.
function decodeChar(code) {
  if (code >= SUP && code < SUP + 0xFFFE) return { code: code - SUP, script: 1 };
  if (code >= SUB && code < SUB + 0xFFFE) return { code: code - SUB, script: -1 };
  return { code, script: 0 };
}

// Runs of equal script level: [{ text, script }].
export function runs(value) {
  const out = [];
  for (const ch of encode(value)) {
    const { code, script } = decodeChar(ch.codePointAt(0));
    const last = out[out.length - 1];
    const plainChar = String.fromCodePoint(code);
    if (last && last.script === script) last.text += plainChar;
    else out.push({ text: plainChar, script });
  }
  return out;
}

function escapeXml(text) {
  return text.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;").replaceAll("'", "&#39;");
}

// Escaped content of an SVG <text> of font size `size`, scripts as <tspan>.
// With `close` the baseline is restored at the end, for text that goes on.
export function richContent(value, size, close = false) {
  const parts = runs(value);
  if (parts.every((part) => part.script === 0)) return escapeXml(parts.map((part) => part.text).join(""));
  const round = (v) => Math.round(v * 100) / 100;
  let shift = 0;
  const spans = parts.map(({ text, script }) => {
    const next = script < 0 ? SUB_SHIFT * size : script > 0 ? SUP_SHIFT * size : 0;
    const dy = round(next - shift);
    shift = next;
    if (!script && !dy) return escapeXml(text);
    const font = script ? ` font-size="${round(size * SCRIPT_SCALE)}"` : "";
    return `<tspan dy="${dy}"${font}>${escapeXml(text)}</tspan>`;
  }).join("");
  return close && shift ? `${spans}<tspan dy="${round(-shift)}">\u200b</tspan>` : spans;
}

// Width in em of a character the tables do not cover (another script, a
// symbol): wide for CJK and emoji, else a generous average.
function fallback(code) {
  if (code < 0x20 || (code >= 0x300 && code <= 0x36F) || (code >= 0x200B && code <= 0x200F)) return 0;
  const wide = (code >= 0x1100 && code <= 0x115F) || (code >= 0x2E80 && code <= 0xA4CF)
    || (code >= 0xAC00 && code <= 0xD7A3) || (code >= 0xF900 && code <= 0xFAFF)
    || (code >= 0xFE30 && code <= 0xFE4F) || (code >= 0xFF00 && code <= 0xFF60) || code >= 0x1F300;
  return wide ? 1.0 : 0.68;
}

function advance(point, table) {
  const { code, script } = decodeChar(point);
  if (script) return SCRIPT_SCALE * advance(code, table);
  let base = 0;
  for (const [lo, hi] of RANGES) {
    if (code >= lo && code <= hi) {
      const units = table[base + code - lo];
      return units ? units / 2048 : fallback(code);
    }
    base += hi - lo + 1;
  }
  return fallback(code);
}

// Mirrors `text::text_width` (bold: `text::text_width_bold`).
export function textWidth(text, size, bold = false) {
  const table = bold ? BOLD : REGULAR;
  let em = 0;
  for (const ch of encode(text)) em += advance(ch.codePointAt(0), table);
  return em * size;
}

// Cuts `text` to `maxWidth`, ending with "…". Mirrors `text::truncate_width`.
export function truncateWidth(text, maxWidth, size, bold = false) {
  const value = encode(text);
  if (textWidth(value, size, bold) <= maxWidth) return value;
  const chars = [...value];
  let used = textWidth("…", size, bold);
  let keep = 0;
  while (keep < chars.length) {
    used += textWidth(chars[keep], size, bold);
    if (used > maxWidth) break;
    keep += 1;
  }
  return `${chars.slice(0, Math.max(keep, 1)).join("")}…`;
}

// Splits one word that is wider than the line into pieces that fit.
function breakWord(word, maxWidth, size, bold) {
  const pieces = [];
  let piece = "";
  for (const ch of word) {
    if (piece && textWidth(piece + ch, size, bold) > maxWidth) {
      pieces.push(piece);
      piece = "";
    }
    piece += ch;
  }
  if (piece) pieces.push(piece);
  return pieces;
}

// Mirrors `text::wrap_lines` / `wrap_lines_bold`. With `split`, words wider
// than the line are broken instead of cut (note bodies).
export function wrapLines(text, maxWidth, size, maxLines, bold = false, split = false) {
  const raw = encode(text).trim();
  if (!raw) return [];
  const lines = [];
  for (const paragraph of raw.split("\n")) {
    let current = "";
    for (const word of paragraph.split(/\s+/).filter((item) => item !== "")) {
      const pieces = split ? breakWord(word, maxWidth, size, bold) : [word];
      for (const piece of pieces) {
        if (current === "") {
          current = piece;
        } else if (textWidth(`${current} ${piece}`, size, bold) <= maxWidth) {
          current += ` ${piece}`;
        } else {
          lines.push(current);
          current = piece;
        }
      }
    }
    if (current !== "") lines.push(current);
  }
  const cut = lines.length > maxLines;
  if (cut) lines.length = maxLines;
  return lines.map((line, index) => {
    if (cut && index === lines.length - 1) return truncateWidth(`${line}…`, maxWidth, size, bold);
    return truncateWidth(line, maxWidth, size, bold);
  });
}
