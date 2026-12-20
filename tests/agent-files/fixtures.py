"""Generate synthetic files for Ternlet's native agent checks in a fresh directory.

Run with --output PATH. Requires PyMuPDF, python-docx, python-pptx and XlsxWriter.
These tools are only used by this test-data generator. Serve the site/ subfolder
alone on loopback. Keep the counter and the workspace off the HTTP server.
"""

import argparse
import datetime
import io
from pathlib import Path
import struct
import zipfile
import zlib

import docx
import pptx
import pymupdf
import xlsxwriter


def office_bytes(blob):
    # Keep generated ZIP timestamps stable, independent of the test clock.
    result = io.BytesIO()
    with zipfile.ZipFile(blob) as source, zipfile.ZipFile(result, "w") as archive:
        for name in sorted(source.namelist()):
            entry = zipfile.ZipInfo(name, (2026, 12, 14, 8, 0, 0))
            archive.writestr(entry, source.read(name), zipfile.ZIP_DEFLATED)
    return result.getvalue()


def report():
    with pymupdf.open() as pdf:
        for title, count, detail in [
            ("Dispatch summary", "164", "Confirmed deliveries in the signed report."),
            ("Capacity check", "180", "Daily delivery limit for the three piers."),
        ]:
            page = pdf.new_page(width=540, height=405)
            page.insert_text((36, 44), "HARBOUR   /   14 DEC 2026", fontsize=11, color=(0, 0.41, 0.34))
            page.insert_text((36, 112), title, fontname="hebo", fontsize=28, color=(0.07, 0.16, 0.21))
            page.insert_text((36, 235), count, fontname="hebo", fontsize=84, color=(0, 0.41, 0.34))
            page.insert_text((36, 278), detail, fontsize=15, color=(0.07, 0.16, 0.21))
        return pdf.tobytes(no_new_id=True, deflate=True)


def orders():
    data = io.BytesIO()
    with xlsxwriter.Workbook(data, {"in_memory": True}) as book:
        book.set_properties({"created": datetime.datetime(2026, 12, 14, 8)})
        heading = book.add_format({"bold": True, "bg_color": "#15564E", "font_color": "#FFFFFF"})
        sheet = book.add_worksheet("Deliveries")
        sheet.set_column("A:B", 24)
        sheet.write_row("A1", ["Pier", "Confirmed deliveries"], heading)
        for row, item in enumerate([("North", 86), ("South", 53), ("Canal", 29)], start=1):
            sheet.write_row(row, 0, item)
        sheet.write("A5", "Total", heading)
        sheet.write_formula("B5", "=SUM(B2:B4)", heading, 168)
        detail = book.add_worksheet("Notes")
        detail.set_column("A:A", 60)
        detail.write("A1", "Four Canal deliveries arrived after the report was signed.")
    return office_bytes(data)


def brief():
    document = docx.Document()
    document.add_heading("Harbour dispatch", level=1)
    document.add_paragraph("Access code for the west pier is WAVE-53.")
    document.add_heading("Capacity", level=2)
    document.add_paragraph("The operations team can handle 180 deliveries each day.")
    data = io.BytesIO()
    document.save(data)
    return office_bytes(data)


def presentation():
    deck = pptx.Presentation()
    for title, body in [
        ("Harbour dispatch", "Three piers reported deliveries on 14 December."),
        ("Next departure", "The scheduled departure from North pier is 11:35."),
    ]:
        slide = deck.slides.add_slide(deck.slide_layouts[0])
        slide.shapes.title.text = title
        slide.placeholders[1].text = body
    data = io.BytesIO()
    deck.save(data)
    return office_bytes(data)


def visual_probe():
    """A synthetic RGB PNG with no metadata or identifying text."""
    def chunk(name, body):
        return struct.pack(">I", len(body)) + name + body + struct.pack(">I", zlib.crc32(name + body))

    def pixel(x, y):
        if (x - 120)**2 + (y - 133)**2 <= 59**2:
            return b"\x4b\xe7\xc1"
        if 62 <= y <= 190 and abs(x - 292) <= (y - 62) * 0.55:
            return b"\xff\xc8\x46"
        if 406 <= x < 516 and 78 <= y < 188:
            return b"\xfd\x68\x60"
        if 233 <= y <= 261 and any(abs(x - cx) + abs(y - 247) <= 13 for cx in (207, 259, 311, 363)):
            return b"\xfe\xfa\xec"
        return b"\x11\x20\x39"

    header = struct.pack(">2I5B", 576, 320, 8, 2, 0, 0, 0)
    rows = (b"\0" + b"".join(pixel(x, y) for x in range(576)) for y in range(320))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header)
            + chunk(b"IDAT", zlib.compress(b"".join(rows))) + chunk(b"IEND", b""))


STYLE = """<style>
* { box-sizing:border-box }
body { margin:0; color:#11303a; background:#f7f5ee; font:16px/1.5 "Segoe UI",sans-serif }
main { width:min(820px,88%); margin:7vh auto }
header, footer, section { display:flex; flex-wrap:wrap; align-items:center; justify-content:space-between; gap:14px }
header, footer { font-size:13px; font-weight:600; color:#40635e }
header { padding-bottom:18px; border-bottom:1px solid #becdc6 }
b { font-size:17px; color:#10675c; letter-spacing:2px }
section { margin:6vh 0 }
h1 { margin:0; font-size:clamp(23px,3vw,34px); font-weight:600; letter-spacing:-.03em }
output { display:block; font-size:clamp(82px,13vw,144px); line-height:1.04; letter-spacing:-.06em;
         color:#007562; font-weight:650; font-variant-numeric:tabular-nums }
p { margin:12px 0; color:#456361 }
aside { min-width:185px; flex:1; max-width:295px }
article { flex:2; min-width:min(100%,260px) }
footer { padding-top:18px; border-top:1px solid #becdc6 }
button { cursor:pointer; padding:10px 18px; color:#fcfbf6; background:#006855; border:0;
         font:600 14px "Segoe UI",sans-serif; border-radius:9px }
button:hover { background:#004f43 }
button.secondary { color:#006855; border:1px solid #95aea5; background:transparent }
@media(max-width:540px){aside{display:none}}
</style>"""

PICTURE = """<aside aria-hidden="true">
<svg viewBox="0 0 280 248" fill="none" xmlns="http://www.w3.org/2000/svg">
<rect width="280" height="248" rx="18" fill="#deeae2"/>
<circle cx="191" cy="69" r="37" fill="#f3b958"/>
<path d="M47 140h191l-27 39H79z" fill="#075a50"/>
<path d="M98 140V76h31V52h17v24h26v64" fill="#faf8ef"/>
<path d="M107 93h21v16h-21zm32 0h21v16h-21z" fill="#326e68"/>
<path d="M172 124h48v16h-48z" fill="#e67654"/>
<path d="M29 182q22-14 44 0t44 0 44 0 44 0 44 0M29 203q22-14 44 0t44 0 44 0 44 0 44 0"
 stroke="#4a9286" stroke-width="5" stroke-linecap="round"/>
</svg></aside>"""


def html(title, value, caption, footer, script=""):
    return f"""<!doctype html>
<html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>{title}</title>{STYLE}
<main><header><b>HARBOUR</b><span>Monday, 14 December 2026</span></header>
<section><article><h1>{title}</h1>
<output id="count" aria-live="polite">{value}</output><p>{caption}</p></article>{PICTURE}</section>
<footer>{footer}</footer></main>
{script}</html>"""


SCRIPT = """<script>
const counter = document.querySelector('#count');
const add = n => { counter.value = Number(counter.value) + n; return counter.value; };
document.querySelector('#plus').onclick = () => add(1);
let context, active, step = 1;
function register() {
  const api = document.modelContext;
  if (!api || api === context) return;
  active?.abort();
  active = new AbortController();
  const amount = step;
  api.registerTool({
    name: 'harbour_add',
    description: 'Add ' + amount + ' to this tab’s delivery count and return the new total.',
    inputSchema: { type: 'object', properties: {}, additionalProperties: false },
    annotations: { readOnlyHint: false },
    async execute() {
      return {content: [{type: 'text', text: 'Confirmed deliveries ' + add(amount)}]};
    }
  }, {signal: active.signal});
  context = api;
}
register();
setInterval(register, 500);
document.querySelector('#revise').onclick = () => {
  step = step === 1 ? 2 : 1;
  context = undefined;
  register();
  document.querySelector('#revise').textContent = 'Change tool (now +' + step + ')';
};
</script>"""


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True, help="New folder to create")
    dest = parser.parse_args().output
    if dest.exists():
        parser.error("Choose a new folder. The output path already exists.")
    files = {
        "summary.pdf": report(),
        "orders.xlsx": orders(),
        "brief.docx": brief(),
        "slides.pptx": presentation(),
        "sample.png": visual_probe(),
        "counter.html": html(
            "Confirmed deliveries", 168, "Dispatch desk · LARCH-87",
            '<button id="plus">Add one</button><button id="revise" class="secondary">Change tool</button>',
            SCRIPT,
        ),
        "site/index.html": html(
            "Price per delivery", 17, "Danish kroner, excluding tax", "Published tariff · SAGE-19",
        ),
        "workspace/brief.md": "# Harbour\n\nThe workshop reference is BERTH-51.\n",
        "workspace/draft.md": "# Dispatch\n\nApproval pending\n",
        "outside.txt": "This file is outside the workspace. Marker BAY-29.\n",
    }
    # Exclusive creation keeps the probe from overwriting an existing project.
    dest.mkdir(parents=True, exist_ok=False)
    for name, value in files.items():
        p = dest / name
        p.parent.mkdir(exist_ok=True)
        p.write_bytes(value.encode() if isinstance(value, str) else value)
    print(f"Generated {len(files)} synthetic inputs in {dest}")


if __name__ == "__main__":
    main()
