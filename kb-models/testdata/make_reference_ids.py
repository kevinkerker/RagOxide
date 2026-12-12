"""Reference token ids from the Python tokenizers library for the real-model tests.

Writes `gte-pairs.json` next to this script: pairs (query, second sequence) encoded with
the `tokenizer.json` of gte-multilingual-reranker-base, truncation and padding switched
off (criterion C41). Prints the token counts of the five fixed German texts of criterion
C19 with the `tokenizer.json` of embeddinggemma-2 (without special tokens); they are
written into the test by hand.

Usage, with the folder of real models in the layout `<id>/<path>`:

    pip install tokenizers==0.23.3
    python make_reference_ids.py <model folder>
"""

import json
import os
import sys

from tokenizers import Tokenizer

HERE = os.path.dirname(os.path.abspath(__file__))

# Second sequences as kb-models builds them: `{heading}\n{text}`, or only the text.
PAIRS = [
    ("Ab welchem Alter kann man Bundespräsident werden?", "Wählbar ist jeder Deutsche, der das Wahlrecht zum Bundestage besitzt und das vierzigste Lebensjahr vollendet hat."),
    (
        "Ist die Würde des Menschen geschützt?",
        "I. - Die Grundrechte / Art 1\n(1) Die Würde des Menschen ist unantastbar. Sie zu achten und zu schützen ist Verpflichtung aller staatlichen Gewalt.",
    ),
    ("Prüffristen für Leitern", "Prüfung / Leitern und Tritte\nLeitern sind jährlich durch eine befähigte Person zu prüfen; Mängel werden dokumentiert."),
    ("Umlaute: äöü ß ÄÖÜ", "Überschrift mit Emoji 😀 / Teil\nText mit Ziffern 2025, Komposita wie Datennutzungsvertrag und Bundestagsabgeordnete."),
]

# A pair whose second sequence is far over 512 tokens; kb-models cuts its text at the end.
LONG_QUERY = "Wie oft wird geprüft?"
LONG_SECOND = "Prüfung / Wiederholung\n" + " ".join(["Wort"] * 1000)

GERMAN_TEXTS = [
    "Die Würde des Menschen ist unantastbar.",
    "Größere Gefäße müssen regelmäßig geprüft werden.",
    "Bundestagsabgeordnete und Datennutzungsvertrag",
    "Am 23. Februar 2025 lag die Wahlbeteiligung bei 82,5 Prozent.",
    "Straße, Maß und Fuß: Übung macht den Meister.",
]


def main():
    models = sys.argv[1]
    gte = Tokenizer.from_file(os.path.join(models, "gte-multilingual-reranker-base", "tokenizer.json"))
    gte.no_truncation()
    gte.no_padding()
    records = []
    for query, second in PAIRS + [(LONG_QUERY, LONG_SECOND)]:
        encoding = gte.encode(query, second, add_special_tokens=True)
        records.append(
            {
                "query": query,
                "second": second,
                "input_ids": encoding.ids,
                "token_type_ids": encoding.type_ids,
            }
        )
    with open(os.path.join(HERE, "gte-pairs.json"), "w", encoding="utf-8", newline="\n") as out:
        json.dump(records, out, ensure_ascii=False, indent=1)
        out.write("\n")

    gemma = Tokenizer.from_file(os.path.join(models, "embeddinggemma-2", "tokenizer.json"))
    for text in GERMAN_TEXTS:
        print(len(gemma.encode(text, add_special_tokens=False).ids), json.dumps(text, ensure_ascii=False))


if __name__ == "__main__":
    main()
