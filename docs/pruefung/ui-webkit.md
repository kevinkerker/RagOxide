# Prüfbericht Oberfläche in WebKit (B16, ADR 0306)

## Erster Durchgang (2026-12-23)

- Datum: 2026-12-23
- Commit/Bereich: Branch `e2e-webkit`, HEAD `e939b8e` (Commits `0291113`, `0fb7760`, `4cf6b2c`, `4f95f9b`, `e939b8e`). Geprüft wurde `git diff origin/main...origin/e2e-webkit`: 17 Dateien unter `ui/` (191+/49−).
- Spezifikation: KC68-mac (`docs/abnahme-ui-chat.md`), L41-mac (`docs/abnahme-ui-library.md`), M60-mac (`docs/abnahme-ui-viewer.md`), S04-mac (`docs/abnahme-schnittstelle.md`), ADR 0306 und ADR 0300, Frage M5 in `docs/mac-release-plan.md`.
- Umgebung: MacBook Pro M6 (12 Kerne), macOS, Playwright 1.65.1 mit Chromium 1255 und WebKit 2388, Node 26. Systemeinstellung „Tastaturnavigation“ aus (`AppleKeyboardUIMode` nicht gesetzt).
- Arbeitsweise: Im Worktree wurde nichts geändert außer diesem Bericht. Gegenproben liefen in einem zweiten, temporären Worktree im Scratchpad auf Port 5188; er ist wieder entfernt. Eigene Läufe auf Port 5187, nach jedem Lauf war der Port frei und kein eigener Vite- oder Playwright-Prozess mehr da.
- **Gesamtergebnis: FAIL** (B1: neuer Wettlauf im Mitlaufen durch die Entprellung von `scrollend`, auch in Chromium)

### Gesamturteil

Die Suite läuft auf macOS vollständig in WebKit und in Chromium, ohne Ausnahme außer den Windows-Tests. Alle Prüfbefehle sind grün, die drei geänderten Mitlauf-Tests halten 20 Wiederholungen in beiden Browsern. Alle drei Produktänderungen haben eine wirksame Gegenprobe.

Ein FAIL:

1. **B1 (KC78):** Die Entprellung von `scrollend` (`SETTLE_MS`) bricht ab, sobald sich `movingAt` ändert. Das setzt aber auch eine Eingabe, die gar nicht scrollt, etwa eine Taste im Stufenmenü, ein Rad am Anschlag oder der Nachlauf eines Touchpads. Danach bleibt `scrolling` hängen. Ein letzter Zuwachs in den folgenden 250 ms wird erst nach 5 s nachgeholt. Das gilt auch in Chromium, vorher folgte die Ansicht sofort. Reproduktion unten.

Offen und nicht Teil dieses Branches: die Sichtung in der gebauten Desktop-App (NICHT TESTBAR) und der WebKit-Lauf in der CI auf macOS (wartet auf B1 „CI“, Branch `mac-ci-hub`).

### Kriterien

| ID | Kriterium | Ergebnis | Nachweis |
|---|---|---|---|
| KC68-mac | Browser-Tests auf macOS in Chromium und zusätzlich in WebKit, Umfang nach M5 (ganze Suite) | PASS (Browser-Teil) | Eigener Lauf beider Projekte: 376 bestanden, 10 übersprungen, 0 rot (5,8 min). Je Projekt laufen 188 Tests, übersprungen sind nur die Windows-Tests und die Messungen (siehe „Übersprungene Tests“). Chat-Tests in WebKit alle grün. |
| KC68-mac | Sichtung in der gebauten Desktop-App mit Bildschirmfotos nach KC65 | NICHT TESTBAR | Auf dem Branch und auf dem Rechner gibt es keine gebaute macOS-App (`target/release/bundle/macos/*.app` fehlt in allen Worktrees). Die Paketierung kommt aus B12 (Branch `mac-dmg`, nicht gemergt). Dieser Sitzung fehlt außerdem ein Werkzeug, mit dem sich eine Desktop-App bedienen lässt. Der Branch beansprucht die Sichtung auch nicht (keine Bildschirmfotos, kein Eintrag in den Berichten). |
| L41-mac | Wie KC68-mac für die Bibliothek | PASS (Browser-Teil) | Alle Tests unter `library/e2e/` und `settings/e2e/` grün in WebKit und Chromium. Die Anpassung von L34 ist reine Testtechnik (Wahl+Tab, siehe Hinweis H1). |
| L41-mac | Sichtung in der Desktop-App mit nativem Ordnerdialog | NICHT TESTBAR | Wie oben: keine gebaute App. |
| M60-mac | Wie KC68-mac für die Dokumentansicht | PASS (Browser-Teil) | Alle Tests unter `viewer/e2e/` grün in beiden Projekten, darunter alle 16 Varianten von „states in … (M55, M57)“. Gegenprobe G1 macht WebKit rot. Bildschirmfotos angesehen (siehe „Select-Höhe“). |
| M60-mac | PDF-Anzeige mit Worker und CSP einmal in der gebauten Desktop-App gesichtet | NICHT TESTBAR | Wie oben: keine gebaute App. |
| S04-mac | S04 mit WKWebView, eigene Verbindungen von WKWebView werden in O35-mac mitgeschnitten | PASS (Browser-Teil), Rest NICHT TESTBAR | Die Wächter gegen fremde Anfragen laufen jetzt auch in WebKit und prüfen den Ursprung aus `baseURL` statt fest `localhost:5173`: KC24, „Literata is embedded and loads without network“ (dort mit `page.route`, das alles außerhalb von `baseURL` abbricht), `watch()` im Viewer, `guard` in `library` und `settings`. In WebKit kein Fund. Die eigenen Verbindungen von WKWebView lassen sich nur in der App mitschneiden (O35-mac). |
| ADR 0306 | Ganze Suite zusätzlich in WebKit, Abweichungen beheben statt ausnehmen | PASS mit Hinweis H2 | Keine Ausnahme nur für WebKit, kein `test.skip` nach Browser. Zwei Abweichungen der Oberfläche sind behoben (Select-Höhe, Mitlaufen). Die übrigen Anpassungen sind Testtechnik und gelten nur in WebKit. Was nach ADR 0306 fehlt: Der Lauf „in der CI auf macOS“ existiert noch nicht, siehe H2. |
| ADR 0300 | CI auf Windows bleibt grün, Windows-Kriterien unverändert | PASS | CI 51356711439 auf `e939b8e`: beide Jobs grün. UI-Job auf `windows-latest`, `pnpm e2e` nur noch Projekt `chromium` (Edge): 191 bestanden, 2 übersprungen (die Messungen). Die KC78-Tests mit Scrollleisten liefen dort mit. |

### Übersprungene Tests

Die „10 übersprungenen KC78-Scrollbar-Tests“ sind in Wahrheit 6 KC78-Tests und 4 Messungen. Je Projekt sind es 5:

- `KC78 the thumb held still, then dragged up, stops following` (960 px, 560 px) und `KC78 a very short click on the scroll bar track stops following`. Bedingung ist `process.platform !== "win32"`, und die stand schon auf `main` so. Diese Tests starten selbst Edge mit echten Scrollleisten, und macOS hat überlagerte Scrollleisten ohne Breite. Die Abnahme nimmt genau diese beiden Scrollbar-Tests (drei Varianten) aus und vergibt ZURÜCKGESTELLT (Windows, ADR 0298, ADR 0300). In der Windows-CI liefen sie grün. **Begründet.**
- `viewer/e2e/bundle.spec.ts` Z. 373 und 395: Messungen, die nur mit `VIEWER_MEASURE=1` laufen. Sie sind nach M62 ausgenommen, unabhängig vom Browser. **Begründet.**

Der Branch hat keinen Test neu übersprungen (`grep -n "skip"` in allen Specs, Vergleich mit `main`).

### Produktänderungen

**1. Select-Höhe (M55), `SheetView.svelte` und `WholePages.svelte`:** `height: var(--target)` neben `min-height`.
- `--target` ist `44px`, Schrift `13px` und Zeilenhöhe `18px`, alles in px. Die feste Höhe schneidet also auch bei größerer Schrift nichts ab.
- In Chromium hatte `min-height` schon 44 px ergeben. Das Bildschirmfoto `m57-wide-900-light-de-whole-page.png` aus Chromium zeigt dieselbe Leiste wie vorher: Zoomfeld, „Ausschnitt“ und Seitenfeld sind gleich hoch.
- In WebKit ist das Zoomfeld „Seitenbreite“ jetzt so hoch wie „Ausschnitt“ und „Zur Stelle“, mit dem nativen Doppelpfeil.
- Die Blattwahl erscheint im Beispiel nicht, weil die Mappe nur ein Blatt hat. Sie ist durch den Test belegt (Gegenprobe G1, `sheet: control size`).
- **PASS.**

**2. Entprellung von `scrollend` (`SETTLE_MS` = 50 ms), `Chat.svelte`:** Ein `scrollend` zählt erst, wenn 50 ms lang `movingAt` gleich bleibt.
- Die Gegenprobe G2 bestätigt die Ursache, die der Bericht nennt.
- **Aber:** `movingAt` setzt nicht nur `onScroll`, sondern auch `open()`, also jede Eingabe (Rad, Taste aus `SCROLL_KEYS`, Berührung, Druck auf die Scrollleiste), auch wenn sie nichts scrollt. Kommt eine solche Eingabe in den 50 ms nach `scrollend`, verwirft der Timer das Ende. `scrolling` bleibt dann `true`, bis wieder ein `scrollend` kommt. In dieser Zeit bricht `catchUp()` sofort ab (`if (!atEnd || scrolling) return;`).
- Ein Zuwachs in den 250 ms nach der Eingabe wird dann nicht nachgeholt. Erst der Timer `lapse` nach 5 s (HOLD_MS) führt die Ansicht ans Ende, und dabei geht der gehaltene kleine Schritt verloren.
- Vorher setzte `scrollend` `scrolling` sofort zurück, und `catchUp` folgte nach 250 ms.
- Das ist ein neuer Wettlauf, auch in Chromium. → **B1, FAIL.**
- Realistisch ist er vor allem auf dem Mac: Ein Touchpad schickt nach dem Anschlag noch Rad-Ereignisse aus dem Nachlauf, ohne zu scrollen. Ebenso kann jemand nach einem kleinen Bildlauf im Stufenmenü mit den Pfeiltasten wählen, während die Antwort endet (Fußzeile nach `done`).

**3. Rad-Ende 100 ms vor dem Zeitstempel (`INPUT_LAG_MS`), `Chat.svelte`:** `endTop = max(min(endAt(t), endAt(t − 100)), stopEnd)`.
- Die Änderung lockert nur die Bedingung für das Wiederaufnehmen. Das Ende muss nicht mehr das zum Zeitpunkt der Eingabe sein, auch das bis zu 100 ms ältere Ende zählt, aber nie eines vor dem Ende beim Anhalten.
- Das Anhalten selbst bleibt unverändert, denn es misst gegen `followTop`, nicht gegen `endTop`.
- In Chromium lässt die Änderung das Mitlaufen also höchstens um den Zuwachs von 100 ms früher wieder einsetzen. Das ist eine Lockerung im Rahmen von KC78 („wieder am Ende“), keine neue Lage, in der Mitlaufen fälschlich endet.
- Einen neuen Wettlauf habe ich nicht gefunden. Gegenprobe G3 wirkt.
- **PASS.**

### Gegenproben

Alle Gegenproben liefen im temporären Worktree, die Wiederholungen unter Last (`--workers=12`).

| Nr. | Änderung | Lauf | Ergebnis |
|---|---|---|---|
| G1 | `height: var(--target)` in beiden Dateien entfernt | `viewer/e2e/layout.spec.ts --grep M55`, beide Projekte | Chromium 16/16 grün. WebKit rot mit `whole-page: control size` (`select "Seitenbreite…" 106×21`) und `sheet: control size`: 15 rot, die 16. Variante brach ab, weil die Umgebung den Arbeitsordner löschte (Fremdeinwirkung im Scratchpad, siehe „Nicht geprüft“). → wirkt |
| G2 | `onScrollEnd` wie auf `main` (ohne `SETTLE_MS`) | WebKit, „follow-up in a stored chat“, „keys a menu“, „follows a growing answer“, „small steps“, je 15× | 11 von 150 rot (`expect(keyed.distance).toBeGreaterThan(48)` Z. 1188, 9×; `stopped.distance` Z. 1245, 2×; erhalten 1 bis 40 px). Ohne Last 0 von 80. Gegenstück: Branch-Code, gleicher Lauf unter gleicher Last: 150/150 grün. → wirkt |
| G3 | `INPUT_LAG_MS` entfernt (`endTop = max(endAt(t), stopEnd)`) | WebKit, „small steps“, „follows a growing answer“, „back at the end with the wheel …“, je 20× | 5 von 140 rot, alle „small steps … (960 px)“ Z. 1270: Abstand 7554 bis 8184 statt 0, das Mitlaufen setzt nicht wieder ein. → wirkt |
| G4 (B1) | eigener Test: kleiner Radschritt, `scrollend`, 20 ms später Pfeil ab ohne Bildlauf, 40 ms später der letzte Absatz | beide Projekte je 3×, Branch-Code und Code wie auf `main` | Branch: nach 1,5 s 112 px vor dem Ende (6/6), erst nach 6 s 0. `main`-Fassung von `onScrollEnd`: nach 1,5 s 10 px (der gehaltene Schritt, 6/6). |

**Reproduktion B1** (Test am Ende von `ui/chat/e2e/chat.spec.ts` anhängen, nutzt die Helfer dort):

```ts
test("PROBE scrollend then a non-scrolling input within 50 ms, then the last growth", async ({ page }) => {
  test.setTimeout(60_000);
  await page.setViewportSize({ width: 960, height: 800 });
  await page.goto("/");
  await openChat(page, "Wie hoch ist das Budget?");
  await streamByHand(page);
  await ask(page, "stream: Folgefrage");
  const answer = page.locator("#answer article").nth(1);
  await page.waitForFunction(() => "__paragraphs" in globalThis);
  await page.evaluate(() => (globalThis as any).__paragraphs(20));
  await expect(answer).toContainText("Absatz 20:");
  await expect.poll(async () => Math.round((await threadEnd(page)).distance)).toBe(0);
  await page.waitForTimeout(1000);
  await page.evaluate(async () => {
    let box = document.querySelector<HTMLElement>("#answer .thread");
    while (box && !["auto", "scroll"].includes(getComputedStyle(box).overflowY)) box = box.parentElement;
    const pause = (ms: number) => new Promise((r) => setTimeout(r, ms));
    box!.dispatchEvent(new WheelEvent("wheel", { deltaY: -10, bubbles: true }));
    const scrolled = new Promise((r) => box!.addEventListener("scroll", r, { once: true }));
    box!.scrollTop -= 10;
    await scrolled;
    box!.dispatchEvent(new Event("scrollend"));
    await pause(20); // a key that scrolls nothing
    document.body.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }));
    await pause(40); // the last growth
    (globalThis as any).__paragraphs(1);
  });
  await expect(answer).toContainText("Absatz 21:");
  await page.waitForTimeout(1500);
  expect(Math.round((await threadEnd(page)).distance)).toBeLessThanOrEqual(48); // Branch: 112
});
```

`E2E_PORT=5188 CI=1 pnpm exec playwright test chat/e2e/chat.spec.ts --grep PROBE` → auf `e939b8e` in Chromium und WebKit rot (112 > 48). Mit `onScrollEnd` wie auf `main` grün (10).

Möglicher Ansatz, nicht umgesetzt: Die Entprellung misst gegen einen eigenen Zeitpunkt, den nur `onScroll` setzt, nicht gegen `movingAt`. Oder sie setzt `scrolling` auch dann zurück, wenn nach dem Abbruch kein Scroll-Ereignis mehr kommt.

### Testtechnik nur in WebKit

- **Wahl+Tab (`tab()` in drei Dateien):** In Chromium gleich wie vorher (`Tab`). In WebKit prüfen L34, M53/M54 und KC61 die Reihenfolge im Modus „alle Bedienelemente“, den Tastaturnutzer auf dem Mac einschalten. Die geprüfte Aussage (Reihenfolge, Erreichbarkeit jedes Elements) bleibt gleich stark. Nicht geprüft wird in WebKit das Standardverhalten ohne Tastaturnavigation. Siehe H1.
- **Tasten 50 ms halten (`scrollWithKey`, Pfeil hoch in „small steps“, zwei Pfeiltasten im Viewer):** Playwright drückt sonst ohne Dauer, eine Hand hält mindestens etwa 50 ms. Die Zusicherungen (Abstand > 48 px, `scrollTop` wächst) sind unverändert. In Chromium bewirkt die Haltezeit nichts, weil Chromium bei `keydown` scrollt; dort sind die Tests grün. **Keine Schwächung.**
- **Rad direkt nach Bildlauf (`wheel()`):** In WebKit wartet der Test vor einem einzelnen Rad-Ereignis, bis der Faden gescrollt hat (Mitlaufen) oder 200 ms Ruhe war, damit das Ereignis nicht mit dem eigenen Bildlauf zusammenfällt. In Chromium gleich wie vorher, und dichte Folgen (unter 100 ms Abstand) bleiben unverändert.
  - Das schwächt die Aussage für WebKit in einem Punkt: Ein Rad-Ereignis, das genau auf einen eigenen Bildlauf trifft, wird in WebKit nicht mehr geprüft.
  - Laut Bericht verwirft WebKit es ganz; für den Nutzer geht dann der erste Rastschritt verloren. Eine echte Folge von Ereignissen fängt das auf.
  - Das ist eine Eigenschaft von WebKit, keine des Codes. Der Bericht `ui/chat/BERICHT.md` nennt sie offen. **Hinnehmbar, Hinweis H3.**

### Wiederholungen

`E2E_PORT=5187 CI=1 pnpm exec playwright test chat/e2e/chat.spec.ts --grep "follows a growing answer|follow-up in a stored chat|small steps of the wheel" --repeat-each=20` ergibt 8 Tests (3 + 3 + 2 Breiten) × 20 × 2 Projekte = **320 von 320 grün** (15,0 min).

Unter Last (`--workers=12`, WebKit, dazu „keys a menu“) 150 von 150 grün (siehe G2).

### Prüfbefehle (Worktree, `ui/`)

| Befehl | Ergebnis |
|---|---|
| `pnpm lint` | EXIT 0, ESLint und Prettier sauber |
| `pnpm check` | 530 Dateien, 0 Fehler, 0 Warnungen |
| `pnpm test` | 26 Dateien, 466 Tests grün |
| `pnpm build` | gebaut, keine Warnung |
| `E2E_PORT=5187 CI=1 pnpm exec playwright test --reporter=line --global-timeout=1800000` | 376 bestanden, 10 übersprungen, 0 rot, 5,8 min |
| CI 51356711439 (`e939b8e`) | beide Jobs grün; UI auf Windows, `pnpm e2e` (Edge): 191 bestanden, 2 übersprungen |

### `E2E_PORT`, `baseURL` und Vite direkt

- `E2E_PORT` stellt `baseURL` und den Port von Vite ein. Alle festen `localhost:5173` in den Tests sind durch `baseURL` ersetzt (`grep -rn 5173` in den Specs: kein Treffer mehr).
- Die Route in `frame.spec.ts` (`!url.href.startsWith(baseURL)`) entspricht dem alten regulären Ausdruck.
- `vite --port ${PORT}` statt `pnpm dev`: Nach allen eigenen Läufen (ganzer Lauf, 20×-Lauf, Gegenproben) war der Port frei, und `ps` fand keinen übrig gebliebenen Vite- oder Playwright-Prozess. **Behoben.**
- Nebenbefund: `vite` muss auf dem `PATH` liegen. Das ist mit `pnpm exec`/`pnpm e2e` der Fall, mit einem direkten Aufruf von `node_modules/.bin/playwright` nur, wenn `node_modules/.bin` im `PATH` steht. Kein Mangel, die README nennt nur `pnpm e2e`.

### Befunde

**B1 (FAIL, KC78): `scrollend` wird nach einer Eingabe ohne Bildlauf verworfen, `scrolling` bleibt hängen, und der letzte Zuwachs folgt erst nach 5 s.**
- Ursache: `onScrollEnd` vergleicht mit `movingAt`, das auch `open()` setzt (`Chat.svelte`, `onScrollEnd` und `open`).
- Gilt in WebKit und Chromium.
- Reproduktion und Gegenstück oben (G4).
- KC78 verlangt, dass die Ansicht jedem Zuwachs folgt. Der achte Durchgang verlangt, dass ein Zuwachs in den 250 ms nachgeholt wird, „auch wenn danach nichts mehr wächst“. Das wird hier bis zu 5 s verletzt.

### Hinweise

**H1 (Zugänglichkeit, kein FAIL):**
- In WKWebView erreicht Tab ohne die Systemeinstellung „Tastaturnavigation“ nur Textfelder und Listen. Knöpfe, Stufenmenü, Filter und Zitatmarken erreicht man dann nur mit Wahl+Tab. In der Desktop-App gilt dasselbe, denn WebKit übernimmt die Einstellung des Systems.
- Das ist die Konvention von macOS und gilt für jede Mac-App und Safari. Tastaturnutzer schalten die Einstellung ein. Eine App-Einstellung, die das für Knöpfe umgeht, gibt es in WKWebView nicht öffentlich.
- Die Abnahmen verlangen das Verhalten ohne die Einstellung nicht. Trotzdem sollte es im Handbuch-Teil zu macOS stehen (B15): „Tastaturnavigation einschalten oder Wahl+Tab“. Wer das nicht weiß, hält die App für nicht per Tastatur bedienbar.

**H2 (ADR 0306, CI):**
- ADR 0306 und die Empfehlung in KC68-mac verlangen den WebKit-Lauf „in der CI auf macOS“. Die CI hat bisher nur Jobs auf `windows-latest`. Der macOS-Job ist B1 „CI“ (Branch `mac-ci-hub`, nicht gemergt).
- Außerdem läuft `pnpm e2e` jetzt nur noch `--project=chromium`. Ein künftiger macOS-Job muss also ausdrücklich `pnpm e2e --project=webkit` aufrufen, sonst läuft WebKit nie automatisch.
- Das sollte in B1 als Kriterium stehen.

**H3:** Siehe „Rad direkt nach Bildlauf“: Ein Rad-Ereignis, das auf einen eigenen Bildlauf des Mitlaufens trifft, geht in WebKit verloren. Das ist eine Eigenschaft von WebKit und in den Tests bewusst umgangen. Bei der Sichtung in der Desktop-App gezielt ansehen (einzelner Rastschritt während des Streamens).

**H4:** Der Auftrag sprach von „10 übersprungenen KC78-Scrollbar-Tests“. Tatsächlich sind es 6 KC78-Tests und 4 Messungen nach M62 (siehe oben).

### Nicht geprüft

- **Sichtung in der gebauten Desktop-App** (KC68-mac, L41-mac, M60-mac, S04-mac/O35-mac): Es gibt keine gebaute macOS-App, die Paketierung liegt in B12, und dieser Sitzung fehlt ein Werkzeug, mit dem sich eine Desktop-App bedienen lässt.
- **CI auf macOS:** Sie existiert noch nicht (H2). Der WebKit-Lauf ist nur lokal belegt.
- **Echte Eingabegeräte** (Touchpad mit Nachlauf, Mausrad, echte Tastendauer): Das ist nur mit den synthetischen Eingaben von Playwright nachgestellt. Für B1 ist die Folge der Ereignisse synthetisch.
- **CPU-Drosselung nach KC83/M62:** Nicht eigens gelaufen. Ersatzweise gab es Last mit 12 Workern (G2 und Gegenstück).
- **Variante 16 von G1:** Sie brach ab, weil die Umgebung den Arbeitsordner während des Laufs löschte (gemeinsamer Scratchpad mit einer anderen Sitzung). Die übrigen 15 WebKit-Varianten sind eindeutig rot. Der Probe-Worktree wurde danach unter eindeutigem Namen neu angelegt.

## Zweiter Durchgang (2026-12-23)

- Datum: 2026-12-23
- Commit/Bereich: Branch `e2e-webkit`, HEAD `029adde`. Neu seit dem ersten Durchgang: `35cbd67` (`onScrollEnd` entprellt gegen `scrolledAt`, neuer Test „KC78 an input that scrolls nothing just after scrollend …“, Berichte) und `029adde` (Handbuch macOS in `app/README.md`, H1).
- Umgebung: wie im ersten Durchgang (MacBook Pro M6, Playwright 1.65.1, Chromium 1255, WebKit 2388). Eigene Läufe auf Port 5193 im Worktree, Proben und Gegenprobe in einem temporären Worktree im Scratchpad auf Port 5194, danach entfernt. Nach allen Läufen waren beide Ports frei, und es lief kein eigener Vite- oder Playwright-Prozess mehr.
- Arbeitsweise: Im Worktree ist nur dieser Bericht geändert.
- **Gesamtergebnis: PASS** (B1 behoben, kein neuer FAIL). Die NICHT TESTBAR-Punkte und H2 bis H4 aus dem ersten Durchgang gelten unverändert.

### B1: Entprellung gegen `scrolledAt`

Die Änderung:
- `scrolledAt` setzt nur `onScroll`, und zwar nur bei einem Scroll-Ereignis im Eingabefenster, das nicht vom eigenen Mitlaufen kommt.
- `onScrollEnd` merkt sich `scrolledAt` und setzt `scrolling` nach `SETTLE_MS` zurück, wenn bis dahin kein weiteres solches Ereignis kam.
- `movingAt` (gesetzt von `open()` und `onScroll`) steuert weiter nur `moving()` und damit die Wartezeit von `catchUp()`.
- Eine Eingabe ohne Bildlauf hält `scrolling` damit nicht mehr fest. Sie verzögert das Nachholen nur noch um `MOVING_MS` (250 ms), wie vor dem Branch.

| Lauf | Ergebnis |
|---|---|
| Eigene Reproduktion aus dem ersten Durchgang (Pfeil ab ohne Bildlauf 20 ms nach `scrollend`, 40 ms später der letzte Absatz), beide Projekte je 10× | 20/20 grün, nach 1,5 s jedes Mal 10 px vor dem Ende (der gehaltene Schritt). Im ersten Durchgang waren es 112 px. |
| Neuer Test „KC78 an input that scrolls nothing just after scrollend …“, beide Projekte je 10× | 20/20 grün |
| **Gegenprobe:** `onScrollEnd` vergleicht wieder mit `movingAt` (nur die zwei Zeilen) | Neuer Test 6/6 rot, Reproduktion (Taste) 6/6 rot, Rad ohne Bildlauf 3/6 rot. Jedes Mal mit 112 px statt ≤ 48 px (je 3× beide Projekte). → Test und Änderung wirken. |
| Gegenstück zu G2 (die Entprellung hält weiter): WebKit unter Last (`--workers=12`), „follow-up in a stored chat“, „keys a menu“, „follows a growing answer“, „small steps“, je 15× | 150/150 grün. Der Grund für `SETTLE_MS` (weicher Bildlauf in WebKit) ist also weiter abgedeckt. |

### Weitere Wege, auf denen `scrolling` hängen bleiben kann

Gesucht nach allen Stellen, die `scrolling` setzen: nur `onScroll` im Eingabefenster und nicht eigen. Zurückgesetzt wird es nur in `onScrollEnd`. `scrolling` kann also nur dann hängen bleiben, wenn nach dem letzten fremden Scroll-Ereignis im Fenster kein `scrollend` mehr kommt. Proben (Test im temporären Worktree, alle je 10× in beiden Browsern, 140/140 grün einschließlich der beiden Läufe oben):

| Weg | Probe | Ergebnis |
|---|---|---|
| Rad am Anschlag | a) Rad-Ereignis ohne Bildlauf 20 ms nach `scrollend`, dann Zuwachs. b) Echtes Rad: kleiner Schritt hoch (−20), dann zweimal +400 im Abstand von 30 ms (das zweite am Anschlag), dann Zuwachs | a) 10 px (Chromium) bzw. 0 px (WebKit) nach 1,5 s. b) 0 px. Kein Hängen. |
| Touchpad-Nachlauf (weiterer echter Bildlauf nach `scrollend`) | 20 ms nach `scrollend` Rad-Ereignis und ein echter Bildlauf um 3 px, 40 ms später Zuwachs | 7 px nach 1,5 s. Der Browser meldet zum Nachlauf ein eigenes `scrollend` (gezählt: native `scrollend` in beiden Browsern), das `scrolling` zurücksetzt. Kein Hängen. |
| Fenstergröße im Eingabefenster | Rad-Ereignis, dann Fenster 800 → 900 px (Bildlauf wird am Ende begrenzt) bzw. 800 → 700 px, 100 ms später Zuwachs, danach ein weiterer Zuwachs nach Ablauf des Fensters | 0 px und 0 px. Zur Begrenzung kommt je ein `scroll` mit einem nativen `scrollend` (gezählt 3/3 bzw. 2/2, beim Verkleinern 1/1). |
| Programmatische Bildläufe | Durchsicht: `follow()` setzt `ownTop`, seine Ereignisse zählen nicht. „Zur Antwort“ (`scrollIntoView`) öffnet kein Fenster, weil der Klick nicht auf der Bildlaufleiste liegt. Eine neue Frage setzt `atEnd` und folgt mit `follow()`. Programmatische Bildläufe lösen in beiden Browsern ein natives `scrollend` aus (in den Proben gezählt). | Kein Weg gefunden. KC05-Pfad in der Ansicht (`views.spec.ts` „Zur Antwort brings …“) und `Chat.test.ts` KC05 grün (siehe unten). |

Rest (Hinweis H5, kein FAIL): Ein Scroll-Ereignis im Fenster, zu dem der Browser nie ein `scrollend` schickt, ließe `scrolling` hängen, bis der nächste Bildlauf endet. Ein Beispiel wäre eine Scroll-Verankerung, falls die Engine dazu kein `scrollend` meldet. Der Zuwachs käme dann erst mit dem Ablauf `HOLD_MS` (5 s). Das galt schon vor dem Branch (`scrolling` hing auch dort nur an `scrollend`) und ließ sich hier nicht auslösen: Der Faden wächst nur unten, die Verankerung greift dort nicht. Eine Rückfallgrenze (etwa `scrolling` nach `USER_SCROLL_MS` ohne Scroll-Ereignis zurücksetzen) würde das schließen. Ein Mangel nach KC78 ist es nicht.

Nebenbefund zur Durchsicht: Nach dem Entprellen ruft der Timer `follow()` auf, ohne `moving()` zu prüfen. Kommt 20 ms nach `scrollend` ein Rad-Ereignis und sein Bildlauf erst nach mehr als 50 ms (Verzögerung von WebKit), folgt die Ansicht kurz vor dem Bildlauf des Nutzers. Vor dem Branch folgte `scrollend` sogar sofort. Das Lastgegenstück zu G2 (150/150) zeigt keine Folge. Kein Befund.

### Mitlauf-Tests je 5×

`E2E_PORT=5193 CI=1 pnpm exec playwright test chat/e2e/chat.spec.ts viewer/e2e/views.spec.ts --grep "KC78|KC79|KC75|Zur Antwort brings" --repeat-each=5`: **220 bestanden, 0 rot**, 30 übersprungen (7,6 min). Übersprungen sind die drei Scrollleisten-Tests nur für Windows, je Projekt × 5. Die Läufe umfassen alle KC78-, KC79a- und KC75-Tests in beiden Projekten, dazu den neuen Test und den Weg „Zur Antwort“ (KC05) in der Dokumentansicht. `Chat.test.ts` „KC05 …“ (Vitest): 5× grün.

### H1: Handbuch macOS (`app/README.md`)

Der neue Abschnitt „Handbuch: macOS“ sagt Folgendes:
- Ohne „Tastaturnavigation“ führt Tab nur zu Eingabefeldern und Listen.
- Knöpfe, Menüs, Filter und Zitatmarken erreicht man mit Wahl+Tab (rückwärts Wahl+Umschalt+Tab).
- Mit „Tastaturnavigation“ unter Systemeinstellungen → „Tastatur“ erreicht Tab jedes Bedienelement.

Das deckt sich mit dem Befund des ersten Durchgangs und mit dem Verhalten von WebKit, das die Tests mit `tab()` nachbilden. **Korrekt, H1 erledigt.**

### Prüfbefehle (Worktree, `ui/`)

| Befehl | Ergebnis |
|---|---|
| `pnpm lint` | EXIT 0, ESLint und Prettier sauber |
| `pnpm check` | 530 Dateien, 0 Fehler, 0 Warnungen |
| `pnpm test` | 26 Dateien, 466 Tests grün |
| `pnpm build` | gebaut, keine Warnung |
| `E2E_PORT=5193 CI=1 pnpm exec playwright test --reporter=line --global-timeout=1800000` | 378 bestanden, 10 übersprungen, 0 rot, 5,8 min (2 Tests mehr als im ersten Durchgang: der neue Test je Projekt) |
| CI 51374024926 (`029adde`) | beide Jobs grün. UI auf Windows, `pnpm e2e` (Edge): 192 bestanden, 2 übersprungen, darunter der neue Test (`chat.spec.ts:1594`, 3,3 s). |

### Befunde

Keine FAILs. B1 ist behoben (Reproduktion grün, Gegenprobe rot).

### Nicht geprüft

- Wie im ersten Durchgang: die Sichtung in der gebauten Desktop-App (keine App, kein Werkzeug), die CI auf macOS (H2) und echte Eingabegeräte. Alle Ereignisfolgen der Proben sind synthetisch oder kommen von Playwright, ein echter Touchpad-Nachlauf war nicht möglich.
- Eine Scroll-Verankerung im Eingabefenster (H5) ließ sich nicht auslösen.
