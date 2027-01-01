// SPDX-License-Identifier: MPL-2.0
// Tasarımcıyı derler: dist/web (siteye konacak klasör), dist/site (proje sayfasıyla birlikte) ve dist/rapido.html (tek dosya).
// Kullanım: node build.mjs
import { execFileSync } from 'node:child_process';
import { cpSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url)), web = join(here, 'web'), dist = join(here, '..', 'dist');
const target = process.env.CARGO_TARGET_DIR ?? join(here, 'wasm', 'target');
// Yayınlanan dosyada derleyen kişinin klasör yolları görünmesin.
const hide = [[homedir(), '~'], [join(here, '..'), '.']].map(([from, to]) => `--remap-path-prefix=${from}=${to}`).join('\x1f');
execFileSync('cargo', ['build', '--release', '--target', 'wasm32-unknown-unknown'], { cwd: join(here, 'wasm'), stdio: 'inherit', env: { ...process.env, CARGO_ENCODED_RUSTFLAGS: hide } });
const wasm = join(target, 'wasm32-unknown-unknown', 'release', 'quavent_web.wasm');

mkdirSync(dist, { recursive: true });
cpSync(web, join(dist, 'web'), { recursive: true });
cpSync(wasm, join(dist, 'web', 'quavent.wasm'));
for (const f of ['payments.qrpt', 'payments.json', 'odeme-listesi.qrpt', 'odemeler.json']) cpSync(join(here, '..', 'examples', f), join(dist, 'web', 'examples', f));

// dist/site: proje sayfası, altında /app/designer/
const site = join(dist, 'site');
cpSync(join(here, '..', 'site'), site, { recursive: true });
for (const f of ['designer.png', 'tasarimci.png']) cpSync(join(here, '..', 'docs', f), join(site, f));
cpSync(join(dist, 'web'), join(site, 'app', 'designer'), { recursive: true });

const text = f => readFileSync(join(web, f), 'utf8');
const files = [['quavent.wasm', wasm], ...readdirSync(join(web, 'fonts')).filter(f => f.endsWith('.ttf')).map(f => [`fonts/${f}`, join(web, 'fonts', f)])];
const embedded = files.map(([name, path]) => `<script type="text/plain" id="file:${name}">${readFileSync(path).toString('base64')}</script>`).join('\n');
const swap = (html, from, to) => { if (!html.includes(from)) throw new Error(`index.html içinde bulunamadı: ${from}`); return html.replace(from, () => to); };
let html = text('index.html');
// Tek dosyada ağ erişimi tümüyle kapalıdır.
html = html.replace(/content="default-src[^"]*"/, () => `content="default-src 'none'; script-src 'unsafe-inline' 'wasm-unsafe-eval'; style-src 'unsafe-inline'; img-src data: blob:; frame-src blob:"`);
html = swap(html, '<link rel="stylesheet" href="style.css">', `<style>\n${text('style.css')}</style>`);
html = swap(html, '<script src="i18n.js"></script>', `<script>\n${text('i18n.js')}</script>`);
html = swap(html, '<script src="engine.js"></script>', `${embedded}\n<script>\n${text('engine.js')}</script>`);
html = swap(html, '<script src="app.js"></script>', `<script>\n${text('app.js')}</script>`);
writeFileSync(join(dist, 'rapido.html'), html);
console.log('Hazır:', join(dist, 'web'), 've', join(dist, 'rapido.html'));
