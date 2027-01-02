# Leikora in den Microsoft Store bringen

Stand: Januar 2027

Die Store-Fassung kommt **zusätzlich** zu Exe und Installer. Sie ist ein eigenes Paket (MSIX), das Microsoft nach der Prüfung selbst signiert. Ein Zertifikat brauchst du dafür nicht, und SignPath hat damit nichts zu tun.

## Kurzfassung
1. Entwicklerkonto anlegen (kostenlos)
2. Namen „Leikora“ reservieren
3. Drei Werte in `src-tauri\store\identity.json` eintragen
4. `store.bat test`, Prüfliste durchgehen
5. `store.bat pruefen`
6. `store.bat`, Datei hochladen, Formulare ausfüllen, absenden

Schritt 4 und 5 gehen auch schon ohne Konto.

## Die Dateien
| Datei | Zweck |
|---|---|
| `store.bat` | baut das Paket für den Store |
| `store.bat test` | richtet die Store-Fassung auf deinem PC ein und startet sie |
| `store.bat pruefen` | lässt die Prüfung von Microsoft über die Testfassung laufen |
| `store.bat weg` | entfernt die Testfassung mit ihren Daten |
| `src-tauri\store\identity.json` | deine drei Werte aus dem Partner Center, nicht geheim |
| `src-tauri\store\AppxManifest.xml` | Beschreibung des Pakets für Windows |
| `src-tauri\store\Assets\` | Logos für Startmenü und Taskleiste |
| `src-tauri\store\logo-300.png` | Logo für die Store-Seite |

## Was in der Store-Fassung anders ist
Leikora erkennt selbst, dass es aus dem Store kommt. Es gibt nur ein Programm, keinen zweiten Code-Stand.

| | Exe und Installer | Store |
|---|---|---|
| Updates | über GitHub | über den Store, die Suche in Leikora entfällt |
| Daten | `%LOCALAPPDATA%\Leikora\data` | `%LOCALAPPDATA%\Packages\…Leikora…\LocalState\data` |
| Deinstallieren | Daten bleiben, außer du kreuzt es an | Windows löscht die Daten immer mit |
| Autostart | Registry | Windows-Einstellungen, Apps, Autostart |
| `leikora://`-Links | Registry | im Paket angemeldet |
| Version | 0.7.6 | 1.7.6.0 |

- **Bibliothek:** Beim ersten Start kopiert die Store-Fassung eine vorhandene Bibliothek. Das Original bleibt unverändert. Danach laufen beide getrennt weiter.
- **Nebeneinander:** Es läuft immer nur eine der beiden Fassungen. Startest du die zweite, kommt die erste nach vorn.
- **Version:** Der Store verlangt vier Stellen, die erste darf nicht 0 und die letzte muss 0 sein. Das Skript zählt deshalb vorn eins dazu: 0.7.6 wird 1.7.6.0, 1.0.0 wird 2.0.0.0. In Leikora steht weiter 0.7.6.

---

## Schritt 1: Entwicklerkonto
1. https://storedeveloper.microsoft.com öffnen und „Get started for free“ wählen. Nur dieser Weg ist sicher kostenlos.
2. **Individual developer** wählen. Das passt, wenn du als Privatperson ohne geschäftlichen Hintergrund veröffentlichst. Aus einem Einzelkonto lässt sich später kein Firmenkonto machen, und das Land bleibt fest.
3. Mit deinem privaten Microsoft-Konto anmelden, nicht mit dem der Firma.
4. Ausweis und Selfie mit dem Handy aufnehmen.
5. Profil ausfüllen. **Achte auf das Feld für den Herausgebernamen (Publisher display name) und trage dort `Scarala` ein.** Der Name steht öffentlich im Store. Ist dein bürgerlicher Name vorausgefüllt, ändere ihn hier.
6. Erscheint „Apps & Games“ nicht gleich, warte fünf Minuten und öffne https://aka.ms/submitwindowsapp.

**Händler oder nicht:** Für die EU kann Microsoft fragen, ob du als Händler (Trader) auftrittst. Händler müssen Kontaktdaten angeben, die auf der Store-Seite stehen können. Ein kostenloses Hobbyprojekt ohne Einnahmen spricht eher dagegen. Die Angabe machst du selbst, ich kann sie dir rechtlich nicht abnehmen. Falls du mit Leikora oder Scarala Geld verdienst, kläre das vorher.

## Schritt 2: Namen reservieren
1. Partner Center, **Apps and games**, **New product**, **MSIX or PWA app**
2. `Leikora` eingeben, Verfügbarkeit prüfen, reservieren

Reserviere früh und lade danach zügig etwas hoch. Ungenutzte Reservierungen verfallen nach einiger Zeit.

## Schritt 3: Die drei Werte eintragen
Im Produkt unter **Product management**, **Product identity**:

| Im Partner Center | In `identity.json` |
|---|---|
| Package/Identity/Name | `name` |
| Package/Identity/Publisher | `publisher` |
| Package/Properties/PublisherDisplayName | `publisherDisplayName` |

```json
{
  "name": "12345Scarala.Leikora",
  "publisher": "CN=01234567-89AB-CDEF-0123-456789ABCDEF",
  "publisherDisplayName": "Scarala"
}
```

Kopiere die Werte, tippe sie nicht ab. Ein falsches Zeichen, und der Upload wird abgelehnt. Die Datei darf ins Repo, die Werte stehen ohnehin in jedem Paket.

## Schritt 4: Auf deinem PC testen
**Einmalig**
- Windows SDK installieren, mit Häkchen bei „Windows App Certification Kit“:
  ```
  winget install Microsoft.WindowsSDK.10.0.26100
  ```
- Entwicklermodus einschalten. In den Windows-Einstellungen nach „Entwickler“ suchen.

**Dann**
1. Dein normales Leikora ganz beenden, auch im Infobereich.
2. `store.bat test` in der Eingabeaufforderung starten.

**Prüfliste**
- [ ] Leikora startet, und deine Bibliothek ist da
- [ ] Anmeldungen gelten noch. Falls nicht: eine neu anmelden und Leikora neu starten
- [ ] Einstellungen, Über und Hilfe: „Updates kommen automatisch über den Microsoft Store.“
- [ ] Ein Steam- oder Epic-Spiel startet, und Leikora zählt die Spielzeit
- [ ] **Ein Spiel ohne Launcher** (eigenes Programm oder GOG) startet, und **sein alter Spielstand ist da**
- [ ] Ein Emulator startet ein Spiel
- [ ] Autostart einschalten, PC neu starten: Leikora startet wie eingestellt
- [ ] Autostart ausschalten, Haken bleibt aus
- [ ] Eine Windows-Benachrichtigung kommt an
- [ ] Desktop-Verknüpfung zu einem Spiel anlegen und öffnen
- [ ] Rechtsklick auf das Symbol in der Taskleiste: die Spiele dort starten
- [ ] `Win + R`, `leikora://` öffnet Leikora
- [ ] Sofa-Modus mit Controller
- [ ] Logo in Startmenü und Taskleiste ist scharf und ohne Kasten

Am wichtigsten ist der Spielstand: Programme aus dem Store schreiben nach `%LOCALAPPDATA%` in einen umgeleiteten Ordner. Gestartete Spiele sollen davon nicht betroffen sein. Fehlt ein Spielstand, spiel nicht weiter und sag mir Bescheid.

`store.bat weg` räumt wieder auf. Danach gehören `leikora://`-Links wieder deiner normalen Fassung, sobald du sie einmal gestartet hast.

## Schritt 5: Prüfung von Microsoft
1. Die Testfassung muss eingerichtet und beendet sein.
2. `store.bat pruefen` starten und die Abfrage nach Administratorrechten bestätigen.
3. Ein paar Minuten nichts anfassen.

`PASS` ist das Ziel. Eine Meldung zu **Blocked executables** ist normal, weil Leikora andere Programme startet. Alles andere schick mir, der Bericht liegt in `dist\store\pruefbericht.xml`.

## Schritt 6: Paket bauen
`store.bat` doppelklicken. Das Ergebnis liegt in `dist\store\Leikora_1.7.6.0_x64.msix`. Du kannst diese Datei nicht selbst installieren, weil sie noch nicht signiert ist.

## Schritt 7: Einreichen
Im Produkt auf **Start submission**. Die Seiten der Reihe nach:

### Pricing and availability
- Markets: alle
- Visibility: Public audience. Für einen ersten Versuch geht auch eine private Gruppe
- Base price: **Free**
- Free trial, Sale: nichts

### Properties
| Feld | Eintrag |
|---|---|
| Category | Utilities & tools |
| Personal information | **Yes**, Leikora überträgt Daten an die Plattformen, die jemand verbindet |
| Privacy policy URL | `https://github.com/Leikora/Leikora/blob/main/PRIVACY.md` |
| Website | `https://leikora.github.io/Leikora/` |
| Support contact | `https://github.com/Leikora/Leikora/issues` |
| System requirements | optional, z. B. 4 GB Arbeitsspeicher |

Nimm nicht die Kategorie Games, dort gelten eigene Regeln für Spiele. `PRIVACY.md` muss vorher mit dem neuen Absatz zur Store-Fassung auf GitHub sein.

### Age ratings
Fragebogen der IARC. Wähle die Art für Hilfsprogramme, nicht für Spiele, und antworte wahrheitsgemäß:
- Gewalt, Sexualität, Drogen, Glücksspiel **in Leikora selbst**: nein. Zeigt eine Frage ausdrücklich auf angezeigte Inhalte von Dritten, bedenke: Leikora zeigt Cover und Beschreibungen von Spielen jeder Altersstufe
- Nutzer können miteinander kommunizieren: nein
- Standort wird geteilt: nein
- Digitale Käufe in der App: nein, gekauft wird im Browser beim jeweiligen Shop
- Zugang zum offenen Internet: Leikora ist kein Browser, öffnet aber Links in deinem Browser

Eine höhere Einstufung schadet nicht. Falsche Angaben können dazu führen, dass die App verschwindet.

### Packages
Die `.msix` hineinziehen. Nur **Windows 10/11 Desktop** anhaken. Die Warnung zu `runFullTrust` ist normal, die Begründung folgt unter Submission options.

### Store listings
Lege **English (United States)** und **German (Germany)** an. Weitere Sprachen aus dem Paket kannst du weglassen.

**Screenshots:** mindestens einer, besser vier oder mehr, PNG, mindestens 1366 × 768. Die Bilder in `docs\screens` zeigen echte Cover, die anderen gehören. Microsoft kann das beanstanden. Am sichersten sind Bilder, in denen die Oberfläche im Vordergrund steht, etwa Statistik, Einstellungen und Erscheinungsbild.

**Store logos:** 1:1 App tile icon, `src-tauri\store\logo-300.png`

**Search terms** (höchstens sieben, keine Namen fremder Produkte):
`game library`, `game launcher`, `price comparison`, `playtime`, `wishlist`, `backlog`

**Description, English**
```
Your games are spread over many launchers. Leikora puts them in one library, starts them through the launcher they belong to and shows what a game costs across the shops you use.

Leikora is free and open source. It has no account of its own, no ads and no telemetry. Your library stays on your PC.

To start games, Leikora needs the launcher they belong to. Connecting a platform needs your account there. Your own programs work without either.

LIBRARY
All your games in one list, with covers, lists, tags, notes and your own programs. A game you own several times is one entry.

PRICES AND WISHLIST
Compare prices, collect games on one wishlist and get a note when a price drops. You buy in the shop itself, in your browser.

PLAYTIME
Leikora measures your sessions and shows where your time went, per day, month and year.

SOFA MODE
A full-screen view for the TV, made for a controller.

17 languages, light and dark themes, global hotkey.

Leikora is an independent project. It is not affiliated with, endorsed by or sponsored by any platform, shop or publisher. All names and artwork belong to their owners.

Source code: https://github.com/Leikora/Leikora
```

**Description, Deutsch**
```
Deine Spiele verteilen sich auf viele Launcher. Leikora sammelt sie in einer Bibliothek, startet sie über den passenden Launcher und zeigt, was ein Spiel in den Shops kostet, die du nutzt.

Leikora ist kostenlos und quelloffen. Es hat kein eigenes Konto, keine Werbung und keine Telemetrie. Deine Bibliothek bleibt auf deinem PC.

Zum Starten von Spielen braucht Leikora den Launcher, zu dem sie gehören. Um eine Plattform zu verbinden, brauchst du dort ein Konto. Eigene Programme gehen ohne beides.

BIBLIOTHEK
Alle Spiele in einer Liste, mit Covern, Listen, Schlagwörtern, Notizen und eigenen Programmen. Was du mehrfach besitzt, ist ein Eintrag.

PREISE UND WUNSCHLISTE
Vergleiche Preise, sammle Spiele auf einer Wunschliste und lass dich melden, wenn ein Preis fällt. Gekauft wird beim Shop selbst, in deinem Browser.

SPIELZEIT
Leikora misst deine Sitzungen und zeigt, wohin deine Zeit ging, nach Tag, Monat und Jahr.

SOFA-MODUS
Eine Vollbildansicht für den Fernseher, gemacht für den Controller.

17 Sprachen, helle und dunkle Designs, globales Tastenkürzel.

Leikora ist ein unabhängiges Projekt und steht in keiner Verbindung zu einer Plattform, einem Shop oder einem Publisher. Alle Namen und Bilder gehören ihren Eigentümern.

Quellcode: https://github.com/Leikora/Leikora
```

**Product features, English** (eine Zeile pro Feld)
```
One library for the games of all your launchers
Price comparison across the shops you use
One wishlist with price alerts
Measured playtime and statistics
Sofa mode for TV and controller
No account, no ads, no telemetry
```

**Product features, Deutsch**
```
Eine Bibliothek für die Spiele aller Launcher
Preisvergleich über die Shops, die du nutzt
Eine Wunschliste mit Preisalarm
Gemessene Spielzeit und Statistiken
Sofa-Modus für Fernseher und Controller
Kein Konto, keine Werbung, keine Telemetrie
```

**Additional license terms:** `GPL-3.0, https://github.com/Leikora/Leikora/blob/main/LICENSE`

### Submission options
**Restricted capabilities, runFullTrust**
```
Leikora is a classic Win32 desktop application (Rust, Tauri, WebView2) packaged as MSIX. It needs full trust to do its main job: it reads which games are installed from the files and registry entries of the launchers on the PC, starts those games and programs, detects when a game is running to measure playtime, and registers an optional global hotkey. It does not run with administrator rights, does not install drivers or services and does not change settings of other programs.
```

**Notes for certification**
```
No account is needed to test Leikora.

1. At the first start a short assistant opens. Every step can be skipped.
2. To see a library without any game launcher, add any program as a game in the library, for example Notepad. It then appears in the library and can be started there.
3. The store page shows the shops that are connected or switched on. To try it without an account, switch on an extra shop such as Fanatical in the setup assistant or in the settings. This needs an internet connection.
4. Connecting a platform is optional. The sign-in takes place on the website of that platform. Leikora does not see the password.

Leikora does not sell anything and offers no purchases in the app. It compares prices and opens the page of the shop in the default browser. It does not download or install games itself; it asks the launcher that is already installed.

Updates come only through the Microsoft Store. The built-in update check of the version on GitHub is disabled in this package.

The app keeps running in the notification area if the user chose this in the settings. Starting with Windows is off by default.

Source code: https://github.com/Leikora/Leikora
```

Zum Schluss **Submit for certification**. Die Prüfung dauert meist ein bis drei Werktage, mit `runFullTrust` auch mal länger.

## Was schiefgehen kann
| Meldung | Was tun |
|---|---|
| Paket passt nicht zur Identität | `identity.json` mit Product identity vergleichen, neu bauen |
| Version zu niedrig oder schon vergeben | In `Cargo.toml` erhöhen. Jede Einreichung braucht eine höhere Version |
| 10.1.1, Namen oder Bilder anderer | Screenshots ohne fremde Cover hochladen |
| 10.1.6 oder **11.13, Storefront** | siehe unten |
| 10.5.1, Datenschutz | prüfen, ob der Link zu `PRIVACY.md` ohne Anmeldung aufgeht |
| 10.6, Capabilities | Begründung oben einfügen. Keine weiteren Rechte ins Manifest schreiben, besonders nicht `unvirtualizedResources` |

**Das größte Risiko ist 11.13.** Die Regel gilt auch für Programme, die Zugang zu einem Shop geben, und verlangt unter anderem einen Weg, unpassende Inhalte zu melden, und einen Schutz vor Inhalten über der eigenen Altersstufe. Leikora verkauft nichts und verlinkt nur, das steht deshalb in den Hinweisen für die Prüfer. Ob sie das so sehen, lässt sich nicht vorhersagen. Kommt eine Ablehnung, schick mir den Text. Dann können wir zum Beispiel einen Altersfilter und einen Link zum Melden einbauen.

## Spätere Versionen
1. Wie gewohnt Version erhöhen und mit `release.bat` veröffentlichen
2. `store.bat`
3. Im Partner Center beim Produkt auf **Update**, unter Packages die neue `.msix` hochladen, unter Store listings „What's new“ ausfüllen, absenden

Alles andere bleibt ausgefüllt. Die Store-Fassung erscheint durch die Prüfung ein paar Tage später als die auf GitHub.

## Nach der Freigabe
- Link zum Store in README und Webseite aufnehmen
- Bei Problemen mit der Store-Fassung zuerst in den Fehlerbericht schauen: Dort steht „Installiert: Microsoft Store“

## Quellen
- [Entwicklerkonto](https://learn.microsoft.com/en-us/windows/apps/publish/partner-center/open-a-developer-account)
- [Einreichung, alle Felder](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/create-app-submission)
- [Regeln des Stores](https://learn.microsoft.com/en-us/windows/apps/publish/store-policies)
- [Bilder](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/screenshots-and-images)
- [Alterseinstufung](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/age-ratings)
