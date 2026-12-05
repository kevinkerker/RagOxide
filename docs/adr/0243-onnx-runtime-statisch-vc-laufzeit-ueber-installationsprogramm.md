# 0243: ONNX Runtime bleibt statisch, DirectML kommt aus dem System, die Visual-C++-Laufzeit über ihr Installationsprogramm

- **Datum:** 2026-12-05
- **Status:** angenommen, ergänzt [0164](0164-onnx-runtime-wie-gemessen-statisch.md)

## Kontext

ONNX Runtime 1.31.0 ist über `ort` statisch eingebunden; ADR 0164 lässt Paket O über `load-dynamic` entscheiden. Die Programme mit ONNX Runtime importieren `DirectML.dll` und die Visual-C++-Laufzeit (`MSVCP140`, `MSVCP140_1`, `VCRUNTIME140`, `VCRUNTIME140_1`). Microsoft erlaubt die Laufzeit app-lokal, rät aber davon ab, weil Windows Update sie dann nicht pflegt; ihr übliches Installationsprogramm braucht Admin-Rechte. Mit ADR 0239 und 0252 sind Admin-Rechte bei der Installation akzeptiert.

## Betrachtete Optionen

1. **Eigene Empfehlung:** ONNX Runtime statisch wie gemessen, `DirectML.dll` aus `System32`, die vier Visual-C++-DLLs app-lokal neben den Programmen.
2. **State of the Art:** `load-dynamic` mit der offiziellen `onnxruntime.dll` nur für die CPU; Änderung an C und A.
3. **Minimal invasiv:** wie Option 1, aber die Visual-C++-Laufzeit über ihr Installationsprogramm im Installer; braucht Admin-Rechte.
4. **Disruptiv:** statische C-Laufzeit für alle eigenen Programme.

## Entscheidung

Option 1, mit der Visual-C++-Laufzeit wie in Option 3 über ihr offizielles Installationsprogramm, weil Admin-Rechte akzeptiert sind (Inhaber, 2026-12-05).

## Folgen

- Kein `load-dynamic`; der offene Punkt aus ADR 0164 ist entschieden. Keine Änderung an C und A; ONNX Runtime steckt zweimal im Installer (App und Worker).
- `DirectML.dll` wird nicht mitgeliefert, auch nicht die Kopie, die der Bau von `ort` neben das Programm legt, sofern der Smoke-Test bestätigt, dass die Fassung aus `System32` reicht. Sonst steht die Abweichung mit Begründung im Bericht.
- Der Installer bringt das offizielle Installationsprogramm der Visual-C++-Laufzeit (2015 bis 2022, x64) mit und führt es aus, wenn die Laufzeit fehlt oder älter ist. Die Fassung ist mindestens die des neuesten Toolsets der mitgelieferten Programme. Im Programmordner liegen keine Visual-C++-DLLs.
- Windows Update pflegt die Laufzeit. Sie ist eine gemeinsame Komponente des Systems mit eigenem Eintrag unter „Apps“ und bleibt nach der Deinstallation der App.
- Wie das Installationsprogramm mit dem MSI verbunden wird, legt Paket O fest und belegt es im Smoke-Test.
- Offen bleiben als Lizenzpunkte vor einer Weitergabe die Bedingungen für das Weitergeben des Installationsprogramms und, falls doch mitgeliefert, von `DirectML.dll` (`docs/todo.md`).
