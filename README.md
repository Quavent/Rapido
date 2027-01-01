# Rapido

**Open source report designer and PDF report engine that runs entirely in the browser. Imports FastReport .NET `.frx` files.**

**[Try it online](https://rapido.quavent.com/app/designer/?example)** · [Website](https://rapido.quavent.com) · [Türkçe README](README.tr.md)

![Rapido report designer showing a grouped payment report with totals](docs/designer.png)

Design banded reports by drag and drop, bind them to JSON data and get vector PDFs with selectable text. The engine is written in Rust and compiled to WebAssembly for the browser, so your report and your data never leave your computer.

> **Early version (0.1).** The file format and the APIs can still change.

## Features

- **Visual report designer** in the browser, in English and Turkish: drag and drop, snapping, undo/redo, live PDF preview
- **Banded reports**: report title, page header/footer, column header, data, summary, multi-column labels
- **Grouping and totals**: nested groups, `sum`, `avg`, `min`, `max`, `count` per group, page or report
- **Expressions**: `{Line.Price * Line.Quantity}`, `{if(Student.Score >= 50, 'Pass', 'Fail')}`, `{sum(Line.Price * Line.Quantity)}`
- **Conditional formatting**: color, background, font and visibility by condition
- **Excel, CSV and JSON data** in the designer
- **Tables and matrices**: merged cells, and pivot tables with subtotals that flow over pages
- **Barcodes**: QR Code, Code 128, EAN-13, EAN-8, Code 39, ITF
- **Number and date formats**: `#,##0.00`, currency, percent, `dd.MM.yyyy`, `d MMMM yyyy dddd`
- **FastReport .NET import**: converts `.frx` to `.qrpt` and lists everything it could not convert
- **Open file format**: `.qrpt` is plain JSON with a [JSON Schema](spec/qrpt.schema.json), no embedded code and no connection strings
- **Use it from code**: Rust library, command line, C ABI, and .NET, Node.js and Python bindings

Not there yet: charts, Excel/Word export, and a Java package.

## Try the designer

Use it online at [rapido.quavent.com/app/designer](https://rapido.quavent.com/app/designer/), or download [`rapido.html`](https://github.com/Quavent/Rapido/releases/latest/download/rapido.html) and use it offline. To build it yourself, you need [Rust](https://rustup.rs) and [Node.js](https://nodejs.org).

```sh
git clone https://github.com/Quavent/Rapido.git
cd Rapido
rustup target add wasm32-unknown-unknown
node designer/build.mjs
```

Open `dist/rapido.html` with a double click. It is a single file and works offline. To host the designer, copy `dist/web/` to any static web server.

Then open `examples/payments.qrpt` and load `examples/payments.json` as data.

## Create a PDF from the command line

```sh
cd engine
cargo run --release -- ../examples/payments.qrpt ../examples/payments.json report.pdf
```

## Create a PDF from C# / .NET

```sh
dotnet add package Quavent.Rapido
```

```csharp
using Quavent.Rapido;

var report = Report.Load("students.qrpt");
report.SetData("Student", students);   // any list of objects
report.SavePdf("students.pdf");
```

Works with .NET 8 or later on Windows, Linux and macOS. More in the [package guide](bindings/dotnet/Quavent.Rapido/README.md).

## Create a PDF from Node.js or the browser

```sh
npm install @quavent/rapido
```

```js
import { Report } from '@quavent/rapido';

const report = await Report.load('students.qrpt');
report.setData('Student', students);
await report.savePdf('students.pdf');
```

More in the [package guide](bindings/node/README.md). A [Python package](bindings/python/README.md) is ready and will be published soon. Other languages can use the [C header](engine/include/quavent.h).

## Convert FastReport .frx files

Use **Import** in the designer, or the command line:

```sh
cd converter
cargo run --release -- path/to/reports output-folder
```

Common expressions, highlights and conditional totals are converted. Tables and matrices too. Scripts and expressions Rapido does not know are listed so you can fix them by hand.

## Project layout

| Folder | Content |
|---|---|
| `designer/` | Browser-based report designer |
| `engine/` | Rust layout and PDF engine, CLI, C ABI |
| `converter/` | FastReport `.frx` converter |
| `bindings/` | .NET, Node.js/browser and Python packages |
| `site/` | Project website, built into `dist/site/` |
| `deploy/` | Automatic deployment of the website |
| `spec/` | `.qrpt` format and JSON Schema |
| `examples/` | Example reports and made-up data |

The designer and all messages are available in English and Turkish. Set `RAPIDO_LANG=tr` for Turkish command line messages. Code comments are in Turkish. To add a language to the designer, add a dictionary to [`designer/web/i18n.js`](designer/web/i18n.js).

## Contributing

Issues and pull requests are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md) and the [contributor terms](CONTRIBUTOR_TERMS.md).

## License

Rapido is free to use, including inside closed-source and commercial products, under the [Mozilla Public License 2.0](LICENSE).

- You do not have to open your own application.
- If you distribute modified Rapido files, you must make the source of those files available under the same license.

This is a summary, the license text is what counts. The project may offer separate commercial licenses in the future; versions already released under MPL 2.0 stay available under it.

The bundled Arimo, Tinos and Cousine fonts are under the SIL Open Font License 1.1, see `designer/web/fonts/`.

FastReport is a trademark of its owner. This project is independent and not affiliated with or endorsed by Fast Reports.
