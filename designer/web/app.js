// SPDX-License-Identifier: MPL-2.0
'use strict';
const $ = id => document.getElementById(id);
const PX = 96 / 25.4, PT = 25.4 / 72, GRID = 0.5;
const round = (v, step = 0.01) => Math.round(v / step) * step;
const mm = v => +round(v).toFixed(2);
const BANDS = { reportTitle: 'Rapor başlığı', pageHeader: 'Sayfa başlığı', columnHeader: 'Sütun başlığı', groupHeader: 'Grup başlığı', data: 'Veri', groupFooter: 'Grup altı', reportSummary: 'Rapor özeti', columnFooter: 'Sütun altı', pageFooter: 'Sayfa altı' };
const TYPES = { string: 'metin', integer: 'tam sayı', number: 'sayı', boolean: 'evet/hayır', datetime: 'tarih', image: 'resim', bytes: 'veri' };
const TOOLS = { text: 'Metin', image: 'Resim', shape: 'Şekil', barcode: 'Barkod', table: 'Tablo', matrix: 'Matris' };
const CODES = { qr: 'Karekod', code128: 'Code128', ean13: 'EAN-13', ean8: 'EAN-8', code39: 'Code39', itf: 'ITF' };

let doc, assets = {}, data = null, fileHandle = null, fileName = '';
let pageIndex = 0, zoom = 1, selection = [], selectedBand = null, clipboard = [];
let undo = [], redo = [], savedState = '';

// ---- belge -----------------------------------------------------------------

const blank = () => ({
  qrpt: '0.1', name: say('Yeni rapor'), data: {},
  language: language === 'tr' ? 'tr' : 'en',
  numbers: language === 'tr' ? { decimal: ',', group: '.' } : { decimal: '.', group: ',' },
  defaults: { text: { font: { family: 'Arial', size: 10 }, padding: [0, 0.5, 0, 0.5] } },
  pages: [{ name: say('Sayfa1'), size: [210, 297], margins: [10, 10, 10, 10], bands: [
    { type: 'pageHeader', name: say('SayfaBasligi'), height: 20, elements: [] },
    { type: 'data', name: say('Veri'), height: 10, elements: [] },
    { type: 'pageFooter', name: say('SayfaAlti'), height: 10, elements: [] },
  ] }],
});
const page = () => doc.pages[pageIndex];
const printable = () => page().size[0] - page().margins[1] - page().margins[3];
const snapshot = () => JSON.stringify(doc);
const defaultsText = () => ({ font: { family: 'Arial', size: 10 }, padding: [0, 0, 0, 0], inset: 0, ...doc.defaults?.text });

/** Bantlar basılma sırasıyla; gruplar veri bandını sarar. */
function bandList(p = page()) {
  const out = [], of = t => p.bands.filter(b => b.type === t);
  const add = (band, remove, extra) => out.push({ band, remove, ...extra });
  const plain = t => of(t).forEach(b => add(b, () => p.bands.splice(p.bands.indexOf(b), 1)));
  ['reportTitle', 'pageHeader', 'columnHeader'].forEach(plain);
  for (const d of of('data')) {
    const groups = d.groups ?? [];
    for (const g of groups) if (g.header) add(g.header, () => delete g.header, { group: g });
    add(d, () => p.bands.splice(p.bands.indexOf(d), 1));
    for (const g of [...groups].reverse()) if (g.footer) add(g.footer, () => delete g.footer, { group: g });
  }
  ['reportSummary', 'columnFooter', 'pageFooter'].forEach(plain);
  return out;
}
const allBands = () => doc.pages.flatMap(p => bandList(p).map(x => x.band));
const bandOf = el => bandList().find(x => x.band.elements.includes(el))?.band;

function uniqueName(prefix) {
  const names = new Set(allBands().flatMap(b => [b.name, ...b.elements.map(e => e.name)]));
  for (let i = 1; ; i++) if (!names.has(prefix + i)) return prefix + i;
}

/** Tek bir geri alınabilir değişiklik. */
function edit(change) {
  const before = snapshot();
  change();
  commit(before);
}
function commit(before) {
  if (snapshot() !== before) { undo.push(before); if (undo.length > 200) undo.shift(); redo = []; status(''); }
  render();
}
function travel(from, to) {
  if (!from.length) return;
  const names = selection.map(e => e.name), band = selectedBand?.name;
  to.push(snapshot());
  doc = JSON.parse(from.pop());
  pageIndex = Math.min(pageIndex, doc.pages.length - 1);
  selection = bandList().flatMap(x => x.band.elements).filter(e => names.includes(e.name));
  selectedBand = bandList().find(x => x.band.name === band)?.band ?? null;
  render();
}

function load(text, name) {
  const next = JSON.parse(text.replace(/^\uFEFF/, ''));
  if (next.qrpt !== '0.1' || !Array.isArray(next.pages) || !next.pages.length) throw new Error('Bu dosya desteklenen bir .qrpt raporu değil.');
  assets = next.assets ?? {};
  delete next.assets; // geri alma geçmişi büyük resimleri tekrar tekrar saklamasın
  doc = next; fileName = name; pageIndex = 0; selection = []; selectedBand = null; undo = []; redo = [];
  savedState = snapshot();
  fit();
  Engine.fonts(usedFonts()).catch(() => {}); // önizleme beklemesin; hata varsa orada gösterilir
}
/** Raporun her yerindeki yazı tipleri; tablo hücreleri ve koşullar dahil. */
function usedFonts() {
  const out = [defaultsText().font], walk = v => {
    if (!v || typeof v !== 'object') return;
    if (typeof v.family === 'string') out.push(v);
    Object.values(v).forEach(walk);
  };
  walk(doc.pages);
  return out;
}
function serialize() {
  const used = new Set(allBands().flatMap(b => b.elements.map(e => e.asset)));
  const kept = Object.fromEntries(Object.entries(assets).filter(([id]) => used.has(id)));
  return JSON.stringify(Object.keys(kept).length ? { ...doc, assets: kept } : doc, null, 2) + '\n';
}

// ---- çizim -----------------------------------------------------------------

function h(tag, props = {}, ...children) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(props)) {
    if (k === 'style') Object.assign(e.style, v);
    else if (k === 'data') Object.assign(e.dataset, v);
    else if (k in e) e[k] = v;
    else e.setAttribute(k, v);
  }
  e.append(...children);
  return e;
}
const S = v => v * PX * zoom + 'px';
let views = new Map();

function render() {
  renderPaper();
  renderFields();
  renderPanel();
  $('undo').disabled = !undo.length;
  $('redo').disabled = !redo.length;
  $('zoom').value = Math.round(zoom * 100) + '%';
  const dirty = snapshot() !== savedState;
  $('title').textContent = (fileName || doc.name + '.qrpt') + (dirty ? ' • ' + say('kaydedilmedi') : '');
  keepDraft(dirty);
  document.title = (dirty ? '• ' : '') + doc.name + ' – Rapido';
}

function renderPaper() {
  const p = page(), paper = $('paper');
  views = new Map();
  let y = p.margins[0];
  const nodes = bandList().map(({ band, group }) => {
    const node = renderBand(band, y, group);
    y += band.height;
    return node;
  });
  Object.assign(paper.style, { width: S(p.size[0]), height: S(Math.max(p.size[1], y + p.margins[2])) });
  paper.replaceChildren(...nodes);
}

function renderBand(band, top, group) {
  const label = say(BANDS[band.type]) + (group ? ': ' + group.by.split('.')[1] : '');
  const node = h('div', { className: 'band' + (selectedBand === band ? ' selected' : ''), style: { backgroundColor: band.fill ?? '', left: S(page().margins[3]), top: S(top), width: S(printable()), height: S(band.height) } });
  node.append(h('button', { className: 'tag', title: `${label} (${band.name})`, style: { right: `calc(100% + ${S(page().margins[3])})` }, onclick: () => selectBand(band) }, label));
  if (band.columns > 1) node.append(h('div', { className: 'column-end', style: { left: S(printable() / band.columns) } }));
  if (band.border) {
    const frame = h('div', { style: { position: 'absolute', top: 0, left: 0, height: '100%', width: S(printable() / (band.columns ?? 1)), pointerEvents: 'none' } });
    drawBorder(frame, band.border);
    node.append(frame);
  }
  node.append(...band.elements.map(renderElement));
  const grow = h('div', { className: 'grow', title: say('Yüksekliği değiştir') });
  grow.onpointerdown = e => {
    if (e.button) return;
    e.stopPropagation();
    const before = snapshot(), from = band.height;
    drag(e, (dx, dy, ev) => { band.height = Math.max(0, mm(ev.altKey ? from + dy : round(from + dy, GRID))); renderPaper(); }, () => commit(before));
  };
  node.append(grow);
  node.onpointerdown = e => { if (!e.button && e.target === node) startMarquee(e, band, node); };
  views.set(band, { node, top });
  return node;
}

function drawBorder(node, border) {
  for (const side of border?.sides ?? []) node.style['border' + side[0].toUpperCase() + side.slice(1)] = `${Math.max(1, border.width * PX * zoom)}px solid ${border.color}`;
}

function renderElement(el) {
  const [x, y, w, hh] = el.box;
  const node = h('div', { className: 'el' + (selection.includes(el) ? ' selected' : ''), title: el.name, style: { left: S(x), top: S(y), width: S(w), height: S(hh) } });
  if (el.type === 'text') node.append(renderText(el));
  else if (el.type === 'image') {
    const a = assets[el.asset];
    if (a && !el.field) node.append(h('img', { src: `data:${a.type};base64,${a.data}`, alt: '', style: { objectFit: { fill: 'fill', none: 'none', center: 'none' }[el.fit] ?? 'contain' } }));
    else node.append(h('div', { className: 'note' }, el.field ? `{${el.field}}` : say('Resim seç')));
  } else if (el.type === 'shape') {
    Object.assign(node.style, { border: `${Math.max(1, el.stroke.width * PX * zoom)}px solid ${el.stroke.color}`, borderRadius: el.shape === 'ellipse' ? '50%' : '0' });
  } else if (el.type === 'barcode') node.append(renderCode(el));
  else if (el.type === 'table') node.append(renderTable(el));
  else if (el.type === 'matrix') node.append(renderMatrix(el));
  if (el.type !== 'shape') drawBorder(node, el.border);
  node.onpointerdown = e => {
    const at = e.target.closest('[data-cell]')?.dataset.cell.split(',').map(Number);
    if (el.type === 'table' && at) { const same = cellOf(el)?.join() === at.join(); activeCell = { name: el.name, at }; if (!same && selection[0] === el) render(); }
    startMove(e, el);
  };
  node.ondblclick = e => {
    if (el.type === 'text') editInline(el, node);
    const cell = el.type === 'table' && e.target.closest('[data-cell]');
    if (cell) { const [r, c] = cell.dataset.cell.split(',').map(Number); editInline(el.rows[r].cells[c], cell); }
  };
  if (selection.length === 1 && selection[0] === el) {
    for (const [hx, hy] of [[0, 0], [.5, 0], [1, 0], [1, .5], [1, 1], [.5, 1], [0, 1], [0, .5]]) {
      const cursor = hx === .5 ? 'ns' : hy === .5 ? 'ew' : hx === hy ? 'nwse' : 'nesw';
      const handle = h('div', { className: 'handle', data: { h: `${hx},${hy}` }, style: { left: hx * 100 + '%', top: hy * 100 + '%', cursor: cursor + '-resize' } });
      handle.onpointerdown = e => startResize(e, el, hx, hy);
      node.append(handle);
    }
  }
  views.set(el, { node });
  return node;
}

/** Seçili tablo hücresi; tablo adıyla tutulur ki geri almadan sonra da bulunsun. */
let activeCell = null;
function cellOf(el) {
  if (activeCell?.name !== el.name) return null;
  const [r, c] = activeCell.at;
  return el.rows[r]?.cells[c] ? [r, c] : null;
}
function renderGrid(columns, rows, cells) {
  const grid = h('div', { className: 'grid', style: { gridTemplateColumns: columns.map(w => `minmax(0, ${w}fr)`).join(' '), gridTemplateRows: rows.map(v => `minmax(0, ${v}fr)`).join(' ') } });
  for (const { r, c, rs = 1, cs = 1, look, key } of cells) {
    const box = h('div', { className: 'cell', style: { gridArea: `${r + 1} / ${c + 1} / span ${rs} / span ${cs}` } }, renderText(look));
    if (key) box.dataset.cell = key;
    drawBorder(box, look.border);
    grid.append(box);
  }
  return grid;
}
function renderTable(el) {
  const covered = new Set(), cells = [], active = selection[0] === el && cellOf(el)?.join();
  el.rows.forEach((row, r) => row.cells.forEach((cell, c) => {
    if (covered.has(`${r},${c}`)) return;
    const rs = Math.min(cell.rowSpan ?? 1, el.rows.length - r), cs = Math.min(cell.colSpan ?? 1, el.columns.length - c);
    for (let i = 0; i < rs; i++) for (let k = 0; k < cs; k++) covered.add(`${r + i},${c + k}`);
    cells.push({ r, c, rs, cs, key: `${r},${c}`, look: { ...cell, text: cell.text ?? '' } });
  }));
  const grid = renderGrid(el.columns, el.rows.map(r => r.height), cells);
  if (active) grid.querySelector(`[data-cell="${active}"]`)?.classList.add('active');
  return grid;
}
/** Matrisin taslağı: her alan bir kez görünür, gerçek satır ve sütunlar PDF'te oluşur. */
function renderMatrix(el) {
  const columns = el.columns ?? [], per = el.values.length, titles = per > 1 || el.values.some(v => v.title), lead = el.rows.length;
  const head = Math.max(columns.length + (titles ? 1 : 0), el.rows.some(r => r.title) ? 1 : 0);
  const style = (...list) => Object.assign({ valign: 'middle' }, ...list.map(s => s ?? {}));
  const header = style(el.header), cell = style(el.cell), total = style(el.cell, el.total), totalHeader = { ...style(el.header, el.total), align: header.align };
  const blocks = [{ total: false }, ...(columns[0]?.total ? [{ total: true }] : [])], lines = [{ total: false }, ...(el.rows[0].total ? [{ total: true }] : [])];
  const cells = [], put = (r, c, text, look, rs, cs) => cells.push({ r, c, rs, cs, look: { ...look, text: text ?? '' } });
  if (head) el.rows.forEach((a, c) => put(0, c, a.title, header, head));
  blocks.forEach((b, i) => {
    if (b.total) put(0, lead + i * per, columns[0].total, totalHeader, columns.length, per);
    else columns.forEach((a, r) => put(r, lead, a.text ?? `{${a.by}}`, header, 1, per));
    if (titles) el.values.forEach((v, k) => put(head - 1, lead + i * per + k, v.title, b.total ? totalHeader : header));
  });
  lines.forEach((l, r) => {
    if (l.total) put(head + r, 0, el.rows[0].total, totalHeader, 1, lead);
    else el.rows.forEach((a, c) => put(head + r, c, a.text ?? `{${a.by}}`, header));
    blocks.forEach((b, i) => el.values.forEach((v, k) => put(head + r, lead + i * per + k, v.text, l.total || b.total ? total : cell)));
  });
  return renderGrid(Array(lead + blocks.length * per).fill(1), Array(head + lines.length).fill(1), cells);
}

function renderText(el) {
  const d = defaultsText(), f = el.font ?? d.font, size = f.size * PT, [t, r, b, l] = d.padding, inset = (d.inset ?? 0) * size;
  const line = [f.underline && 'underline', f.strikeout && 'line-through'].filter(Boolean).join(' ');
  const inner = h('div', { style: { textAlign: el.align ?? 'left' } });
  for (const part of el.text.split(/(\{[^{}]+\})/)) inner.append(/^\{[^{}]+\}$/.test(part) ? h('span', { className: 'token' }, part) : part);
  return h('div', { className: 'text', style: {
    padding: [t, r + inset, b, l + inset].map(S).join(' '), justifyContent: { middle: 'center', bottom: 'flex-end' }[el.valign] ?? 'flex-start',
    font: `${f.italic ? 'italic ' : ''}${f.bold ? 'bold ' : ''}${size * PX * zoom}px "${f.family.replace(/["\\]/g, '')}", ${{ 'Times New Roman': 'Tinos', 'Courier New': 'Cousine' }[f.family] ?? 'Arimo'}`,
    textDecoration: line || 'none', color: el.color ?? '#000', backgroundColor: el.fill ?? '', whiteSpace: el.wrap === false ? 'pre' : 'pre-wrap',
  } }, inner);
}

/** Yaklaşık görünüm; gerçek barkodu motor basar. */
function renderCode(el) {
  const qr = el.kind === 'qr', ns = 'http://www.w3.org/2000/svg', svg = document.createElementNS(ns, 'svg');
  const rect = (x, y, w, hh, fill = el.color ?? '#000') => { const r = document.createElementNS(ns, 'rect'); for (const [k, v] of Object.entries({ x, y, width: w, height: hh, fill })) r.setAttribute(k, v); svg.append(r); };
  const label = el.showText !== false;
  svg.setAttribute('viewBox', qr ? '0 0 29 ' + (label ? 33 : 29) : '0 0 100 100');
  svg.setAttribute('preserveAspectRatio', qr ? 'xMinYMin meet' : 'none');
  if (qr) {
    for (let i = 0; i < 441; i++) { const x = i % 21, y = i / 21 | 0; if ((x * 7 + y * 13 + x * y) % 3 === 0 && !(x < 8 && (y < 8 || y > 12)) && !(x > 12 && y < 8)) rect(4 + x, 4 + y, 1, 1); }
    for (const [x, y] of [[4, 4], [18, 4], [4, 18]]) { rect(x, y, 7, 7); rect(x + 1, y + 1, 5, 5, '#fff'); rect(x + 2, y + 2, 3, 3); }
  } else for (let i = 0, x = 0; x < 98; i++) { const w = 1 + (i * 7 % 3); rect(x, 0, w, label ? 78 : 100); x += w + 1 + (i * 5 % 3); }
  const box = h('div', {}, svg);
  if (label) box.append(h('div', { style: { position: 'absolute', bottom: '0', width: '100%', textAlign: 'center', fontSize: S(3), lineHeight: '1', background: '#fffc', whiteSpace: 'nowrap', overflow: 'hidden' } }, el.text));
  return box;
}

// ---- fare ------------------------------------------------------------------

function drag(start, move, end) {
  start.preventDefault();
  const x = start.clientX, y = start.clientY, s = PX * zoom;
  const onMove = e => move((e.clientX - x) / s, (e.clientY - y) / s, e);
  const stop = e => {
    removeEventListener('pointermove', onMove); removeEventListener('pointerup', stop); removeEventListener('pointercancel', stop);
    document.querySelectorAll('.guide').forEach(g => g.remove());
    end(e);
  };
  addEventListener('pointermove', onMove); addEventListener('pointerup', stop); addEventListener('pointercancel', stop);
}

function select(elements, band = null) {
  selection = elements; selectedBand = band;
  render();
}
const selectBand = band => select([], band);

function startMove(e, el) {
  if (e.button || e.target.closest('textarea')) return;
  e.stopPropagation();
  blurPanel();
  if (e.shiftKey || e.ctrlKey || e.metaKey) return select(selection.includes(el) ? selection.filter(x => x !== el) : [...selection, el]);
  if (!selection.includes(el)) select([el]);
  $('stage').focus({ preventScroll: true });
  const before = snapshot(), from = new Map(selection.map(x => [x, [...x.box]])), band = bandOf(el);
  let moved = false;
  drag(e, (dx, dy, ev) => {
    if (!moved && Math.hypot(dx, dy) * zoom < 0.6) return;
    moved = true;
    const o = from.get(el);
    let x = o[0] + dx, y = o[1] + dy;
    if (!ev.altKey) [x, y] = snap(band, x, y, o[2], o[3]);
    for (const [item, b] of from) { item.box[0] = mm(b[0] + x - o[0]); item.box[1] = mm(b[1] + y - o[1]); place(item); }
  }, ev => {
    if (moved) dropIntoBand([...from.keys()], ev.clientY);
    if (moved) commit(before);
  });
}

function place(el) {
  const s = views.get(el).node.style;
  [s.left, s.top, s.width, s.height] = el.box.map(S);
}

/** Bandın dışında bırakılan nesneler, imlecin altındaki banda geçer. */
function dropIntoBand(elements, clientY) {
  const y = (clientY - $('paper').getBoundingClientRect().top) / (PX * zoom);
  const target = bandList().find(({ band }) => { const t = views.get(band).top; return y >= t && y < t + band.height; })?.band;
  if (!target) return;
  for (const el of elements) {
    const source = bandOf(el);
    if (source === target) continue;
    source.elements.splice(source.elements.indexOf(el), 1);
    el.box[1] = mm(el.box[1] + views.get(source).top - views.get(target).top);
    target.elements.push(el);
  }
}

/** Önce diğer nesnelerin kenarlarına, yoksa ızgaraya oturtur. */
function snap(band, x, y, w, hh) {
  document.querySelectorAll('.guide').forEach(g => g.remove());
  const width = printable() / (band.columns ?? 1), others = band.elements.filter(e => !selection.includes(e));
  const xs = [0, width / 2, width, ...others.flatMap(({ box: b }) => [b[0], b[0] + b[2] / 2, b[0] + b[2]])];
  const ys = [0, band.height / 2, band.height, ...others.flatMap(({ box: b }) => [b[1], b[1] + b[3] / 2, b[1] + b[3]])];
  const best = (v, size, lines) => {
    let hit = null;
    for (const line of lines) for (const at of [0, size / 2, size]) {
      const d = line - (v + at);
      if (Math.abs(d) * zoom < 0.8 && (!hit || Math.abs(d) < Math.abs(hit.d))) hit = { d, line };
    }
    return hit;
  };
  const a = best(x, w, xs), b = best(y, hh, ys), node = views.get(band).node;
  if (a) node.append(h('div', { className: 'guide', style: { left: S(a.line), top: 0, bottom: 0, width: '1px' } }));
  if (b) node.append(h('div', { className: 'guide', style: { top: S(b.line), left: 0, right: 0, height: '1px' } }));
  return [a ? x + a.d : round(x, GRID), b ? y + b.d : round(y, GRID)];
}

function startResize(e, el, hx, hy) {
  if (e.button) return;
  e.stopPropagation();
  const before = snapshot(), [x, y, w, hh] = el.box;
  drag(e, (dx, dy, ev) => {
    const g = v => ev.altKey ? v : round(v, GRID);
    let l = x, t = y, r = x + w, b = y + hh;
    if (hx === 0) l = Math.min(g(x + dx), r - 1); if (hx === 1) r = Math.max(g(r + dx), l + 1);
    if (hy === 0) t = Math.min(g(y + dy), b - 1); if (hy === 1) b = Math.max(g(b + dy), t + 1);
    el.box = [l, t, r - l, b - t].map(mm);
    place(el);
  }, () => { if (el.type === 'table') fitTable(el); commit(before); });
}

function startMarquee(e, band, node) {
  blurPanel();
  $('stage').focus({ preventScroll: true });
  const rect = node.getBoundingClientRect(), s = PX * zoom, x = (e.clientX - rect.left) / s, y = (e.clientY - rect.top) / s;
  const box = h('div', { className: 'guide', style: { opacity: .2 } });
  node.append(box);
  let area = null;
  drag(e, (dx, dy) => {
    area = [Math.min(x, x + dx), Math.min(y, y + dy), Math.abs(dx), Math.abs(dy)];
    [box.style.left, box.style.top, box.style.width, box.style.height] = area.map(S);
  }, () => {
    const hit = area && Math.hypot(area[2], area[3]) > 1 ? band.elements.filter(({ box: b }) => b[0] < area[0] + area[2] && b[0] + b[2] > area[0] && b[1] < area[1] + area[3] && b[1] + b[3] > area[1]) : [];
    hit.length ? select(hit) : selectBand(band);
  });
}

function editInline(el, node) {
  const input = h('textarea', { value: el.text, 'aria-label': say('Metin') });
  input.onpointerdown = e => e.stopPropagation();
  let done = false;
  const finish = keep => { if (done) return; done = true; if (keep) edit(() => { el.text = input.value; }); else render(); };
  input.onblur = () => finish(true);
  input.onkeydown = e => { e.stopPropagation(); if (e.key === 'Escape') finish(false); if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) finish(true); };
  node.append(input);
  input.focus(); input.select();
}

// ---- ekleme ----------------------------------------------------------------

function create(type, field) {
  const names = { text: 'Metin', image: 'Resim', shape: 'Sekil', barcode: 'Barkod', table: 'Tablo', matrix: 'Matris' };
  const base = { type, name: uniqueName(say(names[type])) };
  if (type === 'text') return { ...base, box: [0, 0, 40, 6], text: field ? `{${field}}` : say('Metin') };
  if (type === 'image') return { ...base, box: [0, 0, 20, 20], fit: 'contain', ...(field && { field }) };
  if (type === 'shape') return { ...base, box: [0, 0, 30, 15], shape: 'rectangle', stroke: { color: '#000000', width: 0.26 } };
  if (type === 'table') {
    const border = { color: '#93A3A9', width: 0.26, sides: ['top', 'right', 'bottom', 'left'] }, cells = look => [0, 1, 2].map(() => ({ text: '', valign: 'middle', ...look, border: structuredClone(border) }));
    return { ...base, box: [0, 0, 90, 14], columns: [30, 30, 30], rows: [{ height: 7, cells: cells({ font: { ...defaultsText().font, bold: true }, fill: '#E6EEEE' }) }, { height: 7, cells: cells({}) }] };
  }
  if (type === 'matrix') return { ...base, box: [0, 0, 110, 21], ...matrixFields(Object.keys(doc.data).find(s => Object.keys(doc.data[s].fields).length)) };
  return { ...base, box: [0, 0, 25, 25], kind: 'qr', text: field ? `{${field}}` : '12345678' };
}
/** Kaynağın alanlarından makul bir başlangıç matrisi. */
function matrixFields(source) {
  const fields = Object.entries(doc.data[source].fields), of = (...types) => fields.filter(([, f]) => types.includes(f.type)).map(([n]) => `${source}.${n}`);
  const groups = [...of('string'), ...of('integer'), ...of('datetime', 'boolean', 'number')], amount = of('number')[0] ?? of('integer').find(f => !groups.slice(0, 2).includes(f));
  const border = { color: '#93A3A9', width: 0.26, sides: ['top', 'right', 'bottom', 'left'] }, total = say('Toplam'), font = { ...defaultsText().font, bold: true };
  return {
    source, rows: [{ by: groups[0], title: groups[0].split('.')[1], total }], columns: groups[1] ? [{ by: groups[1], total }] : [],
    values: [amount ? { text: `{sum(${amount})}`, format: '#,##0.00' } : { text: `{count(${source})}` }], rowHeight: 7,
    header: { font, fill: '#E6EEEE', align: 'center', border }, cell: { align: 'right', border: structuredClone(border) }, total: { font: { ...font } },
  };
}
/** Matris satır satır basılan bantta olamaz; uygun bant yoksa rapor özeti açılır. */
const holdsMatrix = b => ['reportTitle', 'reportSummary', 'groupHeader', 'groupFooter'].includes(b.type) || b.type === 'data' && !b.source;
function addTool(type) {
  if (type !== 'matrix') return insert(create(type), targetBand(), 5, 1);
  if (!Object.values(doc.data).some(d => Object.keys(d.fields).length)) return status('Matris için önce veri yükle veya kaynak ekle.', true);
  const at = targetBand(), band = at && holdsMatrix(at) && at.type !== 'data' ? at : allBands().find(b => b.type === 'reportSummary');
  if (band) return insert(create(type), band, 5, 1);
  edit(() => { const el = create(type), fresh = { type: 'reportSummary', name: uniqueName(say('Bant')), height: 30, elements: [el] }; el.box[0] = 5; el.box[1] = 2; page().bands.push(fresh); selection = [el]; selectedBand = null; });
}
/** Tablonun sütun ve satırlarını kutusuna orantılar. */
function fitTable(el) {
  const sum = list => list.reduce((a, b) => a + b, 0), w = el.box[2] / sum(el.columns), hh = el.box[3] / sum(el.rows.map(r => r.height));
  el.columns = el.columns.map(v => mm(v * w)); el.rows.forEach(r => { r.height = mm(r.height * hh); });
}
function measureTable(el) { el.box[2] = mm(el.columns.reduce((a, b) => a + b, 0)); el.box[3] = mm(el.rows.reduce((a, r) => a + r.height, 0)); }

function insert(el, band, x = 0, y = 0) {
  if (!band) return status('Önce bir bant ekle.', true);
  if (el.type === 'matrix' && !holdsMatrix(band)) return status('Matrisi kaynağı olmayan bir veri bandına, grup bandına, rapor başlığına veya özetine koy.', true);
  edit(() => { el.box[0] = mm(round(x, GRID)); el.box[1] = mm(round(y, GRID)); band.elements.push(el); selection = [el]; selectedBand = null; });
}
const targetBand = () => selectedBand ?? (selection[0] && bandOf(selection[0])) ?? bandList().find(x => x.band.type === 'data')?.band ?? bandList()[0]?.band;

function fieldKind(path) { const [s, f] = path.split('.'); return doc.data[s]?.fields[f]?.type; }

const stage = $('stage');
stage.ondragover = e => { if ([...e.dataTransfer.types].includes('text/quavent')) e.preventDefault(); };
stage.ondrop = e => {
  const raw = e.dataTransfer.getData('text/quavent');
  if (!raw) return;
  e.preventDefault();
  const { type, field } = JSON.parse(raw), s = PX * zoom;
  // Alan, tablo hücresine bırakılırsa hücreye yazılır.
  const cell = field && type !== 'image' && e.target.closest?.('[data-cell]'), table = cell && [...views.keys()].find(v => v.type === 'table' && views.get(v).node.contains(cell));
  if (table) {
    const at = cell.dataset.cell.split(',').map(Number);
    return edit(() => { table.rows[at[0]].cells[at[1]].text = `{${field}}`; selection = [table]; selectedBand = null; activeCell = { name: table.name, at }; });
  }
  if (type === 'matrix' && !Object.values(doc.data).some(d => Object.keys(d.fields).length)) return status('Matris için önce veri yükle veya kaynak ekle.', true);
  const hit = bandList().find(({ band }) => { const r = views.get(band).node.getBoundingClientRect(); return e.clientY >= r.top && e.clientY < r.bottom; });
  if (!hit) return status('Nesneyi bir bandın üstüne bırak.', true);
  const r = views.get(hit.band).node.getBoundingClientRect();
  insert(create(type, field), hit.band, (e.clientX - r.left) / s, (e.clientY - r.top) / s);
  if (field && hit.band.type === 'data' && !hit.band.source) edit(() => { hit.band.source = field.split('.')[0]; });
};
stage.onpointerdown = e => { if (e.target === stage || e.target === $('paper')) { blurPanel(); select([]); } };

function renderPalette() {
  $('tools').replaceChildren(...Object.entries(TOOLS).map(([type, label]) => {
    const b = h('button', { draggable: true, onclick: () => addTool(type) }, say(label));
    b.ondragstart = e => e.dataTransfer.setData('text/quavent', JSON.stringify({ type }));
    return b;
  }));
  $('addBand').replaceChildren(h('option', { value: '' }, say('seç…')), ...Object.entries(BANDS).filter(([k]) => !k.startsWith('group')).map(([value, t]) => h('option', { value }, say(t))));
}
$('addBand').onchange = e => {
  const type = e.target.value;
  e.target.value = '';
  if (!type) return;
  edit(() => { const band = { type, name: uniqueName(say('Bant')), height: 10, elements: [] }; page().bands.push(band); selection = []; selectedBand = band; });
};

// ---- veri ------------------------------------------------------------------

function renderFields() {
  const open = new Set([...document.querySelectorAll('.source:not([open]) > summary')].map(s => s.textContent));
  $('fields').replaceChildren(...Object.entries(doc.data).map(([source, { fields }]) => {
    const box = h('details', { className: 'source', open: !open.has(source) }, h('summary', {}, source));
    for (const [name, f] of Object.entries(fields)) {
      const path = `${source}.${name}`, type = f.type === 'image' ? 'image' : 'text';
      const row = h('div', { className: 'field', draggable: true, tabIndex: 0, title: say('Sürükle veya çift tıkla') }, name, h('small', {}, say(TYPES[f.type])));
      row.ondragstart = e => e.dataTransfer.setData('text/quavent', JSON.stringify({ type, field: path }));
      row.ondblclick = () => insert(create(type, path), targetBand(), 5, 1);
      row.onkeydown = e => { if (e.key === 'Enter') row.ondblclick(); };
      box.append(row);
    }
    box.append(h('button', { onclick: () => addField(source) }, say('Alan ekle')));
    return box;
  }));
  if (!Object.keys(doc.data).length) $('fields').replaceChildren(h('p', { className: 'hint' }, say('Henüz alan yok. Veri yükle veya kaynak ekle.')));
  $('dataInfo').textContent = say(data ? 'Önizleme: yüklenen veri' : 'Önizleme: otomatik örnek veri');
}
const validName = s => /^[^\s.{}()]+$/.test(s);
function ask(title, fields, done) {
  const form = h('form', { method: 'dialog' }), box = h('dialog', { className: 'ask' }, form);
  Object.assign(box.style, { width: '320px', height: 'fit-content', padding: '16px' });
  form.append(h('h2', {}, say(title)), ...fields.map(([label, input]) => row(label, input)),
    h('div', { className: 'buttons' }, h('button', { className: 'primary', value: 'ok' }, say('Ekle')), h('button', { type: 'button', onclick: () => box.close() }, say('Vazgeç'))));
  box.onclose = () => { box.remove(); if (box.returnValue === 'ok') done(); };
  document.body.append(box);
  box.showModal();
}
function addField(source) {
  const name = h('input', { required: true }), type = h('select', {}, ...Object.entries(TYPES).map(([value, t]) => h('option', { value }, say(t))));
  ask('Alan ekle', [['Ad', name], ['Tür', type]], () => {
    if (!validName(name.value) || doc.data[source].fields[name.value]) return status('Alan adı boş, kullanılmış veya geçersiz (boşluk, nokta ve parantez olamaz).', true);
    edit(() => { doc.data[source].fields[name.value] = { type: type.value }; });
  });
}
$('addSource').onclick = () => {
  const name = h('input', { required: true });
  ask('Veri kaynağı ekle', [['Ad', name]], () => {
    if (!validName(name.value) || doc.data[name.value]) return status('Kaynak adı boş, kullanılmış veya geçersiz.', true);
    edit(() => { doc.data[name.value] = { fields: {} }; });
  });
};

function inferType(values) {
  const v = values.filter(x => x !== null && x !== undefined);
  const all = f => v.length > 0 && v.every(f);
  if (all(Number.isInteger)) return 'integer';
  if (all(x => typeof x === 'number')) return 'number';
  if (all(x => typeof x === 'boolean')) return 'boolean';
  if (all(x => /^\d{4}-\d\d-\d\d(T\d\d:\d\d|$)/.test(x))) return 'datetime';
  if (all(x => /^(\/9j\/|iVBORw0|R0lGOD|Qk)[\w+/=]{60,}$/.test(x))) return 'image';
  return 'string';
}
const useData = text => setData(JSON.parse(text.replace(/^\uFEFF/, '')));
async function readData(file) {
  const bytes = new Uint8Array(await file.arrayBuffer());
  if (/\.json$/i.test(file.name)) return useData(new TextDecoder().decode(bytes));
  const tables = await Table.read(file.name, bytes), next = {};
  for (const [name, rows] of Object.entries(tables)) {
    // Sütunları rapordaki bir kaynağa uyuyorsa o kaynağın verisi sayılır.
    const columns = new Set(Object.keys(rows[0]));
    const match = Object.entries(doc.data).find(([s, d]) => !(s in next) && Object.keys(d.fields).length && Object.entries(d.fields).every(([n, f]) => columns.has(Table.clean(f.source ?? n))));
    next[match?.[0] ?? name] = match ? rows.map(r => ({ ...r, ...Object.fromEntries(Object.entries(match[1].fields).map(([n, f]) => [f.source ?? n, r[Table.clean(f.source ?? n)]])) })) : rows;
  }
  setData(next);
}
function setData(next) {
  const ok = next && !Array.isArray(next) && typeof next === 'object' && Object.values(next).every(r => Array.isArray(r) && r.every(x => x && typeof x === 'object' && !Array.isArray(x)));
  if (!ok) throw new Error('Veri şu biçimde olmalı: {"Kaynak": [{"Alan": "değer"}]}');
  data = next;
  const added = Object.keys(next).filter(s => !doc.data[s] && validName(s));
  edit(() => {
    for (const s of added) {
      const keys = [...new Set(next[s].flatMap(Object.keys))].filter(validName);
      doc.data[s] = { fields: Object.fromEntries(keys.map(k => [k, { type: inferType(next[s].map(r => r[k])) }])) };
    }
  });
  status(added.length ? say('Veri yüklendi, rapora eklenen kaynak: {0}', added.join(', ')) : 'Veri yüklendi.');
}

/** Veri yüklenmemişse önizleme için alan türlerine uygun uydurma satırlar. */
function sampleData() {
  const codes = {};
  for (const b of allBands()) for (const e of b.elements) if (e.type === 'barcode') { const m = /^\{([^{}]+)\}$/.exec(e.text); if (m) codes[m[1]] = e.kind; }
  const matrices = allBands().flatMap(b => b.elements.filter(e => e.type === 'matrix')), across = new Set(matrices.flatMap(m => (m.columns ?? []).map(a => a.by)));
  const grouped = new Set([...allBands().flatMap(b => (b.groups ?? []).map(g => g.by)), ...matrices.flatMap(m => m.rows.map(a => a.by))]);
  const digits = { ean13: '869000000001', ean8: '1234567', itf: '12345678', code39: 'ABC123', code128: 'ABC123' };
  const value = (path, name, type, i) => {
    const n = across.has(path) ? 1 + i % 3 : grouped.has(path) ? 1 + (i / 4 | 0) : i + 1;
    if (codes[path] in digits && type === 'string') return digits[codes[path]];
    return { string: `${name} ${n}`, integer: n, number: n * 1234.5, boolean: n % 2 === 0, datetime: `2026-01-${String(n).padStart(2, '0')}T09:30:00` }[type] ?? null;
  };
  return Object.fromEntries(Object.entries(doc.data).map(([s, { fields }]) =>
    [s, Array.from({ length: 12 }, (_, i) => Object.fromEntries(Object.entries(fields).map(([n, f]) => [f.source ?? n, value(`${s}.${n}`, n, f.type, i)])))]));
}

// ---- özellik paneli ---------------------------------------------------------

const blurPanel = () => document.activeElement?.closest?.('#right, #left') && document.activeElement.blur();
const row = (label, input) => h('label', { className: 'row' }, say(label), input);
function set(obj, key, value, fallback) { if (value === fallback || value === '' && fallback === undefined) delete obj[key]; else obj[key] = value; }

function num(label, get, put, { min = -Infinity, step = 0.5 } = {}) {
  const i = h('input', { type: 'number', step, value: get() ?? '' });
  i.onchange = () => { const v = i.value === '' ? NaN : +i.value; if (Number.isFinite(v) && v >= min) edit(() => put(mm(v))); else { i.value = get() ?? ''; status(say('{0}: geçerli bir sayı gir.', say(label)), true); } };
  return row(label, i);
}
function txt(label, get, put, { area = false, list } = {}) {
  const i = h(area ? 'textarea' : 'input', { value: get() ?? '' });
  if (list) i.setAttribute('list', list);
  i.onchange = () => edit(() => put(i.value));
  return row(label, i);
}
function pick(label, options, get, put) {
  const current = get() ?? '', i = h('select', {}, ...Object.entries(options).map(([value, t]) => h('option', { value, selected: value === current }, value === t ? t : say(t))));
  if (!(current in options)) i.prepend(h('option', { value: current, selected: true }, current || say('seç…')));
  i.onchange = () => edit(() => put(i.value));
  return row(label, i);
}
function check(label, get, put) {
  const i = h('input', { type: 'checkbox', checked: !!get() });
  i.onchange = () => edit(() => put(i.checked));
  return row(label, i);
}
function color(label, get, put) {
  const i = h('input', { type: 'color', value: (get() ?? '#000000').slice(0, 7).toLowerCase() });
  i.onchange = () => edit(() => put(i.value.toUpperCase()));
  return row(label, i);
}
/** Boş bırakılabilen renk. */
function optionalColor(label, o, key, usual) {
  return [check(label, () => o[key], v => { if (v) o[key] = usual; else delete o[key]; }), ...(o[key] ? [color('Renk', () => o[key], v => { o[key] = v; })] : [])];
}
function visiblePanel(o) {
  return [heading('Görünme koşulu'), txt('Koşul', () => o.visible, v => set(o, 'visible', v.trim())), h('p', { className: 'hint' }, say('Boşsa hep görünür. Örnek: {0}', exampleTest()))];
}
/** İpuçlarında rapordaki gerçek bir sayı alanı geçsin. */
function exampleTest() {
  const path = Object.entries(doc.data).flatMap(([s, d]) => Object.entries(d.fields).filter(([, f]) => f.type === 'number' || f.type === 'integer').map(([f]) => `${s}.${f}`))[0];
  return `${path ?? 'Odeme.Tutar'} > 0`;
}
function conditionPanel(el) {
  const list = el.conditions ?? [], out = [heading('Koşullu biçim')];
  for (const c of list) {
    const bold = () => c.font?.bold;
    out.push(h('div', { className: 'card' }, txt('Koşul', () => c.if, v => { if (v.trim()) c.if = v.trim(); }),
      ...optionalColor('Yazı rengi', c, 'color', '#B3261E'), ...optionalColor('Zemin', c, 'fill', '#FFF2B3'),
      check('Kalın', bold, v => { if (v) c.font = { ...(el.font ?? defaultsText().font), bold: true }; else delete c.font; }), check('Gizle', () => c.hide, v => set(c, 'hide', v, false)),
      buttons(['Kaldır', () => edit(() => { list.splice(list.indexOf(c), 1); if (!list.length) delete el.conditions; }), { className: 'danger' }])));
  }
  out.push(buttons(['Koşul ekle', () => edit(() => { (el.conditions ??= []).push({ if: exampleTest().replace('>', '<'), color: '#B3261E' }); })]));
  if (list.length > 1) out.push(h('p', { className: 'hint' }, say('İlk doğru koşul uygulanır.')));
  return out;
}
const buttons = (...list) => h('div', { className: 'buttons' }, ...list.map(([t, onclick, props]) => h('button', { onclick, ...props }, say(t))));
const pair = (...c) => h('div', { className: 'pair' }, ...c);
const heading = t => h('h3', {}, say(t));
const sources = () => Object.fromEntries(Object.keys(doc.data).map(s => [s, s]));
const fieldPaths = (source, type) => Object.fromEntries(Object.entries(doc.data).filter(([s]) => !source || s === source).flatMap(([s, d]) => Object.entries(d.fields).filter(([, f]) => !type || f.type === type).map(([f]) => [`${s}.${f}`, `${s}.${f}`])));

function rename(obj, name) {
  const taken = allBands().some(b => b !== obj && b.name === name || b.elements.some(e => e !== obj && e.name === name));
  if (!name.trim() || taken) return status('Bu ad boş veya kullanılıyor.', true);
  obj.name = name;
}

function renderPanel() {
  const panel = $('right'), scroll = panel.scrollTop;
  panel.replaceChildren(...(selection.length > 1 ? multiPanel() : selection.length ? elementPanel(selection[0]) : selectedBand ? bandPanel(selectedBand) : reportPanel()));
  panel.scrollTop = scroll;
}

function multiPanel() {
  const first = selection[0].box, each = f => () => edit(() => selection.forEach(e => { f(e.box, first); e.box = e.box.map(mm); }));
  return [h('h2', {}, say('{0} nesne seçili', selection.length)), h('p', { className: 'hint' }, say('İlk seçilene göre:')),
    heading('Hizala'), buttons(['Sol', each((b, f) => { b[0] = f[0]; })], ['Orta', each((b, f) => { b[0] = f[0] + (f[2] - b[2]) / 2; })], ['Sağ', each((b, f) => { b[0] = f[0] + f[2] - b[2]; })], ['Üst', each((b, f) => { b[1] = f[1]; })], ['Alt', each((b, f) => { b[1] = f[1] + f[3] - b[3]; })]),
    heading('Boyut'), buttons(['Aynı genişlik', each((b, f) => { b[2] = f[2]; })], ['Aynı yükseklik', each((b, f) => { b[3] = f[3]; })]),
    buttons(['Çoğalt', duplicate], ['Sil', removeSelected, { className: 'danger' }])];
}

function fontPanel(el, fallback) {
  const f = () => el.font ?? fallback, change = (k, v) => { el.font = { ...f() }; set(el.font, k, v, false); };
  const toggle = (k, t, title) => h('button', { title: say(title), 'aria-pressed': !!f()[k], onclick: () => edit(() => change(k, !f()[k])) }, say(t));
  const names = h('datalist', { id: 'fonts' }, ...['Arial', 'Times New Roman', 'Courier New'].map(value => h('option', { value })));
  return [heading('Yazı'), names, txt('Yazı tipi', () => f().family, v => v.trim() && change('family', v.trim()), { list: 'fonts' }),
    num('Punto', () => f().size, v => change('size', v), { min: 1 }),
    h('div', { className: 'buttons' }, toggle('bold', 'K', 'Kalın'), toggle('italic', 'İ', 'İtalik'), toggle('underline', 'A̲', 'Altı çizili'), toggle('strikeout', 'S̶', 'Üstü çizili'))];
}

function borderPanel(o) {
  const names = { top: 'Üst', right: 'Sağ', bottom: 'Alt', left: 'Sol' }, sides = o.border?.sides ?? [];
  const toggle = s => edit(() => { const next = sides.includes(s) ? sides.filter(x => x !== s) : [...sides, s]; if (next.length) o.border = { color: '#000000', width: 0.26, ...o.border, sides: next }; else delete o.border; });
  return [heading('Kenarlık'), buttons(...Object.entries(names).map(([s, t]) => [t, () => toggle(s), { 'aria-pressed': sides.includes(s) }])),
    ...(o.border ? [color('Renk', () => o.border.color, v => { o.border.color = v; }), num('Kalınlık', () => o.border.width, v => { o.border.width = v; }, { min: 0.01, step: 0.1 })] : [])];
}

function elementPanel(el) {
  const out = [h('h2', {}, say(TOOLS[el.type])), txt('Ad', () => el.name, v => rename(el, v))], d = defaultsText();
  if (el.type === 'text') {
    out.push(...textPanel(el, bandOf(el)).toSpliced(-1, 0, check('Büyüyebilir', () => el.canGrow, v => set(el, 'canGrow', v, false)), check('Alta kaydır', () => el.wrap !== false, v => set(el, 'wrap', v, true))));
  } else if (el.type === 'table') out.push(...tablePanel(el));
  else if (el.type === 'matrix') out.push(...matrixPanel(el));
  else if (el.type === 'image') {
    out.push(pick('Alan', { '': '(dosyadan)', ...fieldPaths(null, 'image') }, () => el.field, v => set(el, 'field', v)),
      ...(el.field ? [] : [buttons([el.asset ? 'Resmi değiştir' : 'Resim seç', () => chooseImage(el)])]),
      pick('Sığdırma', { contain: 'Orantılı', fill: 'Kutuyu doldur', auto: 'Doğal boyut', none: 'Kırp', center: 'Ortala ve kırp' }, () => el.fit, v => { el.fit = v; }));
  } else if (el.type === 'shape') {
    out.push(pick('Şekil', { rectangle: 'Dikdörtgen', ellipse: 'Elips' }, () => el.shape, v => { el.shape = v; }),
      color('Renk', () => el.stroke.color, v => { el.stroke.color = v; }), num('Kalınlık', () => el.stroke.width, v => { el.stroke.width = v; }, { min: 0.01, step: 0.1 }));
  } else {
    out.push(pick('Tür', CODES, () => el.kind, v => { el.kind = v; if (v !== 'qr') delete el.ecc; }), txt('İçerik', () => el.text, v => { el.text = v; }), insertField(el),
      check('Kutuya sığdır', () => el.module === undefined, v => { if (v) delete el.module; else el.module = el.kind === 'qr' ? 0.5927 : 0.3387; }),
      ...(el.module === undefined ? [] : [num('Çizgi (mm)', () => el.module, v => { el.module = v; }, { min: 0.05, step: 0.01 })]),
      check('Yazıyı göster', () => el.showText !== false, v => set(el, 'showText', v, true)), color('Renk', () => el.color, v => set(el, 'color', v, '#000000')), ...fontPanel(el, d.font));
  }
  const at = (label, i, min) => num(label, () => el.box[i], v => { el.box[i] = v; if (el.type === 'table') fitTable(el); }, { min });
  out.push(heading('Konum ve boyut (mm)'), pair(at('Sol', 0), at('Üst', 1), at('En', 2, 0.1), at('Boy', 3, 0.1)));
  if (!['shape', 'table', 'matrix'].includes(el.type)) out.push(...borderPanel(el));
  out.push(...visiblePanel(el));
  out.push(buttons(['Öne al', () => order(el, 1)], ['Arkaya al', () => order(el, -1)], ['Çoğalt', duplicate], ['Sil', removeSelected, { className: 'danger' }]));
  return out;
}
/** Metnin ve tablo hücresinin ortak ayarları. */
function textPanel(o, band) {
  const font = defaultsText().font;
  return [txt('Metin', () => o.text, v => { o.text = v; }, { area: true }), insertField(o, band),
    txt('Biçim', () => o.format, v => set(o, 'format', v)), h('p', { className: 'hint' }, say('Örnek: #,##0.00  ·  dd.MM.yyyy  ·  d MMMM yyyy dddd')),
    h('p', { className: 'hint' }, say("Hesap: {if(S.Not >= 50, 'Geçti', 'Kaldı')}")),
    pick('Yatay', { left: 'Sola', center: 'Ortaya', right: 'Sağa', justify: 'İki yana' }, () => o.align ?? 'left', v => set(o, 'align', v, 'left')),
    pick('Dikey', { top: 'Üste', middle: 'Ortaya', bottom: 'Alta' }, () => o.valign ?? 'top', v => set(o, 'valign', v, 'top')),
    color('Renk', () => o.color, v => set(o, 'color', v, '#000000')), ...optionalColor('Zemin', o, 'fill', '#F1F5F5'), ...fontPanel(o, font), h('div', {}, ...conditionPanel(o))];
}

function tablePanel(el) {
  const at = cellOf(el), [r, c] = at ?? [el.rows.length - 1, el.columns.length - 1], row = el.rows[r], like = cell => { const { text, colSpan, rowSpan, conditions, ...look } = structuredClone(cell); return { text: '', ...look }; };
  const change = f => () => edit(() => { f(); measureTable(el); });
  const move = (nr, nc) => { activeCell = { name: el.name, at: [Math.max(0, nr), Math.max(0, nc)] }; };
  const out = [buttons(['Satır ekle', change(() => { el.rows.splice(r + 1, 0, { ...structuredClone(row), cells: row.cells.map(like) }); move(r + 1, c); })], ['Sütun ekle', change(() => { el.columns.splice(c + 1, 0, el.columns[c]); el.rows.forEach(x => x.cells.splice(c + 1, 0, like(x.cells[c]))); move(r, c + 1); })]),
    buttons(['Satırı sil', () => { if (el.rows.length < 2) return status('Tabloda en az bir satır ve sütun kalmalı.', true); change(() => { el.rows.splice(r, 1); move(r - 1, c); })(); }], ['Sütunu sil', () => { if (el.columns.length < 2) return status('Tabloda en az bir satır ve sütun kalmalı.', true); change(() => { el.columns.splice(c, 1); el.rows.forEach(x => x.cells.splice(c, 1)); move(r, c - 1); })(); }])];
  if (!at) return [...out, h('p', { className: 'hint' }, say('Ayarlarını değiştirmek için bir hücreye tıkla.'))];
  const cell = row.cells[c], span = (label, key, max) => num(label, () => cell[key] ?? 1, v => set(cell, key, Math.min(max, Math.round(v)), 1), { min: 1, step: 1 });
  return [...out, heading(say('Hücre: {0}. satır, {1}. sütun', r + 1, c + 1)), num('Sütun genişliği', () => el.columns[c], v => { el.columns[c] = v; measureTable(el); }, { min: 1 }), num('Satır yüksekliği', () => row.height, v => { row.height = v; measureTable(el); }, { min: 1 }),
    check('Satır büyüyebilir', () => row.canGrow, v => set(row, 'canGrow', v, false)), span('Sütun birleştir', 'colSpan', el.columns.length - c), span('Satır birleştir', 'rowSpan', el.rows.length - r),
    ...textPanel(cell, bandOf(el)), ...borderPanel(cell)];
}

const FUNCTIONS = { sum: 'Toplam', avg: 'Ortalama', min: 'En az', max: 'En çok', count: 'Adet' };
function matrixPanel(el) {
  const fields = fieldPaths(el.source), out = [pick('Kaynak', sources(), () => el.source, v => { if (Object.keys(doc.data[v].fields).length) Object.assign(el, matrixFields(v)); })];
  const list = (title, key, least) => {
    const items = el[key] ?? [];
    out.push(heading(title));
    for (const a of items) {
      out.push(h('div', { className: 'card' }, pick('Alan', a.by in fields ? fields : { ...fields, [a.by]: a.by }, () => a.by, v => { if (a.title === a.by.split('.')[1]) a.title = v.split('.')[1]; a.by = v; }), txt('İfade', () => a.by, v => { if (v.trim()) a.by = v.trim(); }),
        ...(key === 'rows' ? [txt('Başlık', () => a.title, v => set(a, 'title', v))] : []), pick('Sıra', { ...ORDERS, none: 'Veri sırası' }, () => a.order ?? 'ascending', v => set(a, 'order', v, 'ascending')),
        txt('Biçim', () => a.format, v => set(a, 'format', v)), txt('Toplam adı', () => a.total, v => set(a, 'total', v)),
        ...(items.length > least ? [buttons(['Kaldır', () => edit(() => { items.splice(items.indexOf(a), 1); }), { className: 'danger' }])] : [])));
    }
    out.push(pick('Alan ekle', { '': 'alan seç…', ...fields }, () => '', v => { if (v) (el[key] ??= []).push({ by: v, ...(key === 'rows' && { title: v.split('.')[1] }) }); }));
  };
  list('Satır alanları', 'rows', 1);
  list('Sütun alanları', 'columns', 0);
  out.push(h('p', { className: 'hint' }, say('Toplam adı boşsa o toplam basılmaz. Aya göre gruplamak için ifadeye month(...) yaz.')), heading('Değerler'));
  for (const v of el.values) {
    const m = /^\{(sum|avg|min|max|count)\((.+)\)\}$/.exec(v.text), write = (f, path) => { v.text = `{${f}(${path})}`; };
    out.push(h('div', { className: 'card' }, ...(m ? [pick('İşlem', FUNCTIONS, () => m[1], f => write(f, m[2])), pick('Alan', { ...(m[2] in fields ? {} : { [m[2]]: m[2] }), ...fields }, () => m[2], p => write(m[1], p))] : []),
      txt('İçerik', () => v.text, t => { if (t.trim()) v.text = t; }), txt('Başlık', () => v.title, t => set(v, 'title', t)), txt('Biçim', () => v.format, t => set(v, 'format', t)), ...conditionPanel(v),
      ...(el.values.length > 1 ? [buttons(['Kaldır', () => edit(() => { el.values.splice(el.values.indexOf(v), 1); }), { className: 'danger' }])] : [])));
  }
  out.push(pick('Değer ekle', { '': 'alan seç…', ...fields }, () => '', p => { if (p) el.values.push({ text: ['number', 'integer'].includes(fieldKind(p)) ? `{sum(${p})}` : `{count(${p})}`, title: p.split('.')[1] }); }));
  const sides = ['top', 'right', 'bottom', 'left'];
  for (const [key, title] of [['header', 'Başlık hücreleri'], ['cell', 'Değer hücreleri'], ['total', 'Toplam hücreleri']]) {
    const o = el[key] ?? {}, put = f => v => { el[key] ??= o; f(v); };
    out.push(heading(title), check('Kalın', () => o.font?.bold, put(v => { o.font = { ...(o.font ?? defaultsText().font) }; set(o.font, 'bold', v, false); })), num('Punto', () => (o.font ?? defaultsText().font).size, put(v => { o.font = { ...(o.font ?? defaultsText().font), size: v }; }), { min: 1 }),
      check('Zemin', () => o.fill, put(v => set(o, 'fill', v ? '#E6EEEE' : ''))), ...(o.fill ? [color('Renk', () => o.fill, put(v => { o.fill = v; }))] : []),
      ...(key === 'total' ? [] : [pick('Yatay', { left: 'Sola', center: 'Ortaya', right: 'Sağa' }, () => o.align ?? 'left', put(v => set(o, 'align', v, 'left'))), check('Kenarlık', () => o.border, put(v => { if (v) o.border = { color: '#93A3A9', width: 0.26, sides }; else delete o.border; }))]));
  }
  out.push(num('Satır yüksekliği', () => el.rowHeight ?? 6, v => { el.rowHeight = v; }, { min: 1 }), h('p', { className: 'hint' }, say('Satır ve sütunlar PDF basılırken veriden oluşur; sütun genişlikleri içeriğe göre ayarlanır.')));
  return out;
}

function insertField(el, band = bandOf(el)) {
  const source = Object.keys(doc.data), totals = {};
  if (['groupHeader', 'groupFooter', 'reportTitle', 'reportSummary', 'columnFooter', 'pageFooter'].includes(band?.type)) {
    for (const s of source) { totals[`count(${s})`] = say('Adet: {0}', s); for (const [f, { type }] of Object.entries(doc.data[s].fields)) if (type === 'number' || type === 'integer') totals[`sum(${s}.${f})`] = say('Toplam: {0}', `${s}.${f}`); }
  }
  const options = { '': 'seç…', ...fieldPaths(), ...totals, 'page.number': 'Sayfa numarası', 'page.total': 'Toplam sayfa', ...(band?.type === 'data' && { 'row.number': 'Satır numarası' }) };
  return pick('Alan ekle', options, () => '', v => { if (v) el.text = el.type === 'barcode' || el.text === say('Metin') ? `{${v}}` : el.text + `{${v}}`; });
}
function order(el, dir) {
  edit(() => { const list = bandOf(el).elements, i = list.indexOf(el), j = i + dir; if (j >= 0 && j < list.length) [list[i], list[j]] = [list[j], list[i]]; });
}

function bandPanel(band) {
  const item = bandList().find(x => x.band === band);
  const out = [h('h2', {}, say('{0} bandı', say(BANDS[band.type]))), txt('Ad', () => band.name, v => rename(band, v)), num('Yükseklik', () => band.height, v => { band.height = v; }, { min: 0 }),
    check('Büyüyebilir', () => band.canGrow, v => set(band, 'canGrow', v, false)), check('Küçülebilir', () => band.canShrink, v => set(band, 'canShrink', v, false))];
  if (band.type === 'data') {
    const used = () => band.sort?.length || band.groups?.length;
    out.push(pick('Kaynak', { '': '(yok, bir kez bas)', ...sources() }, () => band.source, v => { if (used()) return status('Kaynağı değiştirmek için önce sıralama ve grupları kaldır.', true); set(band, 'source', v); }),
      num('Sütun', () => band.columns ?? 1, v => set(band, 'columns', Math.round(v), 1), { min: 1, step: 1 }));
    if (band.source) out.push(...groupPanel(band), ...sortPanel(band));
  }
  if (item?.group) out.push(...groupOptions(item.group));
  out.push(...optionalColor('Zemin', band, 'fill', '#F1F5F5'), ...borderPanel(band), ...visiblePanel(band), buttons(['Bandı sil', () => edit(() => { item.remove(); selectedBand = null; }), { className: 'danger' }]));
  return out;
}
const ORDERS = { ascending: 'Artan', descending: 'Azalan', none: 'Sıralama' };
function groupOptions(g) {
  return [heading(say('Grup: {0}', g.by)), pick('Sıra', { ...ORDERS, none: 'Veri sırası' }, () => g.order ?? 'ascending', v => set(g, 'order', v, 'ascending')),
    check('Yeni sayfada', () => g.newPage, v => set(g, 'newPage', v, false)), check('Başlığı yinele', () => g.repeatHeader, v => set(g, 'repeatHeader', v, false)),
    check('Veriyle birlikte', () => g.keepWithData, v => set(g, 'keepWithData', v, false))];
}
function groupPanel(band) {
  const out = [heading('Gruplar')], groups = band.groups ?? [];
  const make = (type, t) => ({ type, name: uniqueName(say(type === 'groupHeader' ? 'GrupBasligi' : 'GrupAlti')), height: 8, elements: [{ type: 'text', name: uniqueName(say('Metin')), box: [0, 1, 80, 6], text: t, font: { ...defaultsText().font, bold: true } }] });
  for (const g of groups) {
    const card = h('div', { className: 'card' }, ...groupOptions(g));
    const missing = [['header', 'groupHeader', 'Başlık ekle', `{${g.by}}`], ['footer', 'groupFooter', 'Alt bant ekle', say('Adet: {0}', `{count(${band.source})}`)]].filter(([k]) => !g[k]);
    card.append(buttons(...missing.map(([k, type, t, text]) => [t, () => edit(() => { g[k] = make(type, text); })]),
      ['Grubu kaldır', () => edit(() => { groups.splice(groups.indexOf(g), 1); if (!groups.length) delete band.groups; }), { className: 'danger' }]));
    out.push(card);
  }
  out.push(pick('Grup ekle', { '': 'alan seç…', ...fieldPaths(band.source) }, () => '', v => {
    if (!v) return;
    const g = { by: v };
    (band.groups ??= []).push(g);
    g.header = make('groupHeader', `{${v}}`);
    g.footer = make('groupFooter', say('Adet: {0}', `{count(${band.source})}`));
  }));
  return out;
}
function sortPanel(band) {
  const list = band.sort ?? [], out = [heading('Sıralama')];
  for (const s of list) out.push(h('div', { className: 'card' }, h('strong', {}, s.by), check('Azalan', () => s.descending, v => { s.descending = v; }), buttons(['Kaldır', () => edit(() => { list.splice(list.indexOf(s), 1); if (!list.length) delete band.sort; })])));
  out.push(pick('Alan ekle', { '': 'alan seç…', ...fieldPaths(band.source) }, () => '', v => { if (v) (band.sort ??= []).push({ by: v, descending: false }); }));
  return out;
}

function reportPanel() {
  const p = page(), sizes = { '210,297': 'A4 dikey', '297,210': 'A4 yatay', '148,210': 'A5 dikey', '210,148': 'A5 yatay' }, side = (t, i) => num(t, () => p.margins[i], v => { p.margins[i] = v; }, { min: 0 });
  const out = [h('h2', {}, say('Rapor')), txt('Ad', () => doc.name, v => { if (v.trim()) doc.name = v.trim(); })];
  if (doc.pages.length > 1) out.push(row('Sayfa', h('select', { onchange: e => { pageIndex = +e.target.value; select([]); } }, ...doc.pages.map((x, i) => h('option', { value: i, selected: i === pageIndex }, x.name)))));
  out.push(heading('Kâğıt (mm)'), pick('Boyut', sizes, () => p.size.join(), v => { p.size = v.split(',').map(Number); }),
    pair(num('En', () => p.size[0], v => { p.size[0] = v; }, { min: 10 }), num('Boy', () => p.size[1], v => { p.size[1] = v; }, { min: 10 })),
    heading('Kenar boşluğu (mm)'), pair(side('Üst', 0), side('Alt', 2), side('Sol', 3), side('Sağ', 1)),
    heading('Sayılar ve tarihler'), pick('Ay ve gün adları', { tr: 'Türkçe', en: 'English' }, () => doc.language ?? 'en', v => { doc.language = v; }), pick('Ayraçlar', { ',.': '1.234,50', '.,': '1,234.50' }, () => (doc.numbers?.decimal ?? '.') + (doc.numbers?.group ?? ','), v => { doc.numbers = { decimal: v[0], group: v[1] }; }));
  out.push(heading('Yazı tipleri'), h('p', { className: 'hint' }, say('Arial, Times New Roman ve Courier New hazır gelir. Başkasını kullanacaksan dosyasını yükle; sayfa kapanana kadar geçerlidir.')),
    buttons(['TTF yükle', () => pickFile('.ttf', guard(async f => { await Engine.addFont(new Uint8Array(await f.arrayBuffer())); status(say('{0} yüklendi.', f.name)); }))]));
  const unused = Object.entries(doc.data).flatMap(([s, d]) => Object.keys(d.fields).map(f => [s, f])), body = JSON.stringify(doc.pages);
  const used = (s, f) => new RegExp(`(?<![\\p{L}\\p{N}_.])${`${s}.${f}`.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}(?![\\p{L}\\p{N}_])`, 'u').test(body);
  const removable = Object.fromEntries(unused.filter(([s, f]) => !used(s, f)).map(([s, f]) => [`${s}.${f}`, `${s}.${f}`]));
  if (Object.keys(removable).length) out.push(heading('Veri'), pick('Alan sil', { '': 'kullanılmayan…', ...removable }, () => '', v => { const [s, f] = v.split('.'); if (f) delete doc.data[s].fields[f]; }));
  out.push(h('p', { className: 'hint' }, say('Nesneye veya banda tıklayınca ayarları burada çıkar. Shift ile birden çok nesne seçilir, Alt ile ızgara kapanır.')));
  return out;
}

// ---- otomatik taslak ----------------------------------------------------------
// Kaydedilmemiş rapor bu tarayıcıda saklanır. Yüklenen veri (kişisel bilgi olabilir) taslağa girmez.

const Drafts = (() => {
  let opening = null, id = String(Math.random());
  try { id = sessionStorage.getItem('rapido.tab') ?? id; sessionStorage.setItem('rapido.tab', id); } catch { /* depolama kapalı olabilir */ }
  const open = () => opening ??= new Promise((ok, no) => {
    const r = indexedDB.open('rapido', 1);
    r.onupgradeneeded = () => r.result.createObjectStore('drafts', { keyPath: 'id' });
    r.onsuccess = () => ok(r.result); r.onerror = () => no(r.error);
  });
  const run = async (mode, work) => {
    const store = (await open()).transaction('drafts', mode).objectStore('drafts');
    return new Promise((ok, no) => { const r = work(store); r.onsuccess = () => ok(r.result); r.onerror = () => no(r.error); });
  };
  return {
    save: draft => run('readwrite', s => s.put({ ...draft, id })),
    remove: (key = id) => run('readwrite', s => s.delete(key)),
    async newest() {
      const list = (await run('readonly', s => s.getAll())).sort((a, b) => b.time - a.time), old = Date.now() - 30 * 864e5;
      for (const d of list) if (d.time < old) await this.remove(d.id);
      return list.find(d => d.time >= old);
    },
  };
})();
let draftTimer = 0, draftStored = false;
function keepDraft(dirty) {
  clearTimeout(draftTimer);
  if (!dirty && !draftStored) return;
  draftTimer = setTimeout(() => {
    draftStored = dirty;
    (dirty ? Drafts.save({ time: Date.now(), name: fileName || doc.name, report: serialize() }) : Drafts.remove()).catch(() => {});
  }, dirty ? 800 : 0);
}
async function offerDraft() {
  const draft = await Drafts.newest().catch(() => null);
  if (!draft) return;
  const close = () => { $('draft').hidden = true; };
  $('draftText').textContent = say('Kaydedilmemiş çalışman duruyor: {0} ({1})', draft.name, new Date(draft.time).toLocaleString(language));
  $('draftRestore').onclick = guard(async () => {
    if (!confirmLoss()) return;
    load(draft.report, draft.name.endsWith('.qrpt') ? draft.name : '');
    fileHandle = null; savedState = '';
    close(); render();
    await Drafts.remove(draft.id).catch(() => {});
    status('Taslak geri yüklendi. Kaydetmeyi unutma.');
  });
  $('draftDelete').onclick = guard(async () => { close(); await Drafts.remove(draft.id); });
  $('draft').hidden = false;
}

// ---- komutlar ----------------------------------------------------------------

function removeSelected() {
  edit(() => { for (const el of selection) { const list = bandOf(el).elements; list.splice(list.indexOf(el), 1); } selection = []; });
}
function pasteInto(items, offset) {
  edit(() => {
    const added = items.map(({ el, band }) => {
      const copy = structuredClone(el), target = allBands().find(b => b.name === band && bandList().some(x => x.band === b)) ?? targetBand();
      copy.name = uniqueName(el.name.replace(/\d+$/, '') || say('Nesne'));
      copy.box[0] = mm(copy.box[0] + offset); copy.box[1] = mm(copy.box[1] + offset);
      target.elements.push(copy);
      return copy;
    });
    selection = added; selectedBand = null;
  });
}
const copied = () => selection.map(el => ({ el: structuredClone(el), band: bandOf(el).name }));
function duplicate() { pasteInto(copied(), 2); }

function pickFile(accept, done) {
  const i = $('file');
  i.accept = accept; i.value = '';
  i.onchange = () => i.files[0] && done(i.files[0]);
  i.click();
}
const guard = f => async (...a) => { try { await f(...a); } catch (e) { if (e.name !== 'AbortError') status(e.message, true); } };
const PICKER = { types: [{ description: 'Rapido raporu', accept: { 'application/json': ['.qrpt'] } }] };
const confirmLoss = () => snapshot() === savedState || confirm(say('Kaydedilmemiş değişiklikler silinecek. Devam edilsin mi?'));

const openFile = guard(async () => {
  if (!confirmLoss()) return;
  const use = async (file, handle) => { load(await file.text(), file.name); fileHandle = handle; data = null; render(); status(say('{0} açıldı.', file.name)); };
  if (window.showOpenFilePicker) { const [handle] = await showOpenFilePicker(PICKER); await use(await handle.getFile(), handle); }
  else pickFile('.qrpt', guard(f => use(f, null)));
});
/** FastReport raporunu dönüştürücüden geçirip açar; asıl dosyaya dokunulmaz. */
const importFile = () => pickFile('.frx', guard(async file => {
  if (!confirmLoss()) return;
  status(say('{0} dönüştürülüyor…', file.name));
  const name = file.name.replace(/\.frx$/i, '');
  const result = await Engine.importFrx(new Uint8Array(await file.arrayBuffer()), name).catch(e => { throw new Error(say('{0} içeri aktarılamadı: {1}', file.name, say(e.message))); });
  load(result.report, name + '.qrpt');
  fileHandle = null; data = null; savedState = '';
  render();
  const manual = result.issues.filter(i => i.manual);
  status(say(manual.length ? '{0} içeri aktarıldı. {1} konu elle düzeltilmeli.' : '{0} içeri aktarıldı. Kaydetmeyi unutma.', file.name, manual.length));
  if (result.issues.length) showIssues(file.name, manual, result.issues.filter(i => !i.manual));
}));
function showIssues(name, manual, info) {
  const list = items => h('ul', {}, ...items.map(i => h('li', {}, i.text)));
  const box = h('dialog', { className: 'issues' }, h('h2', {}, say('{0} içeri aktarıldı', name)),
    ...(manual.length ? [h('h3', {}, say('Çevrilemeyen, elle düzeltmen gerekenler')), list(manual)] : []),
    ...(info.length ? [h('h3', {}, say('Bilgi')), list(info)] : []),
    h('div', { className: 'buttons' }, h('button', { className: 'primary', onclick: () => box.close() }, say('Tamam'))));
  box.onclose = () => box.remove();
  document.body.append(box);
  box.showModal();
}
const saveFile = guard(async () => {
  blurPanel();
  const text = serialize(), name = fileName || doc.name.replace(/[\\/:*?"<>|]/g, '_') + '.qrpt';
  if (window.showSaveFilePicker) {
    fileHandle ??= await showSaveFilePicker({ ...PICKER, suggestedName: name });
    const out = await fileHandle.createWritable();
    await out.write(text); await out.close();
    fileName = fileHandle.name;
  } else {
    const url = URL.createObjectURL(new Blob([text], { type: 'application/json' }));
    h('a', { href: url, download: name }).click();
    setTimeout(() => URL.revokeObjectURL(url), 10000);
    fileName = name;
  }
  savedState = snapshot();
  render();
  status(say('{0} kaydedildi.', fileName));
});

const chooseImage = el => pickFile('image/png,image/jpeg,image/gif,image/bmp', guard(async file => {
  if (!['image/png', 'image/jpeg', 'image/gif', 'image/bmp'].includes(file.type)) throw new Error('PNG, JPEG, GIF veya BMP seç.');
  const bytes = new Uint8Array(await file.arrayBuffer());
  const hash = [...new Uint8Array(await crypto.subtle.digest('SHA-256', bytes))].slice(0, 6).map(b => b.toString(16).padStart(2, '0')).join('');
  const url = await new Promise((ok, no) => { const r = new FileReader(); r.onload = () => ok(r.result); r.onerror = () => no(r.error); r.readAsDataURL(file); });
  assets['img-' + hash] = { type: file.type, data: url.slice(url.indexOf(',') + 1) };
  edit(() => { el.asset = 'img-' + hash; });
}));

let pdfUrl = null;
const preview = guard(async () => {
  blurPanel();
  status('PDF hazırlanıyor…');
  $('preview').disabled = true;
  try {
    const result = await Engine.render(serialize(), JSON.stringify(data ?? sampleData()), usedFonts()).catch(e => { throw new Error(say('PDF basılamadı: {0}', say(e.message))); });
    if (pdfUrl) URL.revokeObjectURL(pdfUrl);
    pdfUrl = URL.createObjectURL(new Blob([result.pdf], { type: 'application/pdf' }));
    $('pdf').src = pdfUrl;
    $('download').href = pdfUrl; $('download').download = doc.name + '.pdf';
    $('viewerInfo').textContent = say(data ? 'yüklenen veriyle' : 'otomatik örnek veriyle');
    $('warnings').replaceChildren(...result.warnings.map(w => h('li', {}, w)));
    $('viewer').showModal();
    status(result.warnings.length ? say('PDF hazır, {0} uyarı var.', result.warnings.length) : 'PDF hazır.');
  } finally { $('preview').disabled = false; }
});

function status(text, error = false) { $('status').textContent = say(text); $('status').className = error ? 'error' : ''; }
function setZoom(z) { zoom = Math.min(4, Math.max(0.25, z)); render(); }
function fit() { setZoom(Math.min(1.5, Math.floor((stage.clientWidth - 184) / (page().size[0] * PX) * 20) / 20)); }

$('new').onclick = () => { if (confirmLoss()) { load(JSON.stringify(blank()), ''); fileHandle = null; data = null; render(); status('Yeni rapor.'); } };
$('open').onclick = openFile;
$('import').onclick = importFile;
$('save').onclick = saveFile;
$('undo').onclick = () => travel(undo, redo);
$('redo').onclick = () => travel(redo, undo);
$('zoomIn').onclick = () => setZoom(zoom + 0.1);
$('zoomOut').onclick = () => setZoom(zoom - 0.1);
$('preview').onclick = preview;
$('closeViewer').onclick = () => $('viewer').close();
$('loadData').onclick = () => pickFile('.xlsx,.csv,.txt,.json', guard(readData));
addEventListener('beforeunload', e => { if (snapshot() !== savedState) e.preventDefault(); });

addEventListener('keydown', e => {
  const key = e.key.toLowerCase(), ctrl = e.ctrlKey || e.metaKey;
  if (document.querySelector('dialog[open]')) return;
  if (ctrl && key === 's') { e.preventDefault(); return saveFile(); }
  if (ctrl && key === 'o') { e.preventDefault(); return openFile(); }
  if (e.key === 'F5') { e.preventDefault(); return preview(); }
  if (e.target.closest('input, textarea, select')) return;
  if (ctrl && (key === 'y' || key === 'z' && e.shiftKey)) { e.preventDefault(); return travel(redo, undo); }
  if (ctrl && key === 'z') { e.preventDefault(); return travel(undo, redo); }
  if (ctrl && key === 'c' && selection.length) { clipboard = copied(); return; }
  if (ctrl && key === 'v' && clipboard.length) { e.preventDefault(); return pasteInto(clipboard, 2); }
  if (ctrl && key === 'd' && selection.length) { e.preventDefault(); return duplicate(); }
  if (ctrl && key === 'a') { e.preventDefault(); const b = targetBand(); return b && select([...b.elements]); }
  if (e.key === 'Escape') return select([]);
  if (!selection.length) return;
  if (e.key === 'Delete' || e.key === 'Backspace') { e.preventDefault(); return removeSelected(); }
  const step = e.shiftKey ? 5 : e.altKey ? 0.1 : GRID, move = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] }[e.key];
  if (move) { e.preventDefault(); edit(() => selection.forEach(el => { el.box[0] = mm(el.box[0] + move[0]); el.box[1] = mm(el.box[1] + move[1]); })); }
});

const WELCOME = 'Başlamak için bir rapor aç, .frx içeri aktar ya da veri yükleyip alanları sürükle.';
function setLanguage(next) {
  const untouched = !fileName && !undo.length && !redo.length; // boş raporun adları da yeni dile geçsin
  language = next;
  try { localStorage.setItem('rapido.language', next); } catch { /* depolama kapalı olabilir */ }
  $('language').value = next;
  translatePage();
  renderPalette();
  if (untouched) load(JSON.stringify(blank()), ''); else render();
  status(untouched ? WELCOME : '');
}
$('language').append(...Object.entries(LANGUAGES).map(([value, l]) => h('option', { value, selected: value === language }, l.name)));
$('language').onchange = e => setLanguage(e.target.value);

translatePage();
renderPalette();
load(JSON.stringify(blank()), '');
status(WELCOME);
offerDraft();

// Sitedeki "örnekle aç" bağlantısı: ?example
if (location.protocol.startsWith('http') && new URLSearchParams(location.search).has('example')) guard(async () => {
  const [name, rows] = language === 'tr' ? ['odeme-listesi.qrpt', 'odemeler.json'] : ['payments.qrpt', 'payments.json'];
  const [report, json] = await Promise.all([name, rows].map(async f => {
    const response = await fetch('examples/' + f);
    if (!response.ok) throw new Error(say('{0} indirilemedi ({1}).', f, response.status));
    return response.text();
  }));
  load(report, name);
  useData(json);
})();
