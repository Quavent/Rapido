// SPDX-License-Identifier: MPL-2.0
'use strict';
/** Rust motoru ve .frx dönüştürücüsü. Her şey bu sayfanın içinde çalışır, hiçbir veri gönderilmez. */
const Engine = (() => {
  const STYLES = ['Regular', 'Bold', 'Italic', 'BoldItalic'];
  // Aynı harf genişliklerine sahip açık lisanslı karşılıklar.
  const TWINS = { 'Times New Roman': 'Tinos', 'Courier New': 'Cousine' };
  // Derleme, betik adresine ?v=... ekler; motor dosyası da aynı sürümle istenir.
  const version = document.currentScript?.src ? new URL(document.currentScript.src).search : '';
  let instance = null, loaded = new Set(), files = new Map();
  const userFonts = [];

  /** Tek dosyalık sürümde dosyalar sayfaya gömülüdür, sitede ayrı indirilir. */
  function file(path) {
    if (!files.has(path)) {
      const task = (async () => {
        const embedded = document.getElementById('file:' + path);
        if (embedded) return Uint8Array.from(atob(embedded.textContent.trim()), c => c.charCodeAt(0));
        const response = await fetch(path + (path.endsWith('.wasm') ? version : ''));
        if (!response.ok) throw new Error(say('{0} indirilemedi ({1}).', path, response.status));
        return new Uint8Array(await response.arrayBuffer());
      })();
      task.catch(() => files.delete(path));
      files.set(path, task);
    }
    return files.get(path);
  }

  async function start() {
    if (instance) return;
    const bytes = await file('quavent.wasm');
    if (instance) return;
    instance = (await WebAssembly.instantiate(bytes, {})).instance.exports;
    loaded = new Set();
    for (const font of userFonts) call('q_font', font);
  }

  function call(name, ...inputs) {
    const x = instance;
    try {
      const args = inputs.flatMap(bytes => {
        const ptr = x.q_alloc(bytes.length);
        new Uint8Array(x.memory.buffer, ptr, bytes.length).set(bytes);
        return [ptr, bytes.length];
      });
      const ptr = x[name](...args, language === 'tr' ? 1 : 0), head = new DataView(x.memory.buffer, ptr, 8);
      const json = head.getUint32(0, true), extra = head.getUint32(4, true);
      const result = JSON.parse(new TextDecoder().decode(new Uint8Array(x.memory.buffer, ptr + 8, json)));
      result.bytes = new Uint8Array(x.memory.buffer, ptr + 8 + json, extra).slice();
      x.q_free(ptr, 8 + json + extra);
      if (result.error) throw new Error(result.error);
      return result;
    } catch (e) {
      if (!(e instanceof WebAssembly.RuntimeError) && !(e instanceof RangeError)) throw e;
      instance = null; // çöken motor sonraki kullanımda baştan kurulur
      throw new Error(say('Motorda beklenmeyen hata oluştu.'));
    }
  }
  const localTime = () => { const d = new Date(); return new Date(d - d.getTimezoneOffset() * 60000).toISOString().slice(0, 19); };
  const utf8 = s => new TextEncoder().encode(s);

  /** Yalnızca raporda geçen yazı tiplerini yükler. */
  async function fonts(used) {
    await start();
    const wanted = new Set(['Arimo-Regular']);
    for (const f of used) wanted.add(`${TWINS[f.family] ?? 'Arimo'}-${STYLES[(f.bold ? 1 : 0) + (f.italic ? 2 : 0)]}`);
    await Promise.all([...wanted].map(async name => {
      const bytes = await file(`fonts/${name}.ttf`);
      if (loaded.has(name)) return;
      call('q_font', bytes);
      loaded.add(name);
      const [family, style] = name.split('-');
      const face = new FontFace(family, bytes, { weight: style.includes('Bold') ? '700' : '400', style: style.includes('Italic') ? 'italic' : 'normal' });
      document.fonts.add(await face.load());
    }));
  }

  return {
    fonts,
    async addFont(bytes) { await start(); call('q_font', bytes); userFonts.push(bytes); },
    async render(report, data, used) { await fonts(used); const r = call('q_render', utf8(report), utf8(data), utf8(localTime())); return { pdf: r.bytes, warnings: r.warnings }; },
    async importFrx(bytes, name) { await start(); return call('q_import', bytes, utf8(name)); },
  };
})();
