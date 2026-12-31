# Veröffentlichen

`release.bat` und `zuruecksetzen.bat` liegen nur auf dem PC des Betreuers. Sie rufen `cargo run -p leikora-core --example release` auf, `zuruecksetzen.bat` mit `-- reset` dahinter.

## Jede Version
1. Version in `Cargo.toml` und `src-tauri/tauri.conf.json` hochzählen und in `CHANGELOG.md` beschreiben. Die Überschrift muss mit der Version beginnen, zum Beispiel `## 0.8.0`. Dieser Abschnitt wird der Text des Releases. Das Wichtigste kommt kurz und in allen Sprachen nach `ui/whatsnew.js`, daraus entsteht das Fenster nach dem Update. Fehlt dort die Version, bricht `release.bat` ab.
2. `release.bat` starten.

`release.bat` meldet dich über Git bei GitHub an, baut den Installer, signiert ihn für Updates, macht die Bilder für die README neu und prüft, was ins Repo kommt. Danach fragt es einmal nach. Mit „j“ lädt es Quellcode, Tag, Installer und `latest.json` hoch, veröffentlicht den Release und stellt Beschreibung und Themen des Repos ein. Mit „n“ bleibt alles auf dem PC.

Bricht der Upload ab, starte `release.bat` noch einmal.

Ist die Version schon veröffentlicht, fragt es vor dem Bauen, ob es den Release ersetzen soll. Alle Commits dieser Version werden dann zu einem, auch solche von der GitHub-Webseite. Dateien, die nur dort geändert wurden, holt es vorher auf den PC. Ältere Commits bleiben, wie sie sind. Wer die Version schon geladen hat, bekommt den neuen Stand nicht als Update, also nur kurz nach dem Veröffentlichen benutzen. Lag die Version schon bei winget, passt die Prüfsumme dort nicht mehr.

Leikora fragt einmal am Tag nach der neuesten Version. Entwürfe und Vorabversionen sieht es nicht.

## Noch einmal von vorn
`zuruecksetzen.bat` löscht den Release und den Tag der aktuellen Version und ersetzt `main` durch einen Stand, der nur die Lizenz enthält. Danach legt `release.bat` alles neu an. Dateien auf dem PC bleiben unverändert. Wer die Version schon geladen hat, behält sie und bekommt ein Update erst bei einer höheren Nummer.

## Schlüssel für Updates
Beim ersten Mal entsteht er in `%USERPROFILE%\.leikora\update.key`, und der öffentliche Teil landet in `src-tauri/tauri.conf.json`. **Sichere `update.key` und das Passwort**, zum Beispiel im Passwortmanager. Gehen sie verloren, können installierte Versionen kein Update mehr annehmen. Beides gehört nie ins Repo. Erst Versionen, die mit diesem Schlüssel gebaut sind, können sich selbst aktualisieren.

## Was ins Repo kommt
`.gitignore` lässt nur aufgezählte Dateien und Ordner durch. Ein neuer Ordner im Projekt kommt erst mit, wenn er dort steht. Zusätzlich bricht `release.bat` ab, wenn es Schlüssel, Tokens, Datenbanken, Protokolle, Archive, Programme oder deinen Windows-Benutzerordner findet. Die Liste der Dateien steht in `dist\upload.txt`.

## Bilder für die README
`cargo run -p leikora-core --example release -- pictures` macht sie mit Edge neu, auch ohne Release. Die Bibliothek darin ist erfunden und steht in `crates/core/examples/shots.json`, Titelbilder kommen von Steam. Deine eigene Bibliothek wird nicht gelesen.

## Webseite
`docs/index.html` mit den Dateien in `docs/site` ist die Seite https://leikora.github.io/Leikora/. `release.bat` lädt sie mit hoch und schaltet GitHub Pages beim ersten Mal ein. Klappt das nicht, auf GitHub unter Settings, Pages als Quelle „Deploy from a branch“, Branch `main`, Ordner `/docs` wählen. Die Versionsnummer und den Download holt sich die Seite selbst. Ihre Bilder liegen als WebP in `docs/site` und ändern sich nicht mit den Bildern der README.

## Stattdessen auf GitHub bauen
`.github/workflows/release.yml` baut auf einem GitHub-Rechner und legt einen Entwurf an, wenn du es dort unter Actions von Hand startest. Dafür unter Settings, Secrets and variables, Actions zwei Secrets anlegen: `TAURI_SIGNING_PRIVATE_KEY` mit dem Inhalt von `update.key` und `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.

## winget
Damit `winget install Leikora` geht, nimmt Microsoft das Paket einmal in seine Liste auf. Das klappt erst, wenn die Version auf GitHub veröffentlicht ist, weil winget den Installer von dort lädt.

1. `release.bat` legt vier Dateien in `dist\winget\<Version>`. Sie gehören zu genau dem Installer aus `dist\release`. Baut GitHub den Installer, stimmt die Prüfsumme nicht, dann `wingetcreate update` wie unten nehmen.
2. Nach dem Veröffentlichen prüfen: `winget validate dist\winget\0.7.1`
3. Einmalig `winget install wingetcreate`, dann einreichen: `wingetcreate submit dist\winget\0.7.1`. Es fragt nach deiner GitHub-Anmeldung und öffnet den Antrag im Browser.
4. Microsoft prüft den Antrag automatisch und von Hand. Danach findet `winget install Leikora` das Programm.

Bei späteren Versionen genügt `wingetcreate update Leikora.Leikora --version 0.8.0 --urls <Adresse des Installers> --submit`.

## Discord-Status
Discord verlangt für den Status eine eigene Nummer. Im [Discord Developer Portal](https://discord.com/developers/applications) „New Application“ wählen, als Namen `Leikora` eintragen und die „Application ID“ kopieren. Sie ist öffentlich und kein Geheimnis. Nur diese Zahl kommt in `crates\core\discord.txt`, dann neu bauen. Solange die Datei leer ist, erscheint der Schalter nicht in den Einstellungen.

## Windows-Signatur
Die Update-Signatur oben ist nicht dieselbe wie die Windows-Signatur. Wie du Exe und Installer für Windows signierst, steht in [SIGNIEREN.de.md](SIGNIEREN.de.md).
