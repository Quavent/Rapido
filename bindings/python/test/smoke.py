# SPDX-License-Identifier: MPL-2.0
"""Kurulmuş paketi dener. Kullanım: python smoke.py <examples klasörü>"""
import base64
import dataclasses
import datetime
import decimal
import json
import platform
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from quavent_rapido import RapidoError, Report, add_font

examples = Path(sys.argv[1])
rows = json.loads((examples / "payments.json").read_text("utf-8"))["Payment"]
report = Report.load(examples / "payments.qrpt").set_data("Payment", rows)
pdf = report.to_pdf()
assert pdf.startswith(b"%PDF-") and b"/Count 2" in pdf, pdf[:20]
assert report.warnings == [], report.warnings
with ThreadPoolExecutor(4) as pool:
    assert all(p.startswith(b"%PDF-") for p in pool.map(lambda _: Report.load(examples / "payments.qrpt").set_data("Payment", rows).to_pdf(), range(8)))
for language, expected in (("en", "no data was given for 'Payment'"), ("tr", "'Payment' için veri verilmedi")):
    try:
        Report.load(examples / "payments.qrpt", language).to_pdf()
        raise SystemExit("hata bekleniyordu")
    except RapidoError as e:
        assert expected in str(e), ascii(str(e))


@dataclasses.dataclass
class Row:
    T: datetime.datetime
    B: decimal.Decimal
    I: bytes


png = base64.b64decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==")
check = "{if(text(S.T, 'dd.MM.yyyy HH:mm') = '07.06.2026 09:30' and S.B = 1234567890123456.789 and year(now()) > 2000, 'ok', number('wrong'))}"
own = {"qrpt": "0.1", "name": "x", "data": {"S": {"fields": {"T": {"type": "datetime"}, "B": {"type": "number"}, "I": {"type": "image"}}}},
       "pages": [{"name": "p", "size": [100, 100], "margins": [5, 5, 5, 5], "bands": [{"type": "data", "name": "d", "height": 20, "source": "S", "elements": [
           {"type": "text", "name": "t", "box": [0, 0, 90, 8], "text": check}, {"type": "image", "name": "i", "box": [0, 10, 5, 5], "fit": "contain", "field": "S.I"}]}]}]}
Report(own).set_data("S", [Row(datetime.datetime(2026, 6, 7, 9, 30), decimal.Decimal("1234567890123456.789"), png)]).to_pdf()
try:
    add_font(b"123")
    raise SystemExit("hata bekleniyordu")
except RapidoError:
    pass
print("PyPI package works", platform.python_version(), platform.platform())
