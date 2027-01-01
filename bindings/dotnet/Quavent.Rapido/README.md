# Quavent.Rapido

Create PDF reports in .NET from [Rapido](https://rapido.quavent.com) `.qrpt` files and your own objects.

```csharp
using Quavent.Rapido;

var report = Report.Load("students.qrpt");
report.SetData("Student", students);   // any list of objects
report.SavePdf("students.pdf");        // or: byte[] pdf = report.ToPdf();
```

- Design reports, or import FastReport `.frx` files, in the [online designer](https://rapido.quavent.com/app/designer/).
- Works on Windows x64, Linux x64/arm64 (glibc) and macOS x64/arm64 with .NET 8 or later.
- No printer, browser or installed font is needed. Use `Report.AddFont(bytes)` for your own fonts.
- Messages are in English or Turkish (`report.Language`).
- `report.Warnings` lists text that did not fit and similar notes.

This is an early version; the API can still change.

[Report format and expressions](https://github.com/Quavent/Rapido/blob/main/spec/FORMAT.md) · [Source](https://github.com/Quavent/Rapido) · License: MPL-2.0
