<?php

declare(strict_types=1);

const TOKEN_URL = 'https://id.twitch.tv/oauth2/token';
const API_URL = 'https://api.igdb.com/v4/';
const PAKET = 500;

if (PHP_SAPI !== 'cli') {
    http_response_code(404);
    exit;
}

function melde(string $text): void
{
    echo date('Y-m-d H:i:s ') . $text . PHP_EOL;
}

function schreibe(string $datei, array $daten, int $rechte = 0644): void
{
    $json = json_encode($daten, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES | JSON_INVALID_UTF8_SUBSTITUTE | JSON_THROW_ON_ERROR);
    $neu = $datei . '.neu';
    touch($neu);
    chmod($neu, $rechte);
    if (file_put_contents($neu, $json) !== strlen($json) || !rename($neu, $datei)) {
        throw new RuntimeException("$datei lässt sich nicht schreiben");
    }
}

function sende(string $url, string $inhalt, array $kopf): array
{
    $c = curl_init($url);
    curl_setopt_array($c, [
        CURLOPT_POST => true,
        CURLOPT_POSTFIELDS => $inhalt,
        CURLOPT_HTTPHEADER => $kopf,
        CURLOPT_RETURNTRANSFER => true,
        CURLOPT_CONNECTTIMEOUT => 15,
        CURLOPT_TIMEOUT => 60,
        CURLOPT_ENCODING => '',
        CURLOPT_USERAGENT => 'Leikora-Feed/1.0 (+https://github.com/Leikora/Leikora)',
    ]);
    $antwort = curl_exec($c);
    return [(int) curl_getinfo($c, CURLINFO_RESPONSE_CODE), is_string($antwort) ? $antwort : '', curl_error($c)];
}

final class Igdb
{
    private string $token = '';
    private float $zuletzt = 0;

    public function __construct(private string $id, private string $geheim, private string $ablage, private string $anmeldung, private string $api)
    {
        $alt = is_file($ablage) ? json_decode((string) file_get_contents($ablage), true) : null;
        if (is_array($alt) && ($alt['bis'] ?? 0) > time() + 86400 && ($alt['id'] ?? '') === $id) {
            $this->token = $alt['token'];
        }
    }

    private function anmelden(): void
    {
        $felder = http_build_query(['client_id' => $this->id, 'client_secret' => $this->geheim, 'grant_type' => 'client_credentials']);
        [$status, $antwort, $fehler] = sende($this->anmeldung, $felder, ['Content-Type: application/x-www-form-urlencoded']);
        $daten = json_decode($antwort, true);
        if ($status !== 200 || empty($daten['access_token'])) {
            throw new RuntimeException("Anmeldung bei Twitch abgelehnt ($status $fehler). Stimmen client_id und client_secret?");
        }
        $this->token = $daten['access_token'];
        schreibe($this->ablage, ['id' => $this->id, 'token' => $this->token, 'bis' => time() + (int) ($daten['expires_in'] ?? 0)], 0600);
    }

    public function frage(string $was, string $abfrage): array
    {
        if ($this->token === '') {
            $this->anmelden();
        }
        for ($versuch = 1; ; $versuch++) {
            usleep((int) max(0, 300000 - (microtime(true) - $this->zuletzt) * 1000000));
            $kopf = ["Client-ID: $this->id", "Authorization: Bearer $this->token", 'Accept: application/json', 'Content-Type: text/plain'];
            [$status, $antwort, $fehler] = sende($this->api . $was, $abfrage, $kopf);
            $this->zuletzt = microtime(true);
            $daten = $status === 200 ? json_decode($antwort, true) : null;
            if (is_array($daten)) {
                return $daten;
            }
            if ($versuch >= 4) {
                throw new RuntimeException("IGDB antwortet bei $was mit $status $fehler " . substr($antwort, 0, 200));
            }
            if ($status === 401) {
                $this->anmelden();
            } else {
                sleep($versuch * 2);
            }
        }
    }

    public function alle(string $was, string $felder, string $filter): array
    {
        $alle = [];
        do {
            $teil = $this->frage($was, "fields $felder; where $filter; sort id asc; limit " . PAKET . '; offset ' . count($alle) . ';');
            array_push($alle, ...$teil);
        } while (count($teil) === PAKET);
        return $alle;
    }
}

function shops(array $spiel): array
{
    $muster = [
        'steam' => '~store\.steampowered\.com/app/(\d+)~i',
        'epic' => '~epicgames\.com/(?:store/)?(?:[a-z]{2}(?:-[a-z]{2,4})?/)?(?:p|product)/([a-z0-9-]+)~i',
        'gog' => '~gog\.com/(?:[a-z]{2}/)?(game/[a-z0-9_]+)~i',
        'xbox' => '~(?:microsoft|xbox)\.com/.*?/([9BC][0-9A-Z]{11})(?:/\d{4})?/?(?:[?#]|$)~i',
        'playstation' => '~store\.playstation\.com/(?:[a-z]{2}-[a-z-]+/)?((?:concept|product)/[A-Z0-9_-]+)~i',
    ];
    $gefunden = [];
    foreach (array_merge($spiel['external_games'] ?? [], $spiel['websites'] ?? []) as $link) {
        foreach ($muster as $shop => $regel) {
            if (!isset($gefunden[$shop]) && preg_match($regel, $link['url'] ?? '', $treffer)) {
                $gefunden[$shop] = $treffer[1];
            }
        }
    }
    return $gefunden;
}

function genres(array $spiel): array
{
    $namen = [
        'Action' => 'action', "Hack and slash/Beat 'em up" => 'action', 'Arcade' => 'action', 'Adventure' => 'adventure', 'Visual Novel' => 'story',
        'Role-playing (RPG)' => 'rpg', 'Strategy' => 'strategy', 'Real Time Strategy (RTS)' => 'strategy', 'Turn-based strategy (TBS)' => 'strategy',
        'Tactical' => 'strategy', 'MOBA' => 'strategy', '4X (explore, expand, exploit, and exterminate)' => 'strategy', 'Simulator' => 'simulation',
        'Shooter' => 'shooter', 'Puzzle' => 'puzzle', 'Platform' => 'platformer', 'Racing' => 'racing', 'Sport' => 'sports', 'Fighting' => 'fighting',
        'Card & Board Game' => 'cards', 'Point-and-click' => 'pointclick', 'Horror' => 'horror', 'Fantasy' => 'fantasy', 'Science fiction' => 'scifi',
        'Survival' => 'survival', 'Open world' => 'openworld', 'Business' => 'management',
    ];
    $eigene = array_column(array_merge($spiel['genres'] ?? [], $spiel['themes'] ?? []), 'name');
    return array_values(array_unique(array_values(array_intersect_key($namen, array_flip($eigene)))));
}

function termin(array $spiel): ?string
{
    $tag = $spiel['first_release_date'] ?? null;
    if ($tag === null) {
        return null;
    }
    foreach ($spiel['release_dates'] ?? [] as $r) {
        if (($r['date'] ?? null) !== $tag) {
            continue;
        }
        $text = trim($r['human'] ?? '');
        if (preg_match('~^\d{4}$~', $text)) {
            return $text;
        }
        if (preg_match('~^Q([1-4]) (\d{4})$~', $text, $t)) {
            return "$t[2]-Q$t[1]";
        }
        if (preg_match('~^[A-Z][a-z]{2,8} \d{4}$~', $text)) {
            return gmdate('Y-m', $tag);
        }
    }
    return gmdate('Y-m-d', $tag);
}

function bild(?string $id, string $groesse): ?string
{
    return $id ? "https://images.igdb.com/igdb/image/upload/t_$groesse/$id.jpg" : null;
}

function schlank(array $werte): array
{
    return array_filter($werte, fn($w) => $w !== null && $w !== '' && $w !== []);
}

function hole(array $k): void
{
    $ziel = rtrim($k['ziel'], '/');
    foreach ([$ziel, "$ziel/show"] as $ordner) {
        if (!is_dir($ordner) && !mkdir($ordner, 0755, true)) {
            throw new RuntimeException("$ordner lässt sich nicht anlegen");
        }
    }
    $igdb = new Igdb($k['client_id'], $k['client_secret'], __DIR__ . '/token.json', $k['anmeldung'] ?? TOKEN_URL, $k['api'] ?? API_URL);

    $ab = gmmktime(0, 0, 0, 1, 1, (int) ($k['ab_jahr'] ?? 2016));
    $felder = 'name,slug,start_time,end_time,live_stream_url,games,event_networks.url,videos.game,videos.video_id';
    $events = array_filter($igdb->alle('events', $felder, "start_time >= $ab"), fn($e) => !empty($e['name']) && !empty($e['slug']));

    $vorher = json_decode((string) @file_get_contents("$ziel/index.json"), true);
    $alt = count($vorher['shows'] ?? []);
    if (!$events || count($events) < $alt * 0.8) {
        throw new RuntimeException(count($events) . " Events statt zuletzt $alt, die alten Dateien bleiben stehen");
    }

    $ids = array_values(array_unique(array_merge(...array_map(fn($e) => $e['games'] ?? [], array_values($events)))));
    sort($ids);
    $spiele = [];
    $felder = 'name,first_release_date,release_dates.date,release_dates.human,cover.image_id,platforms.name,genres.name,themes.name,external_games.url,websites.url,videos.video_id';
    foreach (array_chunk($ids, PAKET) as $teil) {
        foreach ($igdb->frage('games', "fields $felder; where id = (" . implode(',', $teil) . '); limit ' . PAKET . ';') as $s) {
            $filme = array_column($s['videos'] ?? [], 'video_id');
            $spiele[$s['id']] = schlank([
                'title' => trim($s['name'] ?? ''),
                'image' => bild($s['cover']['image_id'] ?? null, 'cover_big_2x'),
                'date' => termin($s),
                'on' => array_values(array_filter(array_column($s['platforms'] ?? [], 'name'))),
                'film' => array_pop($filme),
                'shops' => shops($s),
                'genres' => genres($s),
            ]);
        }
    }
    if (count($spiele) < count($ids) * 0.8) {
        throw new RuntimeException(count($spiele) . ' von ' . count($ids) . ' Spielen erhalten, die alten Dateien bleiben stehen');
    }

    $liste = [];
    foreach ($events as $e) {
        $filme = array_column($e['videos'] ?? [], 'video_id', 'game');
        $gezeigt = [];
        foreach (array_unique($e['games'] ?? []) as $id) {
            if (empty($spiele[$id]['title'])) {
                continue;
            }
            $gezeigt[] = isset($filme[$id]) ? ['film' => $filme[$id]] + $spiele[$id] : $spiele[$id];
        }
        schreibe("$ziel/show/{$e['id']}.json", ['id' => $e['id'], 'games' => $gezeigt]);
        $netze = array_column($e['event_networks'] ?? [], 'url');
        $liste[] = schlank([
            'id' => $e['id'],
            'name' => trim($e['name']),
            'slug' => $e['slug'],
            'start' => $e['start_time'],
            'end' => $e['end_time'] ?? null,
            'watch' => $e['live_stream_url'] ?? current(preg_grep('~youtu\.?be|twitch\.tv~', $netze)) ?: null,
            'n' => count($gezeigt),
        ]);
    }
    usort($liste, fn($a, $b) => [$a['start'], $a['id']] <=> [$b['start'], $b['id']]);
    schreibe("$ziel/index.json", ['version' => 1, 'at' => time(), 'source' => 'IGDB.com', 'url' => 'https://www.igdb.com', 'shows' => $liste]);

    $gueltig = array_flip(array_column($liste, 'id'));
    foreach (glob("$ziel/show/*.json") as $datei) {
        if (!isset($gueltig[(int) basename($datei, '.json')])) {
            unlink($datei);
        }
    }
    melde(count($liste) . ' Konferenzen und ' . count($spiele) . ' Spiele geschrieben');
}

set_time_limit(0);
ini_set('memory_limit', '512M');
$sperre = fopen(__DIR__ . '/lauf.lock', 'c');
if (!$sperre || !flock($sperre, LOCK_EX | LOCK_NB)) {
    melde('Ein anderer Abruf läuft noch');
    exit(1);
}
try {
    $pfad = $argv[1] ?? __DIR__ . '/config.php';
    if (!is_file($pfad)) {
        throw new RuntimeException('config.php fehlt. Kopiere config.example.php und trage deine Zugangsdaten ein.');
    }
    $config = require $pfad;
    if (empty($config['client_id']) || empty($config['client_secret'])) {
        throw new RuntimeException('In config.php fehlen client_id und client_secret');
    }
    hole($config);
} catch (Throwable $e) {
    melde('Fehler: ' . $e->getMessage());
    exit(1);
}
