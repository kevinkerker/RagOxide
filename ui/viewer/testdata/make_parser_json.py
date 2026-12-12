"""Freezes the parser output for the test files of the document view (ADR 0224).

    cargo build --release -p kb-parse
    set RAGOXIDE_TEST_MODELS_DIR=<copy of models-v1>
    python make_parser_json.py <path of kb-parse-dump.exe>

Writes `parser/<file name>.json`: the `Document` that `kb-parse-dump` prints, for two
large files reduced to the part the tests use (named below). The source files are read
from `corpus/documents/`, `kb-parse/testdata/` and this folder; the tests read them from
there at run time and never copy them. `source.path` is written relative to the repository.
Afterwards `pnpm exec prettier --write viewer/testdata/parser` formats the files.
"""

import json
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.normpath(os.path.join(HERE, "..", "..", ".."))

FILES = [
    "corpus/documents/de-eu-amtsblatt-l-141-2013.pdf",
    "corpus/documents/en-arxiv-2203-01017v2-tableformer.pdf",
    "corpus/documents/de-gvbl-berlin-1954-s0293.jpg",
    "corpus/documents/de-destatis-grunddaten-krankenhaeuser-2120611257005.xlsx",
    "kb-parse/testdata/frames-text.pdf",
    "kb-parse/testdata/frames-scan.pdf",
    "kb-parse/testdata/pages.tif",
    "kb-parse/testdata/single.tif",
    "kb-parse/testdata/exif6-150dpi.jpg",
    "kb-parse/testdata/exif6-nodpi.jpg",
    "kb-parse/testdata/portrait-300dpi.png",
    "ui/viewer/testdata/ccitt-g4.tif",
    "ui/viewer/testdata/ccitt-g4.pdf",
    "ui/viewer/testdata/jbig2.pdf",
    "ui/viewer/testdata/jpx.pdf",
    "ui/viewer/testdata/standard-fonts.pdf",
    "ui/viewer/testdata/cjk.pdf",
    "ui/viewer/testdata/active-content.pdf",
    "ui/viewer/testdata/many-pages.pdf",
    "ui/viewer/testdata/large-image.png",
]

# Pages of the Official Journal the tests use: the split table (29) and Article 3 over
# the column break (40) with their neighbours. `pages` stays complete.
AMTSBLATT_PAGES = {29, 39, 40, 41}
# Sheets of the hospital workbook the tests use (the full output has 93 MB).
DESTATIS_SHEETS = {"Titel", "23111-b01", "23111-b02"}


def reduce(name, document):
    if name == "de-eu-amtsblatt-l-141-2013.pdf":
        document["elements"] = [
            e for e in document["elements"] if any(a["page"] in AMTSBLATT_PAGES for a in e["anchors"])
        ]
    elif name.startswith("de-destatis-"):
        document["elements"] = [
            e for e in document["elements"] if any(a["sheet"] in DESTATIS_SHEETS for a in e["anchors"])
        ]
    return document


def main():
    dump = sys.argv[1]
    os.makedirs(os.path.join(HERE, "parser"), exist_ok=True)
    for path in FILES:
        name = os.path.basename(path)
        output = subprocess.run([dump, os.path.join(REPO, path)], capture_output=True, check=True).stdout
        document = reduce(name, json.loads(output))
        # The dump names the file with its absolute path; the test data keep the path
        # relative to the repository, so no user path lands in the repository (M67).
        document["source"]["path"] = path
        with open(os.path.join(HERE, "parser", f"{name}.json"), "w", encoding="utf-8", newline="\n") as file:
            json.dump(document, file, ensure_ascii=False, separators=(",", ":"))
            file.write("\n")
        print(name, len(document["pages"]), "pages", len(document["elements"]), "elements")


if __name__ == "__main__":
    main()
