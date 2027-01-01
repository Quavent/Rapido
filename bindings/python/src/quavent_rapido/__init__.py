# SPDX-License-Identifier: MPL-2.0
"""Create PDF reports from Rapido .qrpt files and your own data."""
from __future__ import annotations

import base64
import ctypes
import dataclasses
import datetime
import decimal
import json
import os
import sys
import threading
from pathlib import Path
from typing import Any, Iterable, List, Union

__all__ = ["Report", "RapidoError", "add_font"]

_HERE = Path(__file__).parent
_NAME = {"win32": "quavent_engine.dll", "darwin": "libquavent_engine.dylib"}.get(sys.platform, "libquavent_engine.so")


class RapidoError(Exception):
    """The report could not be created; the message says why."""


class _Buffer(ctypes.Structure):
    _fields_ = [("data", ctypes.c_void_p), ("len", ctypes.c_size_t)]


_lock = threading.Lock()
_library = None


def _load(library: ctypes.CDLL) -> None:
    size, out = ctypes.c_size_t, ctypes.POINTER(_Buffer)
    library.quavent_render_pdf.argtypes = [ctypes.c_char_p, size, ctypes.c_char_p, size, ctypes.c_int32, out, out]
    library.quavent_render_pdf.restype = ctypes.c_int32
    library.quavent_add_font.argtypes = [ctypes.c_char_p, size, ctypes.c_int32, out]
    library.quavent_add_font.restype = ctypes.c_int32
    library.quavent_free.argtypes = [_Buffer]
    library.quavent_free.restype = None
    # Arimo, Tinos and Cousine stand in for Arial, Times New Roman and Courier New.
    for font in sorted((_HERE / "fonts").glob("*.ttf")):
        _add_font(library, font.read_bytes())


def _engine() -> ctypes.CDLL:
    global _library
    with _lock:
        if _library is None:
            library = ctypes.CDLL(str(_HERE / _NAME))
            _load(library)
            _library = library
        return _library


def _take(library: ctypes.CDLL, buffer: _Buffer) -> bytes:
    try:
        return ctypes.string_at(buffer.data, buffer.len) if buffer.len else b""
    finally:
        library.quavent_free(buffer)


def _code(language: str) -> int:
    return 1 if language == "tr" else 0


def _add_font(library: ctypes.CDLL, ttf: bytes, language: str = "en") -> None:
    message = _Buffer()
    code = library.quavent_add_font(ttf, len(ttf), _code(language), ctypes.byref(message))
    if code == 2:
        raise RapidoError("The font is empty.")
    text = _take(library, message).decode("utf-8")
    if code:
        raise RapidoError(text)


def add_font(ttf: bytes, language: str = "en") -> None:
    """Make a TrueType font available to all reports. Installed fonts are found automatically."""
    _add_font(_engine(), bytes(ttf), language)


def _plain(value: Any) -> Any:
    if isinstance(value, datetime.datetime):
        return value.replace(tzinfo=None).isoformat()
    if isinstance(value, datetime.date):
        return value.isoformat()
    if isinstance(value, decimal.Decimal):
        return str(value)  # keeps every digit
    if isinstance(value, (bytes, bytearray, memoryview)):
        return base64.b64encode(bytes(value)).decode("ascii")
    if dataclasses.is_dataclass(value) and not isinstance(value, type):
        return {f.name: getattr(value, f.name) for f in dataclasses.fields(value)}
    if hasattr(value, "__dict__"):
        return {k: v for k, v in vars(value).items() if not k.startswith("_")}
    raise TypeError(f"{type(value).__name__} cannot be used as report data")


class Report:
    """A .qrpt report. Give it data, get a PDF.

    >>> report = Report.load("students.qrpt")
    >>> report.set_data("Student", students)
    >>> report.save_pdf("students.pdf")
    """

    def __init__(self, report: Union[str, bytes, dict], language: str = "en") -> None:
        if isinstance(report, dict):
            report = json.dumps(report, ensure_ascii=False)
        self._report = report.encode("utf-8") if isinstance(report, str) else bytes(report)
        self._data: dict = {}
        #: Language of error messages and warnings: "en" or "tr".
        self.language = language
        #: Notes from the last PDF, such as text that did not fit or a missing font.
        self.warnings: List[str] = []

    @classmethod
    def load(cls, path: Union[str, "os.PathLike[str]"], language: str = "en") -> "Report":
        """Open a .qrpt file."""
        return cls(Path(path).read_bytes(), language)

    def set_data(self, name: str, rows: Iterable[Any]) -> "Report":
        """Set the rows of a data source: dicts, dataclasses or plain objects."""
        self._data[name] = list(rows)
        return self

    def to_pdf(self) -> bytes:
        """Create the PDF."""
        library = _engine()
        data = json.dumps(self._data, default=_plain, ensure_ascii=False, allow_nan=False).encode("utf-8")
        pdf, message = _Buffer(), _Buffer()
        code = library.quavent_render_pdf(self._report, len(self._report), data, len(data), _code(self.language), ctypes.byref(pdf), ctypes.byref(message))
        if code == 2:
            raise RapidoError("The report is empty.")
        result, text = _take(library, pdf), _take(library, message).decode("utf-8")
        if code:
            raise RapidoError(text)
        self.warnings = text.splitlines()
        return result

    def save_pdf(self, path: Union[str, "os.PathLike[str]"]) -> None:
        """Create the PDF and write it to a file."""
        Path(path).write_bytes(self.to_pdf())
