# 0287: In Paket D gilt `ResourceBusy` nur bei Freigabe- und Sperrverletzung

- **Datum:** 2026-12-12
- **Status:** angenommen, ergänzt [0280](0280-allgemeine-fehlerart-resource-busy.md)

## Kontext

Nach ADR 0280 meldet Paket D eine Modelldatei, die ein anderes Programm hält, als `ResourceBusy` statt `Io`. D erkennt das heute mit `is_in_use` (`kb-hub/src/errors.rs`) an drei Fehlercodes von Windows: `ERROR_SHARING_VIOLATION`, `ERROR_LOCK_VIOLATION` und `ERROR_ACCESS_DENIED`. Dieselbe Funktion steuert, wie lange D ein Umbenennen oder Löschen wiederholt (`retry_in_use` in `kb-hub/src/files.rs`). `ERROR_ACCESS_DENIED` heißt meist, dass Rechte fehlen; Wiederholen hilft dann nicht.

## Betrachtete Optionen

1. **Nur Freigabe- und Sperrverletzung (gewählt):** `ResourceBusy` bei `ERROR_SHARING_VIOLATION` und `ERROR_LOCK_VIOLATION`. `ERROR_ACCESS_DENIED` bleibt `Io`.
2. **Wie heute alle drei:** Virenscanner melden kurz auch `ERROR_ACCESS_DENIED`. Fehlende Rechte erschienen dann als „belegt“, und ein Aufrufer wartet vergeblich.
3. **`ERROR_ACCESS_DENIED` fünfmal in 1 s wiederholen:** danach `Io`. Mehr Logik für einen seltenen Fall.
4. **Der Bau-Agent entscheidet:** im Bericht begründet.

## Entscheidung

Option 1 (Inhaber, 2026-12-12).

## Folgen

- K70, Teil D, in `docs/abnahme-kb-core.md` legt die zwei Codes fest. Ein Test belegt: Freigabe- oder Sperrverletzung ergibt `ResourceBusy`, `ERROR_ACCESS_DENIED` ergibt `Io`.
- Die Wiederholung in `retry_in_use` bleibt, wie sie ist; die Entscheidung betrifft nur die Art des Fehlers, der nach den Wiederholungen bleibt. Ob D die Funktion dafür teilt, entscheidet der Bau.
- Andere Pakete, die künftig `ResourceBusy` melden, folgen derselben Regel: nur, wenn ein anderer die Ressource hält, nicht bei fehlenden Rechten.
