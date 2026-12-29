# Exe und Installer signieren

Stand: Dezember 2026

Leikora kennt zwei Signaturen, die nichts miteinander zu tun haben:

| | Update-Signatur | Windows-Signatur |
|---|---|---|
| Wozu | Leikora nimmt nur Updates an, die von dir stammen | Windows zeigt einen Herausgeber statt „Unbekannt“ |
| Kosten | keine | je nach Weg 0 bis rund 50 € im Jahr |
| Schlüssel | `%USERPROFILE%\.leikora\update.key`, legt `release.bat` an | Zertifikat einer Prüfstelle |
| Anleitung | [RELEASE.de.md](RELEASE.de.md) | diese Seite |

## Was eine Windows-Signatur bringt und was nicht
- Der Herausgeber steht im Installer und in den Dateieigenschaften, und niemand kann die Datei unbemerkt verändern.
- **Die SmartScreen-Warnung verschwindet nicht sofort.** Neue Dateien bauen ihren Ruf erst über Downloads auf. Seit 2024 gilt das auch für die teuren EV-Zertifikate. Bleibt der Herausgeber gleich, überträgt sich der Ruf auf spätere Versionen.
- Ein selbst erstelltes Zertifikat hilft nicht. Windows blockt es bei anderen genauso oder strenger.

## Welcher Weg
| Weg | Kosten | Herausgeber | Bauen | Geeignet |
|---|---|---|---|---|
| **SignPath Foundation** | keine | SignPath Foundation | nur auf GitHub | wenn dein Name nicht erscheinen soll |
| **Certum Open Source, Cloud** | ab 49 € im Jahr | Open Source Developer *Vorname Nachname* | auf deinem PC | wenn du wie bisher lokal bauen willst |
| Azure Artifact Signing | rund 10 $ im Monat | Name der Firma | PC oder GitHub | in der EU nur für Unternehmen, nicht für Privatpersonen |

Bei Certum steht **dein bürgerlicher Name** sichtbar in jeder Datei. Das Open-Source-Zertifikat gibt es nur für Einzelpersonen und nicht kommerzielle freie Software.

Empfehlung: Certum, wenn der Name kein Problem ist, weil sich an deinem Ablauf mit `release.bat` nichts ändert. Sonst SignPath.

## Weg A: Certum, auf dem eigenen PC

### Einmalig
1. Das Repo öffentlich stellen. Certum prüft, ob es das Projekt gibt.
2. Unter https://shop.certum.eu/code-signing.html „Open Source Code Signing in the Cloud“ kaufen. Nicht die Variante mit Karte oder nur mit Code.
3. Im Kundenkonto das Zertifikat aktivieren und die Identität nachweisen. Certum fragt nach Ausweis und dem Link zum Projekt. Die Prüfung dauert einige Werktage.
4. Die App **SimplySign** auf dem Handy einrichten und **SimplySign Desktop** auf dem PC installieren.
5. In SimplySign Desktop mit E-Mail-Adresse und dem Einmalcode aus der App anmelden. Das Zertifikat erscheint dann in Windows wie ein eingebautes.
6. Den Fingerabdruck in der PowerShell auslesen:
   ```powershell
   Get-ChildItem Cert:\CurrentUser\My -CodeSigningCert | Format-List Subject, Thumbprint, NotAfter
   ```
7. Die Datei `%USERPROFILE%\.leikora\signatur.json` anlegen und den Fingerabdruck eintragen, in Großbuchstaben und ohne Leerzeichen:
   ```json
   {
     "bundle": {
       "windows": {
         "certificateThumbprint": "HIER_DER_FINGERABDRUCK",
         "digestAlgorithm": "sha256",
         "timestampUrl": "http://time.certum.pl",
         "tsp": true
       }
     }
   }
   ```

### Bei jeder Version
1. SimplySign Desktop starten und anmelden.
2. `release.bat` starten. Es findet `signatur.json` und signiert zuerst `leikora.exe`, dann den Installer. Fragt ein Fenster nach einer PIN, ist das die von SimplySign.
3. Prüfen, siehe unten.

Die Reihenfolge ist wichtig: erst die Windows-Signatur, dann die Update-Signatur. `release.bat` hält sie ein. Signiere den Installer deshalb **nicht nachträglich von Hand**, sonst passt `latest.json` nicht mehr und Leikora lehnt das Update ab.

### Die einzelne Exe aus build.bat
Sie wird nicht von selbst signiert. Von Hand geht es so, in der „Developer PowerShell for VS“ oder mit dem Windows SDK:
```powershell
signtool sign /sha1 HIER_DER_FINGERABDRUCK /fd sha256 /tr http://time.certum.pl /td sha256 /v dist\Leikora.exe
```

## Weg B: SignPath, kostenlos über GitHub

Voraussetzungen:
- öffentliches Repo mit freier Lizenz und mindestens einer veröffentlichten Version
- Bau durch `.github/workflows/release.yml`, nicht auf dem eigenen PC
- Zwei-Faktor-Anmeldung für alle Beteiligten und eine Freigabe von Hand bei jeder Version
- der Abschnitt „Code signing policy“ in der `README.md`

Ablauf:
1. Die erste Version ohne Windows-Signatur veröffentlichen, wie in [RELEASE.de.md](RELEASE.de.md) beschrieben.
2. Antrag stellen: https://signpath.org/apply
3. Nach der Zusage diesen Text in `README.md` einfügen, vorher nicht:
   ```markdown
   ## Code signing policy

   Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by [SignPath Foundation](https://signpath.org).

   - Authors, reviewers and approvers: [Scarala](https://github.com/Leikora)
   - Privacy policy: [PRIVACY.md](PRIVACY.md)
   ```
4. Auf GitHub unter Settings, Secrets and variables, Actions anlegen:
   - Variablen: `SIGNPATH_ORGANIZATION_ID`, `SIGNPATH_PROJECT_SLUG`, `SIGNPATH_POLICY_SLUG`
   - Secrets: `SIGNPATH_API_TOKEN`, dazu `TAURI_SIGNING_PRIVATE_KEY` mit dem Inhalt von `update.key` und `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`
5. Den Quellcode der neuen Version hochladen, dann auf GitHub unter Actions, Release auf „Run workflow“ klicken. Nicht `release.bat` veröffentlichen lassen, denn dessen Installer hat keine Windows-Signatur. Der Ablauf baut, wartet auf deine Freigabe bei SignPath und legt einen Entwurf an.

Der vorbereitete Ablauf signiert den **Installer**. Ob SignPath auch die `leikora.exe` darin signieren kann, klärst du am besten beim Einrichten mit SignPath. Dafür müsste der Ablauf um einen Schritt vor dem Packen erweitert werden.

## Prüfen
```powershell
Get-AuthenticodeSignature dist\release\Leikora_*-setup.exe | Format-List Status, SignerCertificate, TimeStamperCertificate
Get-AuthenticodeSignature "$env:LOCALAPPDATA\Leikora\leikora.exe" | Format-List Status, SignerCertificate
```
`Status` muss `Valid` sein, und beim Installer muss ein `TimeStamperCertificate` stehen. Ohne Zeitstempel wird die Signatur ungültig, sobald das Zertifikat abläuft.

## Wenn es klemmt
| Meldung | Ursache |
|---|---|
| „No certificates were found that met all the given criteria“ | SimplySign Desktop ist nicht angemeldet, oder der Fingerabdruck stimmt nicht |
| „signtool“ nicht gefunden | Im Visual Studio Installer das „Windows 11 SDK“ nachinstallieren |
| Zeitstempel schlägt fehl | Zeitserver gerade nicht erreichbar, nach ein paar Minuten noch einmal |
| Leikora lehnt das Update ab | Installer nach `release.bat` verändert oder neu signiert |
| SmartScreen warnt trotzdem | Normal bei neuen Dateien. Den Installer zusätzlich unter https://www.microsoft.com/wdsi/filesubmission zur Prüfung einreichen |
