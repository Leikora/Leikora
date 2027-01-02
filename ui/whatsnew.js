const NEWS_IN = () => [
  [
    '0.7.6',
    [
      [
        'image',
        T('Besser lesbar auf jedem Artwork', 'Easier to read on any artwork'),
        T(
          'Menüs, Reiter und Knöpfe haben jetzt eine eigene Fläche, und Texte heben sich vom Hintergrund ab.',
          'Menus, tabs and buttons now have their own backing, and text stands out from the background.'
        ),
      ],
      [
        'sync',
        T('Flüssig mit großer Bibliothek', 'Fluid with a large library'),
        T(
          'Suchen, Blättern und der Programmstart laufen deutlich flüssiger, auch mit Tausenden Spielen.',
          'Searching, scrolling and starting are much smoother, even with thousands of games.'
        ),
      ],
      [
        'key',
        T('Battle.net und Humble Bundle', 'Battle.net and Humble Bundle'),
        T(
          'Meldet Battle.net dich ab, bleiben deine Spiele ohne Fehlermeldung stehen. Humble Bundle zeigt offene Keys und Spiele ohne Kopierschutz.',
          'If Battle.net signs you out, your games stay without an error. Humble Bundle shows unredeemed keys and DRM-free games.'
        ),
      ],
      [
        'clock',
        T('Was lief an dem Tag?', 'What did you play that day?'),
        T(
          'Zeig in der Profilstatistik auf einen Tag, und Leikora nennt die Spiele und wie lange sie liefen.',
          'Point at a day in your profile statistics, and Leikora lists the games and how long you played them.'
        ),
      ],
    ],
  ],
  [
    '0.7.5',
    [
      [
        'cal',
        T('Dein Verlauf reicht weiter zurück', 'Your history reaches further back'),
        T(
          'Leikora übernimmt Spielsitzungen aus dem Steam-Protokoll auf diesem PC, auch aus der Zeit vor der Installation. Nichts zählt doppelt, Abzeichen zählen weiterhin erst ab der Installation.',
          'Leikora adds play sessions from the Steam log on this PC, even from before you installed it. Nothing counts twice, and badges still only count from the installation.'
        ),
      ],
      [
        'close',
        T('Der Client schließt nach dem Spielen', 'The client closes after playing'),
        T(
          'Das klappt jetzt auch, wenn du mehrmals oder verschiedene Spiele startest. Clients, die du selbst geöffnet hast, bleiben offen.',
          'This now also works when you start several games or the same one again. Clients you opened yourself stay open.'
        ),
      ],
    ],
  ],
  [
    '0.7.4',
    [
      [
        'image',
        T('Der Store im Licht des großen Spiels', 'The store in the light of the featured game'),
        T(
          'Das Artwork im Hintergrund gehört jetzt immer zum groß gezeigten Spiel und blendet mit ihm über.',
          'The artwork in the background now always belongs to the large featured game and fades over with it.'
        ),
      ],
      [
        'find',
        T('Suche im Store ohne Aussetzer', 'Store search without dropouts'),
        T(
          'Geöffnete Suchseiten sind beim nächsten Mal sofort da und werden im Hintergrund aufgefrischt. Leikora fragt Steam seltener und macht nach einer Pause von selbst weiter.',
          'Search pages you opened are there at once next time and get refreshed in the background. Leikora asks Steam less often and goes on by itself after a break.'
        ),
      ],
    ],
  ],
  [
    '0.7.3',
    [
      [
        'users',
        T('Deine Freunde an einem Ort', 'Your friends in one place'),
        T(
          'Oben rechts öffnest du eine Liste mit deinen Freunden von Steam, Xbox, PlayStation, Epic, GOG, EA und Ubisoft. Du siehst, wer online ist und was gerade gespielt wird, soweit die Plattform es verrät.',
          'At the top right you open a list of your friends from Steam, Xbox, PlayStation, Epic, GOG, EA and Ubisoft. It shows who is online and what they are playing, as far as the platform tells.'
        ),
      ],
      [
        'clock',
        T('Spielzeit zählt immer', 'Playtime always counts'),
        T(
          'Leikora misst jetzt auch, wenn du ein Spiel im Launcher oder auf dem Desktop startest. Leerlauf wird getrennt gezählt.',
          'Leikora now also measures games you start from their launcher or the desktop. Idle time is counted separately.'
        ),
      ],
      [
        'gift',
        T('Der Store ist sofort da', 'The store is there at once'),
        T(
          'Er zeigt gleich den letzten Stand und holt neue Angebote unbemerkt im Hintergrund. Auch ohne Internet kannst du darin stöbern.',
          'It shows what was loaded last and fetches new deals quietly in the background. You can even browse it without internet.'
        ),
      ],
      [
        'image',
        T('Artworks im Hintergrund', 'Artwork in the background'),
        T(
          'Store und Wunschliste zeigen bei jedem Besuch ein anderes Spiel. Im Profil wählst du selbst eins aus deiner Bibliothek.',
          'The store and wishlist show a different game with every visit. In your profile you pick one from your library yourself.'
        ),
      ],
      [
        'series',
        T('Spiele der Steam-Familie', 'Games from your Steam family'),
        T(
          'Geteilte Spiele stehen mit dem Namen des Besitzers in deiner Bibliothek. Leikora zeigt auch, ob gerade jemand aus der Familie spielt.',
          'Shared games appear in your library with the name of the owner. Leikora also shows whether someone in the family is playing right now.'
        ),
      ],
      [
        'check',
        T('Aufgeräumt und geprüft', 'Tidied up and checked'),
        T(
          'Die Einstellungen sind übersichtlicher, viele Fehler sind behoben, und das ganze Programm wurde auf Sicherheit geprüft.',
          'The settings are easier to find your way around, many bugs are fixed, and the whole program was checked for security.'
        ),
      ],
    ],
  ],
];
const newer = (a, b) => {
  const [x, y] = [a, b].map(v =>
    String(v || '0')
      .split('.')
      .map(Number)
  );
  return (x[0] - y[0] || x[1] - y[1] || x[2] - y[2]) > 0;
};
const RELEASES = 'https://github.com/Leikora/Leikora/releases';
const newsOf = seen => NEWS_IN().filter(([v]) => !newer(v, S.st.version) && (seen ? newer(v, seen) : v === S.st.version));
function showNews(list = newsOf()) {
  if (!list.length) return openUrl(RELEASES);
  const d = dialog(
    T(`Neu in Leikora ${S.st.version}`, X`New in Leikora ${S.st.version}`),
    h(
      'div.fresh',
      { tabindex: 0 },
      list.map(([v, l]) => [
        list.length > 1 ? h('h3', {}, v) : '',
        l.map(([i, t, x]) => h('div', {}, ico(i), h('div', {}, h('b', {}, t), h('p.muted', {}, x)))),
      ])
    ),
    [
      [T('Alle Änderungen', 'All changes'), () => (openUrl(RELEASES + '/tag/v' + S.st.version), false)],
      [T('Alles klar', 'Got it'), null, 'pri'],
    ]
  );
  d.classList.add('wide');
  d.querySelector('.btn.pri').focus();
}
function newsAfterUpdate() {
  if (!S.set.setup_done || S.set.news_seen === S.st.version) return;
  if (document.hidden || document.querySelector('dialog[open]') || hist[pos]?.view === 'setup' || S.run.size) return void setTimeout(newsAfterUpdate, 3000);
  const l = newsOf(S.set.news_seen);
  save({ news_seen: S.st.version });
  if (l.length) showNews(l);
}
