// SPDX-License-Identifier: MPL-2.0
const TWINS = { 'Times New Roman': 'Tinos', 'Courier New': 'Cousine' };
const encoder = new TextEncoder(), decoder = new TextDecoder();
const userFonts = [];
let engine = null, starting = null, loaded = new Set();

const read = async url => {
  if (url.protocol === 'file:') return new Uint8Array(await (await import('node:fs/promises')).readFile(url));
  const response = await fetch(url);
  if (!response.ok) throw new Error(`Could not load ${url} (${response.status})`);
  return new Uint8Array(await response.arrayBuffer());
};

async function start() {
  if (engine) return;
  starting ??= (async () => {
    const bytes = await read(new URL('./quavent.wasm', import.meta.url));
    engine = (await WebAssembly.instantiate(bytes, {})).instance.exports;
    loaded = new Set();
    for (const font of userFonts) call('q_font', 'en', font);
  })().finally(() => { starting = null; });
  await starting;
}

/** language: 'en' or 'tr', for error and warning messages */
function call(name, language, ...inputs) {
  const x = engine;
  try {
    const args = inputs.flatMap(bytes => {
      const ptr = x.q_alloc(bytes.length);
      new Uint8Array(x.memory.buffer, ptr, bytes.length).set(bytes);
      return [ptr, bytes.length];
    });
    const ptr = x[name](...args, language === 'tr' ? 1 : 0), head = new DataView(x.memory.buffer, ptr, 8);
    const json = head.getUint32(0, true), extra = head.getUint32(4, true);
    const result = JSON.parse(decoder.decode(new Uint8Array(x.memory.buffer, ptr + 8, json)));
    result.bytes = new Uint8Array(x.memory.buffer, ptr + 8 + json, extra).slice();
    x.q_free(ptr, 8 + json + extra);
    if (result.error) throw new Error(result.error);
    return result;
  } catch (e) {
    if (!(e instanceof WebAssembly.RuntimeError) && !(e instanceof RangeError)) throw e;
    engine = null; // a crashed engine is set up again on the next call
    throw new Error('The report engine failed unexpectedly.', { cause: e });
  }
}

async function loadFonts(report) {
  const names = new Set(['Arimo-Regular']), walk = v => {
    if (!v || typeof v !== 'object') return;
    if (typeof v.family === 'string') names.add(`${TWINS[v.family] ?? 'Arimo'}-${v.bold ? v.italic ? 'BoldItalic' : 'Bold' : v.italic ? 'Italic' : 'Regular'}`);
    for (const child of Object.values(v)) walk(child);
  };
  walk(report.defaults); walk(report.pages);
  const missing = [...names].filter(n => !loaded.has(n));
  const fonts = await Promise.all(missing.map(n => read(new URL(`./fonts/${n}.ttf`, import.meta.url))));
  await start();
  missing.forEach((n, i) => { if (!loaded.has(n)) { call('q_font', 'en', fonts[i]); loaded.add(n); } });
}

const localTime = d => Number.isNaN(d.getTime()) ? null : new Date(d.getTime() - d.getTimezoneOffset() * 60000).toISOString().slice(0, 19);
function base64(bytes) {
  let text = '';
  for (let i = 0; i < bytes.length; i += 0x8000) text += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(text);
}
/** Dates keep their local time, binary data becomes base64. */
function plain(key, value) {
  const original = this[key];
  if (original instanceof Date) return localTime(original);
  if (original instanceof ArrayBuffer) return base64(new Uint8Array(original));
  if (ArrayBuffer.isView(original)) return base64(new Uint8Array(original.buffer, original.byteOffset, original.byteLength));
  if (typeof value === 'bigint') return value.toString();
  return value;
}

export class Report {
  #report; #data = {};
  warnings = [];
  language = 'en';

  constructor(report) {
    this.#report = typeof report === 'string' ? JSON.parse(report.replace(/^\uFEFF/, '')) : structuredClone(report);
    if (!this.#report || typeof this.#report !== 'object') throw new TypeError('A .qrpt report is a JSON object.');
  }

  static async load(path) {
    const { readFile } = await import('node:fs/promises');
    return new Report(await readFile(path, 'utf8'));
  }

  setData(name, rows) {
    this.#data[name] = Array.from(rows);
    return this;
  }

  async toPdf() {
    await start();
    await loadFonts(this.#report);
    const { bytes, warnings } = call('q_render', this.language, encoder.encode(JSON.stringify(this.#report)), encoder.encode(JSON.stringify(this.#data, plain)), encoder.encode(localTime(new Date())));
    this.warnings = warnings;
    return bytes;
  }

  async savePdf(path) {
    const pdf = await this.toPdf();
    await (await import('node:fs/promises')).writeFile(path, pdf);
  }
}

export async function addFont(ttf, { language = 'en' } = {}) {
  const bytes = ttf instanceof Uint8Array ? ttf : new Uint8Array(ttf);
  await start();
  call('q_font', language, bytes);
  userFonts.push(bytes);
}

export async function convertFrx(frx, name = 'report', { language = 'en' } = {}) {
  const bytes = typeof frx === 'string' ? encoder.encode(frx) : frx instanceof Uint8Array ? frx : new Uint8Array(frx);
  await start();
  const { report, issues } = call('q_import', language, bytes, encoder.encode(name));
  return { report: JSON.parse(report), issues };
}
