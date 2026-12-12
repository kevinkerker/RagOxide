"""Builds the self-made test files of the document view (ADR 0224).

Run from this folder with Pillow (with libtiff and OpenJPEG, as in the official wheels)
and, for the JBIG2 page, the encoder `jbig2` (jbig2enc, part of TeX Live) on the path:

    python make_testdata.py

Every file is written anew; the output does not depend on the date. The text is drawn
with Arial from the Windows font folder (Pillow's own font elsewhere), so the pixels
can differ between machines, the boxes in `selfmade.json` do not.
"""

import io
import json
import os
import shutil
import subprocess
import tempfile

from PIL import Image, ImageDraw, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))
FONT_PATH = r"C:\Windows\Fonts\arial.ttf"

# A4 at 150 dpi, the size of a typical office scan.
SCAN_W, SCAN_H = 1240, 1754
PT_W, PT_H = SCAN_W * 72 / 150, SCAN_H * 72 / 150

LINES = [
    ("title", "Wartungsprotokoll Kältemaschine", 48),
    ("text", "Die Anlage wurde am 3. März 2026 geprüft. Alle Werte", 32),
    ("text", "lagen innerhalb der Grenzen, der Filter wurde gewechselt.", 32),
    ("text", "Nächste Prüfung: März 2027.", 32),
]


def font(size):
    try:
        return ImageFont.truetype(FONT_PATH, size)
    except OSError:
        return ImageFont.load_default(size)


def scan_image():
    """A bilevel page with a title, a paragraph and two corner markers, plus their boxes."""
    image = Image.new("L", (SCAN_W, SCAN_H), 255)
    draw = ImageDraw.Draw(image)
    boxes = {}
    top = 160
    for kind, text, size in LINES:
        box = draw.textbbox((120, top), text, font=font(size))
        draw.text((120, top), text, font=font(size), fill=0)
        boxes.setdefault(kind, []).append(box)
        top = box[3] + (60 if kind == "title" else 18)
    for name, (x, y) in {"OBENLINKS": (60, 60), "UNTENRECHTS": (860, 1660)}.items():
        box = draw.textbbox((x, y), name, font=font(28))
        draw.text((x, y), name, font=font(28), fill=0)
        boxes[name] = [box]
    union = lambda bs: [min(b[0] for b in bs), min(b[1] for b in bs), max(b[2] for b in bs), max(b[3] for b in bs)]
    return image.convert("1"), {k: union(v) for k, v in boxes.items()}


def pdf(objects):
    """A PDF from object bodies; object 1 is the catalog."""
    out = bytearray(b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n")
    offsets = []
    for number, body in enumerate(objects, start=1):
        offsets.append(len(out))
        out += f"{number} 0 obj\n".encode() + body + b"\nendobj\n"
    xref = len(out)
    out += f"xref\n0 {len(objects) + 1}\n0000000000 65535 f \n".encode()
    for offset in offsets:
        out += f"{offset:010d} 00000 n \n".encode()
    out += f"trailer\n<< /Size {len(objects) + 1} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n".encode()
    return bytes(out)


def stream(dictionary, data):
    return f"<< {dictionary} /Length {len(data)} >>\nstream\n".encode() + data + b"\nendstream"


def image_page_pdf(image_dict, data):
    """One A4 page showing one image XObject over the whole page."""
    content = f"q {PT_W:.2f} 0 0 {PT_H:.2f} 0 0 cm /Im0 Do Q".encode()
    return pdf(
        [
            b"<< /Type /Catalog /Pages 2 0 R >>",
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {PT_W:.2f} {PT_H:.2f}] "
            "/Resources << /XObject << /Im0 4 0 R >> >> /Contents 5 0 R >>".encode(),
            stream(f"/Type /XObject /Subtype /Image /Width {SCAN_W} /Height {SCAN_H} {image_dict}", data),
            stream("", content),
        ]
    )


def g4_strip(image):
    """The CCITT G4 data of `image` as one strip, and the TIFF it came from."""
    buffer = io.BytesIO()
    image.save(buffer, format="TIFF", compression="group4", strip_size=1 << 30)
    tiff = buffer.getvalue()
    parsed = Image.open(io.BytesIO(tiff))
    offsets, counts = parsed.tag_v2[273], parsed.tag_v2[279]
    assert len(offsets) == 1, "the G4 data must be one strip"
    photometric = parsed.tag_v2[262]
    return tiff, tiff[offsets[0] : offsets[0] + counts[0]], photometric


def ccitt_files(image):
    tiff, strip, photometric = g4_strip(image)
    with open(os.path.join(HERE, "ccitt-g4.tif"), "wb") as file:
        file.write(tiff)
    # The fax codes carry the bits as stored and code a 0 bit as "white". Pillow writes
    # min-is-black (photometric 1), where a 0 bit is black: /BlackIs1 true says that.
    black_is_1 = "true" if photometric == 1 else "false"
    params = f"/K -1 /Columns {SCAN_W} /Rows {SCAN_H} /BlackIs1 {black_is_1}"
    data = image_page_pdf(
        f"/BitsPerComponent 1 /ColorSpace /DeviceGray /Filter /CCITTFaxDecode /DecodeParms << {params} >>",
        strip,
    )
    with open(os.path.join(HERE, "ccitt-g4.pdf"), "wb") as file:
        file.write(data)


def jbig2_file(image):
    encoder = shutil.which("jbig2")
    if not encoder:
        print("jbig2 not found: jbig2.pdf not written")
        return
    with tempfile.TemporaryDirectory() as folder:
        png = os.path.join(folder, "page.png")
        image.save(png)
        data = subprocess.run([encoder, "-p", png], capture_output=True, check=True).stdout
    with open(os.path.join(HERE, "jbig2.pdf"), "wb") as file:
        file.write(image_page_pdf("/BitsPerComponent 1 /ColorSpace /DeviceGray /Filter /JBIG2Decode", data))


def jpx_file(image):
    buffer = io.BytesIO()
    image.convert("L").save(buffer, format="JPEG2000", irreversible=True, quality_mode="rates", quality_layers=[20])
    data = buffer.getvalue()
    with open(os.path.join(HERE, "jpx.pdf"), "wb") as file:
        file.write(image_page_pdf("/BitsPerComponent 8 /ColorSpace /DeviceGray /Filter /JPXDecode", data))


def text_pdf(pages, fonts, extra_catalog="", annots=None, extra_objects=None):
    """A PDF with text pages; `pages` is a list of content strings (PDF operators)."""
    count = len(pages)
    font_ids = list(range(3, 3 + len(fonts)))
    first_page = 3 + len(fonts)
    objects = [
        f"<< /Type /Catalog /Pages 2 0 R {extra_catalog} >>".encode(),
        (
            "<< /Type /Pages /Kids ["
            + " ".join(f"{first_page + 2 * i} 0 R" for i in range(count))
            + f"] /Count {count} >>"
        ).encode(),
    ]
    objects += [body.encode() for body in fonts]
    font_dict = " ".join(f"/F{i + 1} {font_ids[i]} 0 R" for i in range(len(fonts)))
    for i, content in enumerate(pages):
        annot = f" /Annots {annots}" if annots and i == 0 else ""
        objects.append(
            f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << {font_dict} >> >> "
            f"/Contents {first_page + 2 * i + 1} 0 R{annot} >>".encode()
        )
        objects.append(stream("", content.encode("latin-1")))
    objects += [body.encode() for body in (extra_objects or [])]
    return pdf(objects)


def standard_font_file():
    content = (
        "BT /F1 20 Tf 72 760 Td (Standardschriften ohne Einbettung) Tj ET\n"
        "BT /F1 12 Tf 72 720 Td (Times-Roman: Die Pr\\374fung erfolgt j\\344hrlich.) Tj ET\n"
        "BT /F2 12 Tf 72 690 Td (Courier-Bold: Ger\\344t 4711, Ergebnis bestanden.) Tj ET\n"
    )
    fonts = [
        "<< /Type /Font /Subtype /Type1 /BaseFont /Times-Roman /Encoding /WinAnsiEncoding >>",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Courier-Bold /Encoding /WinAnsiEncoding >>",
    ]
    with open(os.path.join(HERE, "standard-fonts.pdf"), "wb") as file:
        file.write(text_pdf([content], fonts))


def cjk_file():
    text = "日本語のテキスト"
    hexed = "".join(f"{ord(c):04X}" for c in text)
    content = f"BT /F1 28 Tf 72 740 Td <{hexed}> Tj ET\nBT /F2 14 Tf 72 700 Td (CID-Schrift ohne Einbettung, CMap UniJIS-UCS2-H) Tj ET\n"
    descriptor_id = 5
    fonts = [
        "<< /Type /Font /Subtype /Type0 /BaseFont /KozMinPr6N-Regular /Encoding /UniJIS-UCS2-H "
        "/DescendantFonts [<< /Type /Font /Subtype /CIDFontType0 /BaseFont /KozMinPr6N-Regular "
        "/CIDSystemInfo << /Registry (Adobe) /Ordering (Japan1) /Supplement 6 >> "
        f"/FontDescriptor {descriptor_id + 2} 0 R /DW 1000 >>] >>",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
    ]
    descriptor = (
        "<< /Type /FontDescriptor /FontName /KozMinPr6N-Regular /Flags 6 /FontBBox [-195 -272 1110 1075] "
        "/ItalicAngle 0 /Ascent 880 /Descent -120 /CapHeight 742 /StemV 80 >>"
    )
    with open(os.path.join(HERE, "cjk.pdf"), "wb") as file:
        file.write(text_pdf([content], fonts, extra_objects=[descriptor]))


def active_content_file():
    """JavaScript on open, a link to example.org and a form field (M16)."""
    content = (
        "BT /F1 16 Tf 72 760 Td (PDF mit Skript, Verweis und Formularfeld) Tj ET\n"
        "BT /F1 12 Tf 72 705 Td (Verweis: https://example.org/) Tj ET\n"
        "BT /F1 12 Tf 72 650 Td (Formularfeld:) Tj ET\n"
    )
    fonts = ["<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"]
    # Objects after the page (3 font, 4 page, 5 content): 6 link, 7 field, 8 script.
    link = "<< /Type /Annot /Subtype /Link /Rect [72 700 260 720] /Border [0 0 1] /A << /S /URI /URI (https://example.org/) >> >>"
    field = (
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /V (Wert) /Rect [160 640 400 665] "
        "/F 4 /P 4 0 R /DA (/Helv 12 Tf 0 g) /AA << /F << /S /JavaScript /JS (app.alert\\('field'\\);) >> >> >>"
    )
    script = "<< /S /JavaScript /JS (app.alert\\('opened'\\); this.getURL\\('https://example.org/js'\\);) >>"
    data = text_pdf(
        [content],
        fonts,
        extra_catalog="/OpenAction 8 0 R /AcroForm << /Fields [7 0 R] /NeedAppearances true "
        "/DR << /Font << /Helv 3 0 R >> >> >>",
        annots="[6 0 R 7 0 R]",
        extra_objects=[link, field, script],
    )
    with open(os.path.join(HERE, "active-content.pdf"), "wb") as file:
        file.write(data)


def many_pages_file(count=320):
    pages = []
    for n in range(1, count + 1):
        lines = [f"BT /F1 24 Tf 72 760 Td (Seite {n}) Tj ET"]
        for i in range(12):
            lines.append(f"BT /F1 12 Tf 72 {700 - i * 40} Td (Zeile {i + 1} der Seite {n} von {count}.) Tj ET")
        pages.append("\n".join(lines))
    fonts = ["<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"]
    with open(os.path.join(HERE, "many-pages.pdf"), "wb") as file:
        file.write(text_pdf(pages, fonts))


def large_image_file():
    """8000 x 6400 pixels (51.2 megapixels), a frame and one line of text (M45)."""
    image = Image.new("L", (8000, 6400), 255)
    draw = ImageDraw.Draw(image)
    draw.rectangle([40, 40, 7960, 6360], outline=0, width=12)
    box = draw.textbbox((400, 400), "Großes Bild, 51,2 Megapixel", font=font(220))
    draw.text((400, 400), "Großes Bild, 51,2 Megapixel", font=font(220), fill=0)
    image.save(os.path.join(HERE, "large-image.png"), optimize=True)
    return list(box)


def main():
    image, boxes = scan_image()
    ccitt_files(image)
    jbig2_file(image)
    jpx_file(image)
    standard_font_file()
    cjk_file()
    active_content_file()
    many_pages_file()
    large = large_image_file()
    info = {
        "scan": {"width": SCAN_W, "height": SCAN_H, "dpi": 150, "boxes": boxes},
        "large-image.png": {"width": 8000, "height": 6400, "text": large},
    }
    with open(os.path.join(HERE, "selfmade.json"), "w", encoding="utf-8", newline="\n") as file:
        json.dump(info, file, ensure_ascii=False, indent=2)
        file.write("\n")


if __name__ == "__main__":
    main()
