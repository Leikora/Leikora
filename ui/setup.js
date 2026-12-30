const WZ = { n: 0 };
const endSetup = guard(async v => {
  await save({ setup_done: true, news_seen: S.st.version });
  hist = [];
  pos = -1;
  go(v);
  if (v === 'library' && !S.busy.size) syncAll();
  offerTour();
});

function setup(main, _, top) {
  const steps = [
      T('Willkommen', 'Welcome'),
      T('Konten', 'Accounts'),
      T('Profil', 'Profile'),
      T('Shops', 'Shops'),
      T('Angebote', 'Deals'),
      T('Meldungen', 'Notifications'),
      T('Schnellstart', 'Quick start'),
      T('Fertig', 'Done'),
    ],
    n = WZ.n,
    body = h('div.wbody'),
    on = S.plats.filter(p => p.connected).length;
  const to = i => {
      WZ.n = i;
      render();
    },
    title = (t, s) => body.append(h('h1.title', {}, t), h('p.lead', {}, s));
  if (n === 0) {
    title(
      T('Alle deine Spiele an einem Ort', 'All your games in one place'),
      T(
        'Leikora sammelt die Spiele aus deinen Launchern, startet sie und zeigt dir, was sich zu kaufen lohnt. In zwei Minuten ist alles eingerichtet.',
        'Leikora gathers the games from your launchers, starts them and shows you what is worth buying. Setup takes two minutes.'
      )
    );
    body.append(language(), h('h2', {}, T('Wie soll es aussehen?', 'How should it look?')), themePick());
  } else if (n === 1) {
    title(
      T('Verbinde deine Konten', 'Connect your accounts'),
      T(
        'Installierte Spiele findet Leikora auch ohne Anmeldung. Mit deinen Konten kommen alle anderen dazu, samt Spielzeit und Erfolgen. Dein Passwort gibst du nur auf der Seite des Anbieters ein.',
        'Leikora finds installed games without signing in. Your accounts add the rest, including playtime and achievements. You only enter your password on the provider’s own page.'
      )
    );
    const state = p => {
      if (p.connected)
        return S.busy.has(p.id) ? T('Verbunden, liest Spiele ein …', 'Connected, reading games …') : T('Verbunden, ', 'Connected, ') + games_(p.count);
      if (S.linking.has(p.id)) return T('Warte auf Anmeldung …', 'Waiting for sign-in …');
      return p.client ? T('Client ist installiert', 'Client is installed') : T('Verbinden', 'Connect');
    };
    const tile = p =>
      h(
        'div',
        {},
        h(
          'button',
          { class: p.connected ? 'on' : '', disabled: p.connected || S.linking.has(p.id), onclick: () => connect(p) },
          dot(p.id),
          h('span', {}, h('b', {}, p.name), h('small', {}, state(p))),
          p.connected ? ico('check') : ''
        ),
        skillBtn(p)
      );
    const list = S.plats.filter(p => p.login).sort((a, b) => !!b.client - !!a.client);
    body.append(h('div.wacc', {}, list.map(tile)));
  } else if (n === 2) {
    title(
      T('Wie heißt du?', 'What is your name?'),
      T(
        'Name und Bild stehen auf deiner Profilseite. Ist Steam verbunden, übernimmt Leikora beides von dort, solange du nichts änderst.',
        'Your name and picture appear on your profile. If Steam is connected, Leikora uses both from there unless you change them.'
      )
    );
    body.append(meForm(save));
  } else if (n === 3) {
    const all = Object.keys(DEALERS),
      off = S.set.dealers_off || [],
      any = all.some(d => !off.includes(d));
    title(
      T('Möchtest du Zusatzshops?', 'Would you like extra shops?'),
      T(
        'Neben den Shops deiner Konten gibt es Händler, die Schlüssel für Steam und andere Launcher verkaufen, oft günstiger. Wählst du sie aus, stehen sie im Store und im Preisvergleich. Ein Konto ist dafür nicht nötig.',
        'Besides the shops of your accounts, there are sellers of keys for Steam and other launchers, often at lower prices. The ones you pick appear in the store and in price comparisons. You do not need an account.'
      )
    );
    body.append(
      opt(
        T('Zusatzshops anzeigen', 'Show extra shops'),
        null,
        segment(
          [
            ['yes', T('Ja', 'Yes')],
            ['no', T('Nein', 'No')],
          ],
          any ? 'yes' : 'no',
          async v => {
            await save({ dealers_off: v === 'yes' ? [] : all });
            again();
          }
        )
      ),
      any ? opt(T('Welche?', 'Which ones?'), null, dealerPick()) : ''
    );
  } else if (n === 4) {
    title(
      T('Angebote, die zu dir passen', 'Deals that suit you'),
      T(
        'Leikora vergleicht Preise und ordnet Angebote nach dem, was du spielst. Das wird nur auf diesem PC berechnet.',
        'Leikora compares prices and sorts deals by what you play. This is worked out on this PC only.'
      )
    );
    body.append(...country(), mySubs(), check('import_wishlist', T('Wunschlisten der Konten übernehmen', 'Import wishlists from accounts')));
  } else if (n === 5) {
    title(
      T('Wobei darf Leikora sich melden?', 'When should Leikora speak up?'),
      T(
        'Alles Eingeschaltete landet in der Glocke oben rechts. Auf Wunsch kommt dazu eine Windows-Meldung.',
        'Everything you turn on goes to the bell at the top right. If you like, Windows notifies you as well.'
      )
    );
    body.append(notifyMenu());
  } else if (n === 6) {
    title(
      T('Schnell ins Spiel', 'Straight into the game'),
      T(
        'Ein Tastendruck, ein paar Buchstaben, Eingabetaste. Mit F11 wechselst du in die große Ansicht für Fernseher und Controller.',
        'One key press, a few letters, Enter. Press F11 for the big view made for TVs and controllers.'
      )
    );
    body.append(
      ...desk(),
      syncEvery(),
      check(
        'close_client',
        T('Client nach dem Spielen schließen', 'Close the client after playing'),
        T('Nur wenn Leikora ihn gestartet hat.', 'Only if Leikora started it.')
      )
    );
  } else {
    const c = S.lib.length;
    title(
      c ? T(`${games_(c)} gefunden`, X`${games_(c)} found`) : T('Alles eingerichtet', 'All set'),
      S.busy.size
        ? T('Der Abgleich läuft im Hintergrund weiter, du kannst schon loslegen.', 'Syncing continues in the background, you can start right away.')
        : on
          ? T('Genres und Titelbilder kommen in den nächsten Minuten nach.', 'Genres and covers follow over the next few minutes.')
          : T(
              'Du hast noch kein Konto verbunden. Das geht jederzeit unter Einstellungen, Plattformen.',
              'You have not connected an account yet. You can do that any time under Settings, Platforms.'
            )
    );
    if (c)
      body.append(
        h(
          'div.wcov',
          { 'aria-hidden': 'true' },
          S.lib
            .filter(g => safeImg(covers(g).find(safeImg)))
            .sort((a, b) => b.minutes - a.minutes)
            .slice(0, 14)
            .map(g => pic(covers(g), () => ''))
        )
      );
    body.append(
      h(
        'div.acts2',
        {},
        h('button.btn.play', { onclick: () => endSetup('library') }, T('Zur Bibliothek', 'Go to library')),
        h('button.btn', { style: { 'min-height': '54px' }, onclick: () => endSetup('profile') }, T('Mein Profil ansehen', 'View my profile')),
        h('button.btn', { style: { 'min-height': '54px' }, onclick: () => endSetup('store') }, T('Angebote ansehen', 'Browse deals'))
      )
    );
  }
  const sc = h('div.scroll', {}, body);
  main.replaceChildren(
    h(
      'div.wiz',
      {},
      h(
        'header',
        {},
        h(
          'ol',
          {},
          steps.map((t, i) =>
            h(
              'li',
              { class: i === n ? 'on' : i < n ? 'ok' : '', 'aria-current': i === n ? 'step' : null },
              h('button', { onclick: () => to(i) }, h('i', {}, i < n ? ico('check') : i + 1), t)
            )
          )
        ),
        n < 7 && h('button.link', { onclick: () => endSetup('library') }, T('Überspringen', 'Skip'))
      ),
      sc,
      n < 7
        ? h(
            'footer',
            {},
            n ? h('button.btn', { onclick: () => to(n - 1) }, T('Zurück', 'Back')) : h('span'),
            h('button.btn.pri', { onclick: () => to(n + 1) }, n === 1 && !on ? T('Ohne Konto weiter', 'Continue without an account') : T('Weiter', 'Next'))
          )
        : ''
    )
  );
  sc.scrollTop = top || 0;
}
