# quavent-rapido

Create PDF reports in Python from [Rapido](https://rapido.quavent.com) `.qrpt` files and your own data.

```python
from quavent_rapido import Report

report = Report.load("students.qrpt")
report.set_data("Student", students)   # dicts, dataclasses or objects
report.save_pdf("students.pdf")        # or: pdf = report.to_pdf()
```

- Design reports, or import FastReport `.frx` files, in the [online designer](https://rapido.quavent.com/app/designer/).
- Dates, `Decimal` and image `bytes` work as they are.
- Wheels for Windows x64, Linux x64/arm64 (glibc 2.17+) and macOS x64/arm64. No other dependency.
- Messages are in English; use `Report.load(path, language="tr")` for Turkish.
- `report.warnings` lists text that did not fit and similar notes. Add your own fonts with `add_font(ttf_bytes)`.

This is an early version; the API can still change.

[Report format and expressions](https://github.com/Quavent/Rapido/blob/main/spec/FORMAT.md) · [Source](https://github.com/Quavent/Rapido) · License: MPL-2.0
