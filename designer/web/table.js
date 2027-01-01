// SPDX-License-Identifier: MPL-2.0
'use strict';
/** Excel (.xlsx) ve CSV dosyalarını veri satırlarına çevirir. Dosya sayfadan dışarı çıkmaz. */
const Table = (() => {
  const LIMIT = 300e6, MAX_COLUMNS = 1000, MAX_ROWS = 200000;
  const fail = text => { throw new Error(text); };

  // ---- zip ve xlsx ----------------------------------------------------------

  async function unzip(bytes) {
    const v = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength), broken = 'Excel dosyası açılamadı; bozuk veya şifreli olabilir.';
    let end = bytes.length - 22;
    while (end >= 0 && v.getUint32(end, true) !== 0x06054b50) end--;
    if (end < 0) fail(broken);
    const files = new Map();
    let at = v.getUint32(end + 16, true), total = 0;
    for (let n = v.getUint16(end + 10, true); n > 0; n--) {
      if (at + 46 > bytes.length || v.getUint32(at, true) !== 0x02014b50) fail(broken);
      const nameLength = v.getUint16(at + 28, true);
      files.set(new TextDecoder().decode(bytes.subarray(at + 46, at + 46 + nameLength)), { method: v.getUint16(at + 10, true), size: v.getUint32(at + 20, true), at: v.getUint32(at + 42, true) });
      at += 46 + nameLength + v.getUint16(at + 30, true) + v.getUint16(at + 32, true);
    }
    return async name => {
      const f = files.get(name);
      if (!f) return null;
      const start = f.at + 30 + v.getUint16(f.at + 26, true) + v.getUint16(f.at + 28, true), raw = bytes.subarray(start, start + f.size);
      if (f.method !== 0 && f.method !== 8) fail(broken);
      const reader = (f.method ? new Blob([raw]).stream().pipeThrough(new DecompressionStream('deflate-raw')) : new Blob([raw]).stream()).getReader();
      const text = new TextDecoder();
      let out = '';
      for (;;) {
        const { done, value } = await reader.read();
        if (done) break;
        total += value.length;
        if (total > LIMIT) fail('Dosya çok büyük.');
        out += text.decode(value, { stream: true });
      }
      const xml = new DOMParser().parseFromString(out + text.decode(), 'application/xml');
      if (xml.querySelector('parsererror')) fail(broken);
      return xml;
    };
  }
  const all = (node, tag) => node ? [...node.getElementsByTagNameNS('*', tag)] : [];
  const pad = (n, w = 2) => String(n).padStart(w, '0');

  function dateText(serial, base1904) {
    const d = new Date(Math.round((serial + (base1904 ? 1462 : 0) - 25569) * 86400) * 1000);
    if (Number.isNaN(d.getTime())) return null;
    const time = `${pad(d.getUTCHours())}:${pad(d.getUTCMinutes())}`;
    return serial < 1 ? time : `${pad(d.getUTCFullYear(), 4)}-${pad(d.getUTCMonth() + 1)}-${pad(d.getUTCDate())}T${time}:${pad(d.getUTCSeconds())}`;
  }
  const isDateFormat = (id, codes) => id >= 14 && id <= 22 || id >= 27 && id <= 36 || id >= 45 && id <= 47 || id >= 50 && id <= 58
    || /[dmyhs]/i.test((codes.get(id) ?? '').split(';')[0].replace(/"[^"]*"|\[[^\]]*\]|\\.|_.|\*.|general/gi, ''));

  /** Görünen ve dolu sayfalar: [ad, hücreler] */
  async function xlsx(bytes) {
    const open = await unzip(bytes), book = await open('xl/workbook.xml');
    if (!book) fail('Bu dosya bir .xlsx dosyası değil.');
    const links = new Map(all(await open('xl/_rels/workbook.xml.rels'), 'Relationship').map(r => [r.getAttribute('Id'), r.getAttribute('Target')]));
    const strings = all(await open('xl/sharedStrings.xml'), 'si').map(si => all(si, 't').filter(t => t.parentNode.localName !== 'rPh').map(t => t.textContent).join(''));
    const styles = await open('xl/styles.xml');
    const codes = new Map(all(styles, 'numFmt').map(f => [+f.getAttribute('numFmtId'), f.getAttribute('formatCode')]));
    const dates = all(all(styles, 'cellXfs')[0], 'xf').map(x => isDateFormat(+x.getAttribute('numFmtId'), codes));
    const base1904 = /^(1|true)$/.test(all(book, 'workbookPr')[0]?.getAttribute('date1904') ?? '');
    const out = [];
    for (const sheet of all(book, 'sheet')) {
      if ((sheet.getAttribute('state') ?? 'visible') !== 'visible') continue;
      const id = [...sheet.attributes].find(a => a.localName === 'id' && a.prefix)?.value, target = links.get(id) ?? '';
      const xml = await open(target.startsWith('/') ? target.slice(1) : 'xl/' + target);
      const grid = [];
      for (const row of all(xml, 'row')) {
        if (grid.length >= MAX_ROWS) fail('En fazla 200.000 satır yüklenebilir.');
        const cells = [];
        let column = -1;
        for (const c of all(row, 'c')) {
          const letters = /^[A-Z]+/.exec(c.getAttribute('r') ?? '')?.[0];
          column = letters ? [...letters].reduce((n, l) => n * 26 + l.charCodeAt(0) - 64, 0) - 1 : column + 1;
          if (column >= MAX_COLUMNS) break;
          const type = c.getAttribute('t') ?? 'n', v = all(c, 'v')[0]?.textContent ?? '';
          cells[column] = type === 'inlineStr' ? all(c, 't').map(t => t.textContent).join('') : type === 's' ? strings[+v] ?? null : type === 'b' ? v === '1' : type === 'e' || v === '' ? null
            : type === 'n' ? (dates[+(c.getAttribute('s') ?? 0)] ? dateText(+v, base1904) : +v) : v;
        }
        grid.push(Array.from(cells, x => x === undefined || x === '' ? null : x));
      }
      if (grid.some(r => r.some(x => x !== null))) out.push([sheet.getAttribute('name'), grid]);
    }
    return out;
  }

  // ---- csv --------------------------------------------------------------------

  function decode(bytes) {
    if (bytes[0] === 0xFF && bytes[1] === 0xFE) return new TextDecoder('utf-16le').decode(bytes);
    try { return new TextDecoder('utf-8', { fatal: true }).decode(bytes); } catch { return new TextDecoder('windows-1254').decode(bytes); } // Türkçe Excel'in eski CSV'si
  }

  function csv(text) {
    let separator = /^sep=(.)\r?\n/i.exec(text)?.[1];
    if (separator) text = text.slice(text.indexOf('\n') + 1);
    else {
      const first = text.slice(0, 20000).replace(/"[^"]*"/g, '').split(/\r?\n/).find(l => l.trim()) ?? '';
      separator = [';', '\t', ',', '|'].map(s => [s, first.split(s).length]).sort((a, b) => b[1] - a[1])[0][0];
    }
    const grid = [[]];
    for (let i = 0, cell = '', quoted = false; i <= text.length; i++) {
      const c = text[i];
      if (c === undefined || !quoted && (c === separator || c === '\n')) {
        grid.at(-1).push(cell.replace(/\r$/, '').trim() || null);
        cell = ''; quoted = false;
        if (c === '\n') { if (grid.length > MAX_ROWS) fail('En fazla 200.000 satır yüklenebilir.'); grid.push([]); }
      } else if (c === '"' && (quoted || !cell.trim())) {
        if (quoted && text[i + 1] === '"') { cell += '"'; i++; } else { quoted = !quoted; if (quoted) cell = ''; }
      } else cell += c;
    }
    return grid;
  }

  /** CSV'de her şey metindir; sütunun tamamı uyuyorsa sayıya veya tarihe çevirir, emin değilse dokunmaz. */
  function convert(values) {
    const filled = values.filter(v => v !== null), every = r => filled.length > 0 && filled.every(v => r.test(v));
    const map = f => values.map(v => v === null ? null : f(v));
    // Baştaki sıfır ve uzun numaralar (T.C. kimlik, telefon) metin kalır.
    if (every(/^-?(0|[1-9]\d{0,8})$/)) return map(Number);
    const comma = every(/^-?(\d{1,3}(\.\d{3})+|\d+)(,\d+)?$/) && filled.some(v => v.includes(','));
    const point = every(/^-?(\d{1,3}(,\d{3})+|\d+)(\.\d+)?$/) && filled.some(v => v.includes('.'));
    // "1.234" bin iki yüz otuz dört mü, bir virgül iki mi belli değilse metin kalır.
    const unclear = mark => filled.filter(v => v.includes(mark)).every(v => new RegExp(`^-?[1-9]\\d{0,2}(\\${mark}\\d{3})+$`).test(v));
    const plain = filled.every(v => !/^-?0\d/.test(v));
    if (plain && comma && !(unclear(',') && !filled.some(v => v.includes('.')))) return map(v => Number(v.replaceAll('.', '').replace(',', '.')));
    if (plain && point && !(unclear('.') && !filled.some(v => v.includes(',')))) return map(v => Number(v.replaceAll(',', '')));
    const date = /^(\d{1,2})\.(\d{1,2})\.(\d{4})(?: (\d{1,2}):(\d\d)(?::(\d\d))?)?$/;
    if (every(date)) {
      const parsed = map(v => {
        const [, d, m, y, h = 0, min = 0, s = 0] = date.exec(v).map(x => x === undefined ? undefined : +x), t = new Date(Date.UTC(y, m - 1, d, h, min, s));
        return t.getUTCDate() === d && t.getUTCMonth() === m - 1 && h < 24 && min < 60 && s < 60 ? t.toISOString().slice(0, 19) : undefined;
      });
      if (!parsed.includes(undefined)) return parsed;
    }
    return values;
  }

  // ---- ortak ------------------------------------------------------------------

  const clean = text => String(text ?? '').replace(/[^\p{L}\p{N}_]+/gu, '_').replace(/^_+|_+$/g, '');

  /** İlk dolu satır başlıktır. */
  function rows(grid, typed) {
    const head = grid.findIndex(r => r.some(x => x !== null));
    if (head < 0) return [];
    const body = grid.slice(head + 1).filter(r => r.some(x => x !== null)), width = Math.min(MAX_COLUMNS, Math.max(grid[head].length, ...body.slice(0, 1000).map(r => r.length)));
    const columns = [], names = new Set();
    for (let i = 0; i < width; i++) {
      let values = body.map(r => r[i] ?? null);
      if ((grid[head][i] ?? null) === null && values.every(v => v === null)) continue;
      if (!typed) values = convert(values);
      else if (new Set(values.filter(v => v !== null).map(v => typeof v)).size > 1) values = values.map(v => v === null ? null : String(v));
      const base = clean(grid[head][i]) || 'Alan' + (i + 1);
      let name = base;
      for (let n = 2; names.has(name); n++) name = `${base}_${n}`;
      names.add(name);
      columns.push([name, values]);
    }
    return body.map((_, i) => Object.fromEntries(columns.map(([n, v]) => [n, v[i]])));
  }

  /** {Kaynak: [satırlar]}; tek tabloda kaynak adı dosya adından gelir. */
  async function read(name, bytes) {
    const excel = /\.xlsx$/i.test(name) || bytes[0] === 0x50 && bytes[1] === 0x4B;
    if (!excel && bytes[0] === 0xD0 && bytes[1] === 0xCF) fail('Eski .xls veya şifreli dosya açılamıyor. Excel\'de .xlsx olarak kaydedip yeniden dene.');
    const sheets = excel ? await xlsx(bytes) : [[name, csv(decode(bytes))]];
    const out = {};
    for (const [title, grid] of sheets) {
      const data = rows(grid, excel);
      if (!data.length) continue;
      const base = clean(sheets.length === 1 ? name.replace(/\.[^.]+$/, '') : title) || 'Veri', safe = /^\d/.test(base) ? '_' + base : base;
      let key = safe;
      for (let n = 2; key in out; n++) key = `${safe}_${n}`;
      out[key] = data;
    }
    if (!Object.keys(out).length) fail('Dosyada başlık satırı ve en az bir veri satırı olmalı.');
    return out;
  }
  return { read, clean };
})();
