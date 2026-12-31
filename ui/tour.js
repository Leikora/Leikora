const TOUR = () => [
  {
    view: ['library'],
    at: '#nav',
    kids: true,
    title: T('Deine fünf Bereiche', 'Your five areas'),
    text: T(
      'Von hier kommst du überall hin. Die Pfeile links daneben gehen vor und zurück wie im Browser.',
      'You get everywhere from here. The arrows on the left go back and forward like in a browser.'
    ),
  },
  {
    view: ['library'],
    at: '#main .tools',
    title: T('Alle Spiele, ein Regal', 'All games on one shelf'),
    text: T(
      'Hier steht deine ganze Sammlung, doppelte Spiele nur einmal. Filtere nach Plattform, Liste oder Status, oder tipp einfach einen Namen ein.',
      'Your whole collection lives here, duplicates only once. Filter by platform, list or status, or simply type a name.'
    ),
  },
  {
    view: ['library'],
    at: '#main .shelf .card',
    when: () => S.lib.length && !S.sofa,
    title: T('Ein Klick aufs Cover', 'One click on a cover'),
    text: T(
      'Dahinter findest du alles zum Spiel: starten, installieren, Spielzeit, Erfolge, Notizen und deine Wertung.',
      'Behind it is everything about the game: play, install, playtime, achievements, notes and your rating.'
    ),
  },
  {
    view: ['library'],
    at: '#pickbtn',
    when: () => S.lib.length && !S.sofa,
    title: T('Viele Spiele auf einmal', 'Many games at once'),
    text: T(
      'Mit dem Haken wählst du mehrere Spiele aus und gibst ihnen zusammen Status, Liste oder Tag. Mit der Umschalttaste nimmst du eine ganze Reihe.',
      'The check mark lets you select several games and give them a status, list or tag together. Hold Shift to take a whole range.'
    ),
  },
  {
    view: ['library'],
    at: '#dlcbtn',
    when: () => S.lib.some(steamOf),
    title: T('Was fehlt dir noch?', 'What are you missing?'),
    text: T(
      'Hier stehen die Erweiterungen deiner meistgespielten Steam-Spiele, mit Preisen und dem Hinweis, wann ein Paket günstiger ist.',
      'This lists the expansions of your most played Steam games, with prices and a hint when a set is cheaper.'
    ),
  },
  {
    view: ['store'],
    at: '#main .shopcards',
    title: T('Ein Store für alle Shops', 'One store for every shop'),
    text: T(
      'Leikora sammelt die Angebote deiner verbundenen Shops. Spiele, die du schon hast, bleiben ausgeblendet.',
      'Leikora gathers the deals from your connected shops. Games you already own stay hidden.'
    ),
  },
  {
    view: ['store'],
    at: '#main .jumps',
    title: T('Direkt zum Abschnitt', 'Straight to a section'),
    text: T(
      'Die Leiste bleibt beim Scrollen oben. Neu dabei sind Geheimtipps: Spiele, die wenige kennen und fast alle loben, nach Preis sortierbar.',
      'The bar stays at the top while you scroll. It also leads to the hidden gems: games few people know and almost everyone praises, by price range.'
    ),
  },
  {
    view: ['store'],
    at: '#main .shead .tags',
    title: T('Studios und Trailer-Kino', 'Studios and trailer cinema'),
    text: T(
      'Folge deinen Lieblingsstudios, dann erfährst du von neuen Spielen, Terminen und Angeboten. Im Trailer-Kino laufen passende Trailer nacheinander, ein Knopf setzt das Spiel auf die Wunschliste.',
      'Follow your favourite studios to hear about new games, dates and deals. The trailer cinema plays matching trailers one after another, and one button puts the game on your wishlist.'
    ),
  },
  {
    view: ['store'],
    at: '#search',
    when: () => !S.sofa,
    title: T('Suchen und vergleichen', 'Search and compare'),
    text: T(
      'Die Suche fragt alle Shops gleichzeitig. Auf der Seite eines Spiels siehst du dann, wo es am wenigsten kostet, ob es eine Demo gibt und ob ein Early-Access-Spiel noch Updates bekommt.',
      'The search asks every shop at once. The page of a game then shows where it costs least, whether there is a demo and whether an Early Access game still gets updates.'
    ),
  },
  {
    view: ['shows'],
    at: '#main .shtools',
    title: T('Alle Spielekonferenzen', 'Every game showcase'),
    text: T(
      'State of Play, Nintendo Direct und viele mehr, mit Erinnerung vor dem Start. Danach siehst du alle gezeigten Spiele und was davon für dich dabei war.',
      'State of Play, Nintendo Direct and many more, with a reminder before they start. Afterwards you see every game shown and what was in it for you.'
    ),
  },
  {
    view: ['wishlist'],
    at: '#main .head',
    title: T('Eine Wunschliste statt sechs', 'One wishlist instead of six'),
    text: T(
      'Die Wunschlisten deiner Konten landen hier. Sortiere sie in Ordner und setz einen Preisalarm. Leikora meldet sich bei Angeboten und neuen Demos.',
      'The wishlists of your accounts end up here. Sort them into folders and set a price alarm. Leikora tells you about sales and new demos.'
    ),
  },
  {
    view: ['profile', 'home'],
    at: '#main .ptabs',
    title: T('Dein Spielerprofil', 'Your player profile'),
    text: T(
      'Statistik, Erfolge, Abzeichen, Ausgaben und Jahresrückblick. Alles wird nur auf deinem PC berechnet.',
      'Statistics, achievements, badges, spending and your year in review. All of it is worked out on your PC only.'
    ),
  },
  {
    view: ['profile', 'home'],
    at: '#main .phead .btn.pri',
    title: T('Keine Idee, was du spielen sollst?', 'No idea what to play?'),
    text: T(
      'Sag, wie viel Zeit du hast, und Leikora schlägt dir etwas aus deiner Sammlung vor.',
      'Say how much time you have and Leikora suggests something from your collection.'
    ),
  },
  {
    view: ['profile', 'friends'],
    at: '#main .people',
    when: () => P('steam').connected,
    title: T('Was spielt ihr zusammen?', 'What will you play together?'),
    text: T(
      'Wähle deine Freunde aus. Du siehst, welche Spiele ihr alle habt und welches am wenigsten kostet, wenn es noch jemandem fehlt.',
      'Pick your friends. You see which games you all own and which one costs least when someone still needs it.'
    ),
  },
  {
    view: ['profile', 'home'],
    at: '#mbtn',
    when: () => matesOn().length && !S.sofa,
    title: T('Deine Freunde an einem Ort', 'Your friends in one place'),
    text: T(
      'Dieser Knopf blendet die Freundesliste ein und aus. Du siehst, wer online ist und was gespielt wird, über alle verbundenen Plattformen.',
      'This button shows and hides the friends list. You see who is online and what they are playing, across all connected platforms.'
    ),
  },
  {
    view: ['profile', 'home'],
    at: '#bell',
    title: T('Hier meldet sich Leikora', 'Where Leikora speaks up'),
    text: T(
      'Angebote, Neuerscheinungen, Gratis-Spiele, Demos und neue Abzeichen. Was davon kommt, wählst du in den Einstellungen.',
      'Sales, releases, free games, demos and new badges. You choose in the settings which of them appear.'
    ),
  },
  {
    view: ['profile', 'home'],
    at: '#tv',
    when: () => !S.sofa,
    title: T('Ab aufs Sofa', 'Off to the sofa'),
    text: T(
      'F11 oder dieser Knopf macht alles groß genug für den Fernseher. Du steuerst dann mit dem Controller.',
      'F11 or this button makes everything big enough for the TV. You then steer with a controller.'
    ),
  },
  {
    view: ['settings', 'platforms'],
    at: '#main .set>nav',
    kids: true,
    title: T('Passt etwas nicht?', 'Something not right?'),
    text: T(
      'Konten, Aussehen, Shops und Meldungen stellst du hier ein. Unter „Über und Hilfe“ kannst du diese Tour jederzeit wiederholen.',
      'Accounts, appearance, shops and notifications are set here. Under “About and help” you can repeat this tour any time.'
    ),
  },
];

const offerTour = () =>
  !S.set.tour_done &&
  dialog(
    T('Kurz umsehen?', 'A quick look around?'),
    T(
      'Leikora zeigt dir in zwei Minuten, wo du was findest. Die Tour gibt es später auch unter Einstellungen, Über und Hilfe.',
      'Leikora shows you where to find things in two minutes. The tour is also available later under Settings, About and help.'
    ),
    [
      [T('Nein danke', 'No thanks'), () => save({ tour_done: true })],
      [T('Tour starten', 'Start the tour'), () => void setTimeout(tour), 'pri'],
    ]
  );

const frame = (e, kids) => {
  const l = (kids ? [...e.children] : [e]).map(x => x.getBoundingClientRect()).filter(r => r.width),
    m = (f, k) => f(...l.map(r => r[k]));
  return l.length ? { left: m(Math.min, 'left'), top: m(Math.min, 'top'), right: m(Math.max, 'right'), bottom: m(Math.max, 'bottom') } : null;
};

function tour() {
  const steps = TOUR().filter(s => !s.when || s.when()),
    home = pos,
    spot = h('div.spot'),
    card = h('div.tcard', { 'aria-live': 'polite' }),
    d = h('dialog.tour', { 'aria-label': T('Rundgang', 'Tour') }, spot, card);
  let n = -1,
    seen = '',
    found = -1,
    since = 0;
  const place = () => {
    const e = document.querySelector(steps[n].at),
      r = e && frame(e, steps[n].kids),
      ok = !!r;
    if (!ok && performance.now() - since < 2500) return;
    if (ok && found !== n) {
      found = n;
      if (r.bottom > innerHeight && e.closest('.scroll')) return e.scrollIntoView({ block: 'center' });
    }
    const [cw, ch] = [card.offsetWidth, card.offsetHeight],
      sig = [ok && [r.left, r.top, r.right, r.bottom].map(Math.round), innerWidth, innerHeight, cw, ch, n].join();
    if (sig === seen) return;
    seen = sig;
    const pad = 8,
      box = ok
        ? {
            left: Math.max(4, r.left - pad),
            top: Math.max(4, r.top - pad),
            right: Math.min(innerWidth - 4, r.right + pad),
            bottom: Math.min(innerHeight - 4, r.bottom + pad),
          }
        : { left: innerWidth / 2, top: innerHeight / 2, right: innerWidth / 2, bottom: innerHeight / 2 };
    Object.assign(spot.style, { left: box.left + 'px', top: box.top + 'px', width: box.right - box.left + 'px', height: box.bottom - box.top + 'px' });
    spot.classList.toggle('none', !ok);
    const clamp = (v, size, all) => Math.max(16, Math.min(all - size - 16, v)),
      gap = 16;
    let [x, y] = [clamp((box.left + box.right - cw) / 2, cw, innerWidth), (innerHeight - ch) / 2];
    if (ok) {
      if (box.bottom + gap + ch < innerHeight - 16) y = box.bottom + gap;
      else if (box.top - gap - ch > 16) y = box.top - gap - ch;
      else if (box.right + gap + cw < innerWidth - 16 || box.left - gap - cw > 16) {
        x = box.right + gap + cw < innerWidth - 16 ? box.right + gap : box.left - gap - cw;
        y = clamp(box.top, ch, innerHeight);
      } else y = innerHeight - ch - 16;
    }
    Object.assign(card.style, { left: x + 'px', top: y + 'px' });
    d.classList.add('there');
  };
  const show = i => {
    if (i < 0) return;
    if (i >= steps.length) return d.close();
    const s = steps[i],
      here = hist[pos];
    n = i;
    since = performance.now();
    if (here.view !== s.view[0] || (s.view[1] && here.arg !== s.view[1])) go(...s.view);
    card.replaceChildren(
      h('small.muted', {}, T(`${i + 1} von ${steps.length}`, X`${i + 1} of ${steps.length}`)),
      h('h2', {}, s.title),
      h('p', {}, s.text),
      h(
        'div.end',
        {},
        i < steps.length - 1 && h('button.link', { onclick: () => d.close() }, T('Beenden', 'End tour')),
        i > 0 && h('button.btn', { onclick: () => show(i - 1) }, T('Zurück', 'Back')),
        h('button.btn.pri', { onclick: () => show(i + 1) }, i < steps.length - 1 ? T('Weiter', 'Next') : T('Fertig', 'Done'))
      )
    );
    card.querySelector('.pri').focus();
    place();
  };
  const tick = setInterval(place, 80);
  d.addEventListener('keydown', e => {
    if (e.key === 'ArrowRight') show(n + 1);
    if (e.key === 'ArrowLeft') show(n - 1);
  });
  d.addEventListener('close', () => {
    clearInterval(tick);
    d.remove();
    hist.length = home + 1;
    pos = home;
    again();
    if (!S.set.tour_done) save({ tour_done: true });
  });
  document.body.append(d);
  d.showModal();
  show(0);
}
