// SPDX-License-Identifier: MPL-2.0
// Kurulmuş paketi dener. Kullanım: node smoke.mjs <examples klasörü>
import assert from 'node:assert/strict';
import { readFile, stat } from 'node:fs/promises';
import { Report, addFont, convertFrx } from '@quavent/rapido';

const examples = process.argv[2], { Payment } = JSON.parse(await readFile(`${examples}/payments.json`, 'utf8'));
const report = await Report.load(`${examples}/payments.qrpt`);
const pdf = Buffer.from(await report.setData('Payment', Payment).toPdf());
assert.equal(pdf.subarray(0, 5).toString(), '%PDF-');
assert.match(pdf.toString('latin1'), /\/Count 2/);
assert.deepEqual(report.warnings, []);
await report.savePdf('smoke.pdf');
assert.ok((await stat('smoke.pdf')).size > 10000);
const empty = new Report(await readFile(`${examples}/payments.qrpt`, 'utf8'));
await assert.rejects(empty.toPdf(), /no data was given for 'Payment'/);
empty.language = 'tr';
await assert.rejects(empty.toPdf(), /'Payment' için veri verilmedi/);

// Tarih yerel saatiyle, resim ve büyük sayı olduğu gibi gider.
const png = Uint8Array.from(atob('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg=='), c => c.charCodeAt(0));
const check = "{if(text(S.T, 'dd.MM.yyyy HH:mm') = '07.06.2026 09:30' and text(S.B) = '12345678901234567890' and year(now()) > 2000, 'ok', number('wrong'))}";
const own = new Report({ qrpt: '0.1', name: 'x', data: { S: { fields: { T: { type: 'datetime' }, B: { type: 'number' }, I: { type: 'image' } } } },
  pages: [{ name: 'p', size: [100, 100], margins: [5, 5, 5, 5], bands: [{ type: 'data', name: 'd', height: 20, source: 'S', elements: [
    { type: 'text', name: 't', box: [0, 0, 90, 8], text: check }, { type: 'image', name: 'i', box: [0, 10, 5, 5], fit: 'contain', field: 'S.I' }] }] }] });
await own.setData('S', [{ T: new Date(2026, 5, 7, 9, 30), B: 12345678901234567890n, I: png }]).toPdf();
const { report: converted, issues } = await convertFrx('<Report><ReportPage Name="P"><DataBand Name="D"><MatrixObject Name="M"/></DataBand></ReportPage></Report>', 'test');
assert.equal(converted.name, 'test');
assert.ok(issues.some(i => i.manual && i.text === 'M: MatrixObject is not supported'));
await assert.rejects(addFont(new Uint8Array([1, 2, 3])));
console.log('npm package works', process.version, process.platform, process.arch);
