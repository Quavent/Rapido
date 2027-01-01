# @quavent/rapido

Create PDF reports in Node.js and the browser from [Rapido](https://rapido.quavent.com) `.qrpt` files and your own data. WebAssembly, no native modules, nothing is uploaded.

```js
import { Report } from '@quavent/rapido';

const report = await Report.load('students.qrpt');
report.setData('Student', students);       // array of objects
await report.savePdf('students.pdf');      // or: const pdf = await report.toPdf();
```

In the browser, pass the report itself:

```js
const report = new Report(await (await fetch('/students.qrpt')).text());
const pdf = await report.setData('Student', students).toPdf();   // Uint8Array
```

- Design reports in the [online designer](https://rapido.quavent.com/app/designer/).
- `convertFrx(bytes)` converts FastReport .NET `.frx` files and lists what it could not convert.
- Messages are in English; set `report.language = 'tr'` for Turkish.
- Arial, Times New Roman and Courier New are covered by bundled open fonts. Add others with `addFont(bytes)`.
- Bundlers must support `new URL('./file', import.meta.url)`, such as Vite and webpack 5. The page needs `'wasm-unsafe-eval'` if it uses a Content Security Policy.

This is an early version; the API can still change.

[Report format and expressions](https://github.com/Quavent/Rapido/blob/main/spec/FORMAT.md) · [Source](https://github.com/Quavent/Rapido) · License: MPL-2.0
