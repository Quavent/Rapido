// SPDX-License-Identifier: MPL-2.0
// Üç paketi üretir; hiçbir yere göndermez.
// Kullanım: node packaging/pack.mjs <sürüm> <motor klasörü> <wasm dosyası> <çıktı klasörü>
// Motor klasörü: <rid>/<kütüphane>, örn. win-x64/quavent_engine.dll
import { execFileSync } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const [version, nativeDir, wasm, outDir] = process.argv.slice(2);
if (!/^\d+\.\d+\.\d+(-[0-9a-z.]+)?$/.test(version ?? '') || !outDir) { console.error('Kullanım: node packaging/pack.mjs <sürüm> <motor klasörü> <wasm> <çıktı>'); process.exit(2); }
const root = join(dirname(fileURLToPath(import.meta.url)), '..'), out = resolve(outDir), native = resolve(nativeDir);
const wheels = { 'win-x64': 'win_amd64', 'linux-x64': 'manylinux_2_17_x86_64', 'linux-arm64': 'manylinux_2_17_aarch64', 'osx-arm64': 'macosx_11_0_arm64', 'osx-x64': 'macosx_10_12_x86_64' };
const run = (cmd, args, options = {}) => execFileSync(cmd, args, { stdio: 'inherit', ...options });
const rids = readdirSync(native).filter(r => r in wheels);
if (!rids.length) throw new Error(`${native} içinde motor yok`);

/** Motora giren kütüphanelerin lisans metinleri. */
function notices() {
  const packages = new Map();
  for (const crate of ['designer/wasm', 'engine']) {
    const meta = JSON.parse(execFileSync('cargo', ['metadata', '--format-version', '1', '--locked'], { cwd: join(root, crate), maxBuffer: 1 << 28 }));
    for (const p of meta.packages) if (p.source) packages.set(`${p.name} ${p.version}`, p);
  }
  let text = 'Rapido includes the following third-party software.\n';
  for (const [title, p] of [...packages].sort()) {
    const dir = dirname(p.manifest_path), files = readdirSync(dir).filter(f => /^(licen[cs]e|copying|notice|unlicense)/i.test(f) && !/\.(rs|html)$/i.test(f)).sort();
    text += `\n${'='.repeat(78)}\n${title} (${p.license ?? 'see below'})${p.repository ? ` - ${p.repository}` : ''}\n`;
    for (const f of files) { try { text += `\n${readFileSync(join(dir, f), 'utf8').trim()}\n`; } catch { /* klasör olabilir */ } }
    if (!files.length) text += p.authors.length ? `Copyright ${p.authors.join(', ')}\n` : '';
  }
  for (const f of ['Arimo', 'Tinos', 'Cousine']) text += `\n${'='.repeat(78)}\n${f} fonts\n\n${readFileSync(join(root, 'designer/web/fonts', `${f}-OFL.txt`), 'utf8').trim()}\n`;
  return text.replaceAll('\r\n', '\n');
}
const text = notices(), license = join(root, 'LICENSE'), fonts = join(root, 'designer/web/fonts');
const common = dir => { writeFileSync(join(dir, 'THIRD-PARTY-NOTICES.txt'), text); cpSync(license, join(dir, 'LICENSE')); };
rmSync(out, { recursive: true, force: true });
for (const d of ['nuget', 'npm', 'pypi']) mkdirSync(join(out, d), { recursive: true });

// NuGet
const dotnet = join(root, 'bindings/dotnet/Quavent.Rapido');
writeFileSync(join(dotnet, 'THIRD-PARTY-NOTICES.txt'), text);
rmSync(join(dotnet, 'runtimes'), { recursive: true, force: true });
for (const r of rids) cpSync(join(native, r), join(dotnet, 'runtimes', r, 'native'), { recursive: true });
run('dotnet', ['pack', dotnet, '-c', 'Release', `-p:Version=${version}`, '-o', join(out, 'nuget'), '-v', 'q', '--nologo']);

// npm
const node = join(root, 'bindings/node'), staged = join(out, 'npm', 'package');
mkdirSync(staged);
for (const f of ['index.js', 'index.d.ts', 'README.md']) cpSync(join(node, f), join(staged, f));
writeFileSync(join(staged, 'package.json'), JSON.stringify({ ...JSON.parse(readFileSync(join(node, 'package.json'), 'utf8')), version }, null, 2) + '\n');
cpSync(wasm, join(staged, 'quavent.wasm'));
cpSync(fonts, join(staged, 'fonts'), { recursive: true });
common(staged);
run('npm', ['pack', '--silent', '--pack-destination', '..'], { cwd: staged, shell: process.platform === 'win32' });
rmSync(staged, { recursive: true });

// PyPI: her işletim sistemi için bir paket
const python = join(root, 'bindings/python'), module = join(python, 'src/quavent_rapido');
common(python);
cpSync(fonts, join(module, 'fonts'), { recursive: true });
for (const r of rids) {
  for (const f of readdirSync(module).filter(f => f.includes('quavent_engine.'))) rmSync(join(module, f));
  rmSync(join(python, 'build'), { recursive: true, force: true });
  for (const f of readdirSync(join(native, r))) cpSync(join(native, r, f), join(module, f));
  run(process.env.PYTHON ?? 'python', ['-m', 'pip', 'wheel', '--no-deps', '-q', '-w', join(out, 'pypi'), python], { env: { ...process.env, RAPIDO_VERSION: version.replace('-', '.dev0+'), RAPIDO_PLATFORM: wheels[r] } });
}
rmSync(join(python, 'build'), { recursive: true, force: true });
for (const d of ['nuget', 'npm', 'pypi']) for (const f of readdirSync(join(out, d))) console.log(`${d}/${f}`);
if (!existsSync(join(out, 'nuget', `Quavent.Rapido.${version}.nupkg`))) throw new Error('NuGet paketi oluşmadı');
