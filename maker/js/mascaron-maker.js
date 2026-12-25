/*!
 * The Mascaron maker: turn a portrait photo into an animated 3D face made of dots.
 *
 *   import { make } from 'mascaron-maker';
 *   const face = await make(photo, { eyes: 'blue' });   // a File, a URL, bytes, pixels or an <img>
 *   const player = new Player(await read(face.masc));   // with the player, 'mascaron'
 *
 * Runs in browsers and in Node, in a worker of its own. The photo never leaves the device.
 * Copyright 2026 The Mascaron authors. Apache License 2.0
 */

/** Why a photo can't be turned into a face, in words for whoever chose the photo. */
export class MakerError extends Error {
  constructor(text, canForce) { super(text); this.name = 'MakerError'; /** Whether the option `force` would make a face anyway. */ this.canForce = canForce; }
}

const NAMES = { name: 'name', face: 'face', eyes: 'eyes', nose: 'nose', dots: 'dots', keepHair: 'keep_hair', keepExpression: 'keep_expression', force: 'force' };

/** Turn a photo into a face. Takes a few seconds. The same photo always gives the same face. */
export async function make(photo, options = {}) {
  const lines = Object.entries(options).filter(([, v]) => v !== undefined && v !== null).map(([k, v]) => {
    if (!NAMES[k]) throw new TypeError(`There is no option "${k}". There are: ${Object.keys(NAMES).join(', ')}`);
    return `${NAMES[k]}=${v === true ? 1 : v === false ? 0 : String(v).replace(/[\r\n]+/g, ' ')}\n`;
  }).join('');
  const { data, width, height } = await open(photo), answer = await run(data, width, height, lines);
  const face = { masc: answer.masc, dots: 0, height: 0, changes: [], notes: [] }; let trouble, force = false;
  for (const line of answer.text.split('\n')) {
    const at = line.indexOf('='), key = line.slice(0, at), value = line.slice(at + 1);
    if (key === 'dots' || key === 'height') face[key] = +value;
    else if (key === 'change') face.changes.push(value);
    else if (key === 'note') face.notes.push(value);
    else if (key === 'trouble') trouble = value;
    else if (key === 'force') force = value === '1';
  }
  if (trouble !== undefined) throw new MakerError(trouble, force);
  return face;
}

/** The maker as it is: options go in and the report comes out as lines of name=value. The Dart package uses this. */
export const run = async (data, width, height, lines) => apart([await compiled(), data, width, height, lines]);

/** The maker itself, for a server or a bundler that puts the .wasm file elsewhere: call it once, before `make`. */
export function use(wasm) { waiting = Promise.resolve(wasm).then(w => w instanceof WebAssembly.Module ? w : compile(w)); return waiting.then(() => {}); }

let waiting;
const compiled = () => waiting ||= compile(new URL('./mascaron_maker.wasm', import.meta.url)).catch(e => { waiting = undefined; throw e; });
async function compile(wasm) {
  if (typeof wasm !== 'string' && !(wasm instanceof URL)) return WebAssembly.compile(await (wasm.arrayBuffer ? wasm.arrayBuffer() : wasm));
  return WebAssembly.compile(await fetched(wasm));
}

const node = typeof process === 'object' && !!process.versions?.node && typeof document === 'undefined';
async function fetched(url) {
  if (node && !/^(https?|data|blob):/.test(String(url))) return (await import(/* @vite-ignore */ /* webpackIgnore: true */ 'node:fs/promises')).readFile(url);
  const r = await fetch(url);
  if (!r.ok) throw new Error(`Can't load ${url} (${r.status})`);
  return r.arrayBuffer();
}

/** Bytes of a file (width and height 0), or pixels. */
async function open(photo) {
  if (typeof photo === 'string' || photo instanceof URL) photo = await fetched(photo);
  else if (typeof Blob !== 'undefined' && photo instanceof Blob) photo = await photo.arrayBuffer();
  if (photo instanceof ArrayBuffer || ArrayBuffer.isView(photo)) {
    const data = ArrayBuffer.isView(photo) ? new Uint8Array(photo.buffer, photo.byteOffset, photo.byteLength) : new Uint8Array(photo);
    // iPhones save HEIC. The maker can't read it, but Safari can
    if (String.fromCharCode(...data.subarray(4, 8)) === 'ftyp' && typeof createImageBitmap === 'function') {
      try { return pixels(await createImageBitmap(new Blob([data]))); } catch { /* the maker says what to do */ }
    }
    return { data, width: 0, height: 0 };
  }
  if (photo && photo.data && photo.width && photo.height) return { data: new Uint8Array(photo.data.buffer, photo.data.byteOffset, photo.data.byteLength), width: photo.width, height: photo.height };
  if (photo && typeof document !== 'undefined' && (photo.width || photo.videoWidth)) return pixels(photo);
  throw new TypeError('A photo is a File, a URL, the bytes of a JPEG, PNG or WebP file, ImageData, or an image on the page');
}
function pixels(image) {
  const width = image.naturalWidth || image.videoWidth || image.width, height = image.naturalHeight || image.videoHeight || image.height;
  const canvas = typeof OffscreenCanvas === 'function' ? new OffscreenCanvas(width, height) : Object.assign(document.createElement('canvas'), { width, height });
  const c = canvas.getContext('2d', { willReadFrequently: true });
  c.drawImage(image, 0, 0, width, height);
  return { data: new Uint8Array(c.getImageData(0, 0, width, height).data.buffer), width, height };
}

/** Does the work. It is sent to a worker as text, so it uses nothing from outside. */
async function work([module, photo, width, height, lines]) {
  const maker = (await WebAssembly.instantiate(module)).exports, options = new TextEncoder().encode(lines); let at;
  const put = bytes => { const at = maker.mascaron_room(bytes.length); new Uint8Array(maker.memory.buffer).set(bytes, at); return at; };
  try {
    const a = put(photo), b = put(options);
    at = maker.mascaron_make(a, photo.length, width, height, b, options.length) >>> 0;
  } catch { return { masc: new Uint8Array(), text: "trouble=The maker couldn't work with this photo, or ran out of memory.\nforce=0" }; }
  const view = new DataView(maker.memory.buffer), size = view.getUint32(at + 4, true), end = at + 12 + size;
  return { masc: new Uint8Array(maker.memory.buffer).slice(at + 12, end), text: new TextDecoder().decode(new Uint8Array(maker.memory.buffer, end, view.getUint32(at + 8, true))) };
}

/** Runs `work` in a worker, so that the page or the server goes on meanwhile. Pages that allow no such worker do it themselves. */
async function apart(input) {
  let worker, stop = () => {};
  try {
    if (node) {
      const { Worker } = await import(/* @vite-ignore */ /* webpackIgnore: true */ 'node:worker_threads');
      worker = new Worker(`const { parentPort: port, workerData } = require('node:worker_threads'); (${work})(workerData).then(r => port.postMessage(r));`, { eval: true, workerData: input });
      return await new Promise((done, fail) => { worker.once('message', done); worker.once('error', fail); });
    }
    const url = URL.createObjectURL(new Blob([`onmessage = e => (${work})(e.data).then(r => postMessage(r), e => postMessage(String(e)));`], { type: 'text/javascript' }));
    stop = () => URL.revokeObjectURL(url);
    worker = new Worker(url);
    const answer = await new Promise((done, fail) => { worker.onmessage = e => done(e.data); worker.onerror = fail; worker.postMessage(input); });
    if (typeof answer === 'string') throw new Error(answer);
    return answer;
  } catch (e) {
    if (node || e instanceof Error && !/Worker|Security|Content/i.test(`${e.name} ${e.message}`)) throw e;
    return work(input);
  } finally { worker?.terminate(); stop(); }
}
