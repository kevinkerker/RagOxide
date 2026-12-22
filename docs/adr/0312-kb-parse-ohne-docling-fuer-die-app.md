# 0312: `kb-parse` ohne docling.rs für die App

- **Datum:** 2026-12-22
- **Status:** vorgeschlagen (Projektmanager in der Nachtsession; Bestätigung durch den Inhaber offen)

## Kontext

Die Prüfung von Paket O (erster Durchgang, `docs/pruefung/app.md`) fand O12 FAIL: Die App bindet über die Bibliothek `kb-parse` auch `docling-pdf` und `docling-onnx` (mit ONNX Runtime) ein, obwohl nur `kb-parse-worker` sie aufruft. Das vergrößert die Programmdatei und widerspricht O12.

## Betrachtete Optionen

1. **Feature in `kb-parse` (Standard an), das docling.rs und den Worker-Teil einschaltet; die App bindet `kb-parse` ohne dieses Feature ein (Empfehlung).**
2. Worker in ein eigenes Crate auslagern: sauberer Schnitt, aber größerer Umbau von Paket A.
3. Abweichung annehmen und O12 anpassen.

## Entscheidung

Option 1, vorbehaltlich der Bestätigung durch den Inhaber.

## Folgen

- Kleine Änderung an Paket A (Feature, `cfg` an den Stellen mit docling.rs), Tests von A laufen mit Standard-Features unverändert; der Bau des Workers nutzt das Feature.
- Die Nacharbeit von O prüft mit `cargo tree -p ragoxide-app -e normal -i docling-pdf`, dass nichts mehr eingebunden ist.
