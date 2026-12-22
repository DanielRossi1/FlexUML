// Pictures embedded in a document: `diagram.images` maps an id to a base64 data
// URI and an element names one with its `image` prop. Picture data is not
// trusted. It is only ever used as the href of an image, after the check here.

export const MAX_PICTURE_BYTES = 4 * 1024 * 1024;
export const MAX_DOCUMENT_BYTES = 24 * 1024 * 1024;
export const MAX_PICTURE_SIDE = 2000;
export const PICTURE_ACCEPT = "image/png,image/jpeg,image/webp,image/gif,image/svg+xml";

const DATA_URI = /^data:(image\/(?:png|jpeg|webp|gif|svg\+xml));base64,([A-Za-z0-9+/]+={0,2})$/;
const checked = new Map();

// The type of a picture from its first bytes, or null.
function sniff(bytes) {
  if (bytes.startsWith("\x89PNG\r\n\x1a\n")) return "image/png";
  if (bytes.startsWith("\xff\xd8\xff")) return "image/jpeg";
  if (bytes.startsWith("GIF87a") || bytes.startsWith("GIF89a")) return "image/gif";
  if (bytes.startsWith("RIFF") && bytes.slice(8, 12) === "WEBP") return "image/webp";
  if (/^(?:\xef\xbb\xbf)?\s*<(?:\?xml|svg|!--|!DOCTYPE svg)/i.test(bytes)) return "image/svg+xml";
  return null;
}

export function pictureBytes(uri) {
  const base = String(uri).indexOf(",") + 1;
  const pad = uri.endsWith("==") ? 2 : uri.endsWith("=") ? 1 : 0;
  return Math.floor(((uri.length - base) * 3) / 4) - pad;
}

// True for a data URI of an accepted type whose content matches its type.
export function isPicture(uri) {
  if (typeof uri !== "string") return false;
  let ok = checked.get(uri);
  if (ok === undefined) {
    const match = DATA_URI.exec(uri);
    ok = false;
    if (match && pictureBytes(uri) <= MAX_PICTURE_BYTES) {
      try {
        ok = sniff(atob(match[2].slice(0, 400))) === match[1];
      } catch {
        ok = false;
      }
    }
    if (checked.size > 200) checked.clear();
    checked.set(uri, ok);
  }
  return ok;
}

// The picture of an element, or null when it has none that can be drawn.
export function pictureOf(el, diagram) {
  const id = el.props?.image;
  const images = diagram?.images;
  if (!id || !images || !Object.prototype.hasOwnProperty.call(images, id)) return null;
  return isPicture(images[id]) ? images[id] : null;
}

// The pictures that some element uses.
export function usedImages(diagram, elements = diagram.elements) {
  const out = {};
  for (const el of elements || []) {
    const id = el.props?.image;
    if (id && diagram.images && Object.prototype.hasOwnProperty.call(diagram.images, id)) out[id] = diagram.images[id];
  }
  return out;
}

// Adds a picture to the document and returns its id. The same picture is kept
// once. An id never changes its content.
export function addImage(diagram, uri) {
  diagram.images = diagram.images || {};
  const same = Object.keys(diagram.images).find((id) => diagram.images[id] === uri);
  if (same) return same;
  let n = 1;
  while (Object.prototype.hasOwnProperty.call(diagram.images, `img-${n}`)) n += 1;
  diagram.images[`img-${n}`] = uri;
  return `img-${n}`;
}

export function documentBytes(diagram, extra = "") {
  const all = Object.values(usedImages(diagram));
  if (extra && !all.includes(extra)) all.push(extra);
  return all.reduce((sum, uri) => sum + pictureBytes(uri), 0);
}

// The Markdown without its `images:` section, for the editor.
export function hidePictures(markdown) {
  return String(markdown ?? "").replace(/\nimages:\n(?:[ \t]+.*\n)+/, "\n");
}

function readAsDataUrl(blob) {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result));
    reader.onerror = () => reject(new Error("The file cannot be read"));
    reader.readAsDataURL(blob);
  });
}

function decode(uri) {
  return new Promise((resolve, reject) => {
    const image = new Image();
    image.onload = () => resolve(image);
    image.onerror = () => reject(new Error("The picture cannot be decoded"));
    image.src = uri;
  });
}

// Reads a picture file. Large raster pictures are scaled down.
// Returns { uri, width, height, scaled }.
export async function readPicture(file) {
  if (file.size > 40 * 1024 * 1024) throw new Error("The picture is too large");
  const head = String.fromCharCode(...new Uint8Array(await file.slice(0, 300).arrayBuffer()));
  const type = sniff(head);
  if (!type) throw new Error("Use a PNG, JPEG, WebP, GIF or SVG picture");
  let uri = await readAsDataUrl(new Blob([file], { type }));
  const image = await decode(uri);
  let width = image.naturalWidth || 200;
  let height = image.naturalHeight || 150;
  let scaled = false;
  if (type !== "image/svg+xml" && Math.max(width, height) > MAX_PICTURE_SIDE) {
    const factor = MAX_PICTURE_SIDE / Math.max(width, height);
    width = Math.max(1, Math.round(width * factor));
    height = Math.max(1, Math.round(height * factor));
    const canvas = document.createElement("canvas");
    canvas.width = width;
    canvas.height = height;
    canvas.getContext("2d").drawImage(image, 0, 0, width, height);
    // A GIF cannot be written back, its first frame becomes a PNG.
    uri = canvas.toDataURL(type === "image/gif" ? "image/png" : type, 0.9);
    scaled = true;
  }
  if (pictureBytes(uri) > MAX_PICTURE_BYTES) throw new Error("The picture is larger than 4 MB");
  if (!isPicture(uri)) throw new Error("This picture cannot be embedded");
  return { uri, width, height, scaled };
}

export function naturalSize(uri) {
  return decode(uri).then((image) => ({ width: image.naturalWidth || 200, height: image.naturalHeight || 150 }));
}
