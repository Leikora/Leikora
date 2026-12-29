# Konferenzdaten bereitstellen

`server/igdb.php` holt einmal am Tag alle Spielekonferenzen von IGDB und legt sie als JSON-Dateien ab. Leikora lädt nur diese Dateien. Dein Schlüssel bleibt auf dem Server, und kein Besucher löst eine Anfrage bei IGDB aus.

## 1. Zugang bei Twitch anlegen
IGDB gehört zu Twitch, der Zugang ist kostenlos.

1. Melde dich auf https://dev.twitch.tv/console an. Die Zwei-Faktor-Anmeldung muss in deinem Twitch-Konto eingeschaltet sein.
2. Wähle „Anwendung registrieren“. Name: frei wählbar, zum Beispiel „Leikora Feed“. OAuth-Weiterleitungs-URL: `http://localhost`. Client-Typ: Vertraulich.
3. Öffne die Anwendung über „Verwalten“, kopiere die Client-ID und erzeuge ein neues Client-Geheimnis.

## 2. Dateien auf den Server legen
1. Lege in Plesk die Subdomain `leikora.scarala.de` an und schalte ein Zertifikat von Let's Encrypt ein.
2. Lade den Ordner `server` in das Verzeichnis der Subdomain.
3. Stelle das Dokumentenstammverzeichnis auf `…/server/public`. Nur dieser Unterordner darf öffentlich sein. Skript, Zugangsdaten und Token liegen eine Ebene höher.
4. Kopiere `config.example.php` nach `config.php` und trage Client-ID und Geheimnis ein.

Nötig ist PHP 8.0 oder neuer mit der Erweiterung curl.

## 3. Täglich ausführen
Plesk: „Geplante Aufgaben“, „Aufgabe hinzufügen“, „PHP-Skript ausführen“, Pfad zu `server/igdb.php`, täglich zu einer krummen Uhrzeit wie 5:17 Uhr. Benachrichtigung: nur bei Fehlern.

Als Cronjob:

    17 5 * * * /opt/plesk/php/8.3/bin/php /var/www/vhosts/scarala.de/leikora.scarala.de/server/igdb.php

Starte die Aufgabe einmal mit „Jetzt ausführen“. Es erscheint eine Zeile wie „975 Konferenzen und 9000 Spiele geschrieben“. Danach zeigt https://leikora.scarala.de/index.json die Liste.

## Was entsteht
- `public/index.json`: alle Konferenzen mit Beginn, Ende, Stream und Anzahl der Spiele
- `public/show/<Nummer>.json`: die Spiele einer Konferenz mit Titelbild, Termin, Plattformen, Video und Shopnummern

Antwortet IGDB nicht oder fehlt plötzlich ein großer Teil der Daten, bleiben die alten Dateien stehen, und die Aufgabe endet mit einem Fehler.

## Andere Adresse
Die Adresse steht in `crates/core/src/shows.rs` in der Zeile `const FEED`. Nach einer Änderung baust du Leikora neu. Passe dann auch PRIVACY.md an.

## Quelle nennen
Leikora nennt IGDB.com auf jeder Konferenzseite als Quelle. Wer einen eigenen Dienst betreibt, braucht eigene Zugangsdaten und muss die [Bedingungen von IGDB](https://api-docs.igdb.com/#faq) selbst einhalten.
