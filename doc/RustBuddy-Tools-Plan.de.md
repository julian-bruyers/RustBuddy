# RustBuddy – Tools für den Wipe und das Ingame-Overlay

Recherche und Produktvorschlag vom 18. Dezember 2026 · Rust für Windows, zunächst Vanilla PC

**Erstes Nutzerziel** ist die Antwort auf „Reicht unser Vorrat für diesen Raid?“ Im RustBuddy-Fenster wählt der Spieler das Ziel und trägt Vorräte ein. Eine Taste blendet im Spiel den gewählten Plan und die fehlenden Ressourcen ein. Später verwenden Crafting, Recycler und Ofen dieselbe Materialliste.

## Wo Spieler heute nachschlagen

Die drei offenen Empfehlungsrunden auf r/playrust aus [2021](https://www.reddit.com/r/playrust/comments/mdy286/), [2023](https://www.reddit.com/r/playrust/comments/16jx6bm/) und [2025](https://www.reddit.com/r/playrust/comments/1ljeslo/) enthalten in den einsehbaren Beiträgen alle sowohl RustLabs als auch BattleMetrics. Rustrician kommt in mindestens zwei davon vor. Die älteren Runden zeigen langjährige Gewohnheiten. Für die Funktionsauswahl zählen zusätzlich die konkreten Fragen unten, besonders aus 2025 und 2026. Das ist eine qualitative Stichprobe. Daraus lassen sich weder Marktanteile noch eine Besucher-Rangliste ableiten.

| Community | Wofür sie sich eignet | Beleg |
|---|---|---|
| [r/playrust](https://www.reddit.com/r/playrust/) | Wünsche für Rechner und Kritik an bestehenden Diensten | [Rückwärts rechnen und Vorräte berücksichtigen](https://www.reddit.com/r/playrust/comments/1or3ivh/), [Mischungen und fehlende Komponenten](https://www.reddit.com/r/playrust/comments/1qksyuu/), [Werbung im Wiki](https://www.reddit.com/r/playrust/comments/1jlvqkq/) |
| [Steam Discussions](https://steamcommunity.com/app/252490/discussions/) | Situationen, in denen Einsteiger gerade feststecken | [Raid vorbereiten](https://steamcommunity.com/app/252490/discussions/0/597400462602336991/), [Komponenten verwerten](https://steamcommunity.com/app/252490/discussions/0/3829789016665752388/) |
| [r/rustrician](https://www.reddit.com/r/rustrician/) | Fachfragen zu Strom, Schaltungen und Verbrauch | [Electrical Handbook von 2026](https://www.reddit.com/r/rustrician/comments/1vh8zse/) |
| [myrust.de](https://myrust.de/forum/) und [Rust Germany](https://discord.com/servers/rust-germany-463074151192854556) | Mögliche Anlaufstellen für deutschsprachige Tests | Im Forum sind auch ältere Beiträge sichtbar. Für Discord wurde nur die öffentliche Beschreibung geprüft. |

### Websites und direkte Vergleichsprodukte

| Angebot | Was RustBuddy daraus übernehmen könnte |
|---|---|
| [RustHelp](https://rusthelp.com/) und [RustClash Wiki](https://wiki.rustclash.com/item/gears) (früher [RustLabs](https://www.reddit.com/r/playrust/comments/1dvkyg6/)) | Schnelle Suche nach Item, Rezept, Verwendung und Kosten. Deutsch und englische Spielbegriffe parallel finden. |
| [HowMuchSulfur](https://www.howmuchsulfur.com/) und [RustCheckBot](https://rustcheckbot.com/en/raid/garage-door) | Einfache Mengenwahl, sofortige Summe und Mischvarianten. Zusätzlich ausweisen, was bei diesem Vorrat noch fehlt. |
| [RustPotato](https://rustpotato.com/tools/), [Rust Wiki](https://rust.wiki/calculators/smelting) und [TCNo](https://tools.tcno.co/rust) | Anregungen für Ofen, Bauunterhalt, Farm und weitere Spezialrechner. |
| [BattleMetrics](https://www.battlemetrics.com/servers/rust), [Just Wiped](https://just-wiped.net/) und [RustMaps](https://rustmaps.com/) | Serverwahl, Wipe-Termine und Karten als Favoriten verlinken. [Spieler suchen Kombinationen aus Population, Karte und Wipe-Zeit](https://www.reddit.com/r/playrust/comments/1r4f0iu/). |
| [Rustrician](https://www.rustrician.io/) und [Rust+](https://rust.facepunch.com/companion) | Für Schaltungssimulation, Teamkarte, Smart Devices und Alarme existieren spezialisierte Angebote. Ein kleiner Stromrechner bleibt denkbar. |
| [Overlaycore](https://overlaycore.com/) und [SpawnPass](https://spawnpass.com/get-rust-pulse) | Anbieter bewerben bereits Rechner im Overlay, Timer, Notizen bzw. Teamfunktionen. Funktionsumfang laut Anbietern, kein eigener Praxistest. |

Auch [RustKit](https://www.reddit.com/r/playrust/comments/1ws8nhh/) beschreibt gemeinsame Bestände für mehrere Rechner. Die Produktidee für RustBuddy ist deshalb die Kombination aus lokalem Betrieb ohne Anmeldung, nachvollziehbaren Daten und einem kleinen, per Hotkey abrufbaren Ergebnis. Ob Spieler dafür Vorräte manuell pflegen, muss der erste Test zeigen.

### RustHelp im Detail

Die [Tool-Übersicht](https://rusthelp.com/tools/) war beim Abruf durch eine Browserprüfung geschützt. Die Navigation und die verlinkten Einzelseiten ließen sich prüfen.

| Funktion | Empfehlung für RustBuddy |
|---|---|
| [Raid-Kosten am Bauteil](https://rusthelp.com/items/garage-door) und [Recycler](https://rusthelp.com/tools/recycler) | In den gemeinsamen Plan aufnehmen. Nur die ausgewählte Variante und Restmengen anheften. |
| [Monumente](https://rusthelp.com/monument/launch-site) und [CCTV-Codes](https://rusthelp.com/tools/cctv-codes) | Kleine, durchsuchbare Packlisten mit Schlüsselkarten, Sicherungen und öffentlichen Kamerakennungen. |
| [Map Checker](https://rusthelp.com/tools/map-checker) und Kartengenerator | Im Desktopfenster verlinken. Ein eigener Kartenrenderer und Live-Serverdaten wären ein separates Projekt. |
| [Tech Tree](https://rusthelp.com/tools/techtree) und [Waffenschaden](https://rusthelp.com/tools/damage-calculator) | Erst später im Desktopfenster. Der Schadensrechner vergleicht Waffen, Distanz und Rüstung. Gebäudeschaden braucht eigene Daten. |
| [Crosshair Generator](https://rusthelp.com/tools/crosshair) | Vorhandene SVG-Presets weiterverwenden. Ein einzelnes Preset teilen wäre interessanter als ein weiterer Editor. Auch [Rust selbst hat die Einstellungen am 17.12.2026 erweitert](https://rust.facepunch.com/news/merry-rustmas-26/). |
| [Admin-Itemliste](https://rusthelp.com/tools/admin/item-list), Befehle, Skins, Markt und Inventarwert | Für den ersten Ausbau weglassen. Sie betreffen andere Nutzergruppen oder benötigen aktuelle externe Daten. |

## Prioritäten

Die Reihenfolge gewichtet wiederkehrende Spielerfragen, Nutzbarkeit während des Spiels, Eingabeaufwand und Pflege nach Patches. Der Aufwand ist relativ zum bestehenden Projekt geschätzt. „Klein“ bedeutet eine einfache Ansicht oder Berechnung, „mittel“ erfordert eigene geprüfte Spieldaten und „groß“ mehrere gekoppelte Berechnungen oder externe Dienste.

| Reihenfolge | RustBuddy-Fenster | Optional im Spiel | Aufwand |
|---|---|---|---|
| 1 · Raid und Vorrat | Ziele stapeln, Mittel auswählen, vorhandene Ausrüstung und Rohstoffe abziehen, Alternativen vergleichen | Gewählte Mischung, Fehlmenge, nächste Tür | Groß |
| 2 · Timer und Notiz | Eigene Dauer, Name und kurze Notiz für Kiste, Tee oder Ofen | Countdown per Taste starten, Ende kurz anzeigen | Klein |
| 3 · Crafting und Recycler | Rezeptmenge, Komponenten reservieren, Rest je Recycler vergleichen | „4 Zahnräder behalten · 1 frei“ | Mittel |
| 4 · Monumente | Favoriten, benötigte Karten, Sicherungen, Schutz und CCTV-IDs | Eine Packliste oder ein Code pro Karte | Mittel |
| 5 · Ofen und Basis | Fehlendes Erz, Holz, Dauer je Ofentyp. Separat TC-Bestand und Verbrauch pro 24 h eingeben | Manueller Ofentimer oder zuerst knappes Baumaterial | Mittel |
| 6 · Server und Wipe | Eigene Serverlinks, lokaler Termin mit Zeitzone, Notizen je Wipe | Optionaler Countdown zum selbst eingetragenen Termin | Klein |
| Später · Spezialrechner | Strombilanz, Pflanzengene, Tech-Tree-Pfade, Ausrüstungsvergleich | Nur auf Wunsch ein Ergebnis | Mittel bis groß |

**Warum diese Reihenfolge?** Mehrere Spieler wünschen sich [Vorräte, Holzkohle und weitere Komponenten](https://www.reddit.com/r/playrust/comments/1qksyuu/) sowie [einen Rechner in beide Richtungen](https://www.reddit.com/r/playrust/comments/1or3ivh/). Beim [Recycling](https://www.reddit.com/r/playrust/comments/1l2pm1w/) hängt die Entscheidung vom nächsten Crafting-Ziel ab. Ein manueller Timer ist ein günstiger zweiter Test für das Overlay, die Nachfrage ist schwächer belegt. [Monument-Rätsel](https://www.reddit.com/r/playrust/comments/1viqjoe/), [Ofenlaufzeit](https://www.reddit.com/r/playrust/comments/1szlltg/) und [TC-Belegung](https://www.reddit.com/r/playrust/comments/s68mvx/) bedienen jeweils speziellere Fragen.

## So funktioniert die erste Version

1. **Schnell nachschlagen.** „Garagentor“, „Garage Door“ oder „GD“ suchen. Ohne Bestandsangaben erscheinen die Gesamtkosten für volle Haltbarkeit. Für den ersten Datenbestand reichen Blech-, Garagen- und Panzertür sowie Stein-, Metall- und Panzerwand.
2. **Plan wählen.** Anzahl und erlaubte Mittel festlegen. Zunächst Raketen, C4, Satchels und Explosivmunition sowie geprüfte Kombinationen anbieten. Zwischen „wenig Schwefel insgesamt“ und „wenig zusätzlicher Schwefel“ unterscheiden. Die App zeigt nur unter den geprüften Varianten den günstigsten Weg. Kein Flächenschaden zwischen Zielen, keine angegriffenen Bauteile oder Servermodifikationen im ersten Umfang.
3. **Optional Bestand ergänzen.** Fertige Gegenstände zuerst verrechnen, nur den Rest in Rezepte auflösen. Zwischenprodukte wie Schießpulver einmal verbrauchen, ganze Crafting-Chargen beachten und fehlende Rohstoffe sowie Komponenten getrennt zeigen. Leere Felder bedeuten unbekannt. „Machbar“ setzt bestätigte Mengen aller benötigten Zutaten voraus. Rückwärts lässt sich pro gewähltem Rezept ermitteln, wie viele Stück der bestätigte Bestand erlaubt.
4. **Anheften.** Die App schickt nur den gewählten Kurztext ans Overlay. Mit einer frei belegbaren Taste ein- oder ausblenden. Bei mehreren Plänen optional durch Favoriten wechseln. Vorräte bleiben eine manuelle Momentaufnahme. Eine Taste zum Abschließen eines Schritts kann später folgen.

### Beispiel für die Anzeige

Eine intakte Garagentür kostet im Spiel bei drei Raketen 4.200 Schwefel, bei einem C4 plus einer Rakete 3.600. Liegen bereits zwei Raketen bereit, fehlt bei der ersten Variante nur eine Rakete für 1.400 Schwefel. Bei der zweiten fehlt ein C4 für 2.200. So spart die auf dem Papier teurere Variante in dieser Situation 800 zusätzlichen Schwefel. Das Beispiel nimmt an, dass keine weiteren Zwischenprodukte vorhanden sind. Grundlage sind [RustHelp](https://rusthelp.com/items/garage-door) und [RustCheckBot](https://rustcheckbot.com/en/raid/garage-door).

~~~text
GARAGENTOR     1 / 1
Raketen        2 / 3
Fehlt          1 Rakete
Herstellung    1.400 Schwefel + weitere Zutaten
~~~

**Nächster Anwendungsfall** ist das Bauen derselben Türen. Für zwei [Garagentore](https://rusthelp.com/items/garage-door) sind vier Zahnräder und 600 Metallfragmente nötig. Von fünf Zahnrädern bleibt eines zum Recyceln frei. Reservierungen lassen sich manuell lösen. Einen geschätzten Ertrag erst nach Bestätigung zum Vorrat addieren.

## Umsetzung in RustBuddy

| Arbeitspaket | Anknüpfungspunkt und Abnahme |
|---|---|
| 1. Rechenlogik und Daten | Eigenes Modul für Rezepte und getestete Varianten, ohne Windows-Abhängigkeiten. Zunächst die Garagentür durchrechnen. Tests für die zwei Fälle oben, Nullbestand, unbekannte Mengen, doppelte Ziele, Rundung und deaktivierte Mittel. |
| 2. Desktopansicht | In [ui.rs](../src/ui.rs) und [app.rs](../src/app.rs) einen Bereich „Tools“ mit Suche, Vergleich und „Anheften“ ergänzen. Die schnelle Tabelle funktioniert ohne Inventarpflege und Netzwerk. |
| 3. Overlay | In [runtime.rs](../src/runtime.rs) ein eigenes Kommando für die angeheftete Karte und eine separate [Layer](../src/platform.rs)-Instanz vorsehen. Der vorhandene Hinweis verschwindet nach 1,5 Sekunden. Für Eckpositionen zusätzlich zur Mitte das Client-Rechteck speichern. Nur bei geändertem Inhalt oder geänderter Position zeichnen, Timer höchstens einmal pro Sekunde neu beschriften. |
| 4. Bedienung und Migration | Neue optionale Hotkeys getrennt vom vorhandenen Feld mit sechs Einträgen in [config.rs](../src/config.rs) speichern und auf Konflikte prüfen. Alte TOML-Dateien unverändert laden. Notizen und Vorräte vom exportierten Einstellungsprofil trennen. Alle sieben Sprachen und arabische Leserichtung berücksichtigen. |
| 5. Spieltest | [Windows-Prüfliste](wiki/validation.md) ergänzen. Fokuswechsel, unterschiedliche DPI, zweiter Monitor, Menü, Inventar und Hotkey-Konflikte testen. Crosshair und kurze Benachrichtigungen müssen unabhängig bleiben. |

**Anzeigeprinzip.** Standardmäßig aus. Eine kompakte Karte mit frei wählbarer Ecke, Abstand, Skalierung und Deckkraft. Sie lässt Mausklicks durch und verschwindet bei Fokusverlust. Die Sichtbarkeit bei geöffnetem Inventar ist unabhängig vom Crosshair einstellbar. Ein laufender lokaler Timer zählt im Hintergrund weiter. Keine Eingabe ins Spiel, kein Auslesen von Speicher oder Bildschirm, keine automatische Gegner- oder Ereigniserkennung. Die [bestehenden Einschränkungen](../README.md) und der [Facepunch-Verhaltenskodex](https://facepunch.com/legal/code-of-conduct) bleiben relevant. Für das Overlay liegt keine Freigabe durch Facepunch, EAC oder einzelne Server vor.

**Datenpflege.** Pro Datensatz Spielversion, Prüfdatum, Quelle und getestete Annahmen speichern. Eigene geprüfte Werte und freigegebene Assets mit der App ausliefern. Nach [Patches](https://rust.facepunch.com/changes) betroffene Einträge prüfen und bis dahin als ungeprüft markieren. Bei widersprüchlichen Werten keine Empfehlung als gesichert ausgeben. Beim [Recycler](https://rusthelp.com/tools/recycler) gelb, grün, grün mit Strom und rot unterscheiden. [Power Trip](https://rust.facepunch.com/news/power-trip) hat Erträge und Laufzeiten geändert. Zufallserträge als Erwartungswerte anzeigen. Die [Neuordnung der Tech Trees](https://rust.facepunch.com/news/skin-deep) spricht für eine spätere Umsetzung dieses Bereichs.

**Entscheidung nach dem ersten Test.** Fünf PC-Spieler lösen mit ihrer bisherigen Methode und mit RustBuddy dieselben drei Aufgaben in wechselnder Reihenfolge. Sie vergleichen eine Garagentür mit zwei vorhandenen Raketen, planen zwei Türen ohne doppelte Anrechnung und rufen den Plan nach einem Fokuswechsel ab. Dauer, Eingabefehler und Fokusverlust protokollieren. Ziel sind mindestens vier korrekte Durchläufe von fünf ohne Hilfe, kein Fokusverlust durch die Anzeige und eine kürzere mittlere Bearbeitungszeit als im bisherigen Ablauf. Wenn die Bestandsangaben mehr Zeit kosten als sie sparen, zuerst die Schnellauswahl verbessern. Erst danach den gemeinsamen Vorrat auf weitere Tools ausweiten.
