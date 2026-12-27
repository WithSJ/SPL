"""Makes rows.xlsx and strings.xlsx and prints what the project must answer (needs openpyxl)."""
import io
import random
import re
import zipfile
import zlib
from pathlib import Path

import openpyxl

here = Path(__file__).parent
PART = "xl/worksheets/sheet1.xml"
NS = "http://schemas.openxmlformats.org/spreadsheetml/2006/main"
random.seed(23)


def total(data):
    return f"{len(data)} {zlib.crc32(data)}"


def share(path):
    """Moves the inline text to xl/sharedStrings.xml, the way Excel and LibreOffice store it."""
    old = zipfile.ZipFile(io.BytesIO(path.read_bytes()))
    found = []

    def move(match):
        found.append(match[2])
        return f'{match[1]} t="s"><v>{len(found) - 1}</v></c>'
    sheet = re.sub(r'(<c r="[A-Z0-9]+") t="inlineStr"><is>(.*?)</is></c>', move, old.read(PART).decode())
    table = f'<sst xmlns="{NS}">' + "".join(f"<si>{t}</si>" for t in found) + "</sst>"
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as new:
        for name in old.namelist():
            new.writestr(name, sheet if name == PART else old.read(name))
        new.writestr("xl/sharedStrings.xml", table)
    assert len(found) == 900 and len(sheet) < 65536 < len(table)


def make(name, count, width, cell, shared=False):
    book = openpyxl.Workbook()
    sheet = book.active
    sheet.title = "Sheet1"
    rows = [[cell(r, c) for c in range(width)] for r in range(count)]
    for row in rows:
        sheet.append(row)
    book.save(here / name)
    if shared:
        share(here / name)
    text = "\n".join("\t".join(map(str, row)) for row in rows).encode()
    part = zipfile.ZipFile(here / name).read(PART)
    plain = total(part) if len(part) < 65536 else "ERR2"
    (here / f"{name}.read.txt").write_text("\n".join([total(text), "ERR2", total(part), "ERR2", plain]) + "\n", newline="\n")
    (here / f"{name}.again.txt").write_text(total(text) + "\n", newline="\n")


# A sheet part over 64 KiB, then one whose shared strings are over 64 KiB.
make("rows.xlsx", 400, 30, lambda r, c: f"{r:07d}" if c == 0 else r * c if c % 2 else f"नाम {r % 9} & <x>")
make("strings.xlsx", 900, 1, lambda r, c: f"{r} " + "".join(random.choices("abcdef", k=90)), shared=True)
(here / "stores.txt").write_text(
    "\n".join(total(bytes(i % 251 for i in range(n))) for n in [0, 1, 65535, 65536, 131070, 131071, 200000]) + "\n", newline="\n")
(here / "errors.txt").write_text("ERR4\nERR4\nERR4\nERR4\nERR2\n", newline="\n")
