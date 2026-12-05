# 0190: Bei einer Junction zählen ihre eigenen Attribute, nicht die ihres Ziels

- **Datum:** 2026-12-05
- **Status:** angenommen, ergänzt [0173](0173-versteckte-system-und-sperrdateien-ueberspringen.md) und [0175](0175-junctions-folgen-symbolischen-links-nicht.md)

## Kontext

Nach ADR 0173 werden Ordner mit dem Attribut „versteckt“ oder „System“ unterhalb eines überwachten Ordners übergangen. Ob das für eine Junction an ihren eigenen Attributen oder an denen ihres Ziels hängt, sagen weder ADR 0173 noch ADR 0175. Windows legt im Benutzerprofil Junctions mit beiden Attributen an (etwa „Anwendungsdaten“) (`docs/abnahme-kb-core.md`, Fassung 12, K49, K50 und Entscheidung K12-3).

## Betrachtete Optionen

1. **Empfehlung:** Es zählen die Attribute der Junction selbst, nicht die ihres Ziels, wie beim überwachten Ordner, dessen eigene Attribute nicht zählen; unterhalb des Ziels gilt K49 normal.
2. **State of the Art:** wie ein Durchlauf, der Junctions folgt (`std::fs::metadata` liefert die Attribute des Ziels): es zählen die des Ziels.
3. **Minimal invasiv:** Der Vertrag schweigt, H legt es im README fest; Mock und H können verschieden entscheiden.
4. **Disruptiv:** Beide zählen; eine Junction wird übergangen, wenn sie oder ihr Ziel versteckt oder System ist.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- Eine Junction mit dem Attribut „versteckt“ oder „System“ wird übergangen, gleich wie ihr Ziel aussieht; die Junctions im Benutzerprofil, die Windows mit beiden Attributen anlegt, werden damit nicht betreten. Eine sichtbare Junction auf einen versteckten Ordner wird betreten, sofern keine andere Regel dagegen steht (K50, Fall (13)).
- Unterhalb des Ziels gilt ADR 0173 für jeden Eintrag wie sonst.
- Die Attribute werden am Eintrag der Junction gelesen, ohne ihr zu folgen.
- Umgesetzt in `docs/abnahme-kb-core.md` Fassung 12 (K50) und in `docs/abnahme-kb-ingest.md` (Änderungsantrag Teil b, H45).
