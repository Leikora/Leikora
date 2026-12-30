const KIND = () => ({
  price: [
    T('Preisalarm', 'Price alerts'),
    T('Ein Spiel von der Wunschliste erreicht deinen Wunschpreis.', 'A game on your wishlist reaches your target price.'),
  ],
  sale: [
    T('Angebote', 'Sales'),
    T(
      'Ein Spiel von der Wunschliste ist im Angebot. Meldet sich erst wieder, wenn sich der Preis ändert oder ein neues Angebot beginnt.',
      'A game on your wishlist is on sale. Speaks up again only when the price changes or a new sale starts.'
    ),
  ],
  free: [
    T('Gratis-Spiele', 'Free games'),
    T('Einer deiner Shops verschenkt ein Spiel, das du noch nicht hast.', 'One of your shops gives away a game you do not own yet.'),
  ],
  release: [T('Neuerscheinungen', 'Releases'), T('Ein Spiel von der Wunschliste ist erschienen.', 'A game on your wishlist is out.')],
  show: [
    T('Spielekonferenzen', 'Game showcases'),
    T(
      'Eine Konferenz beginnt bald, an die du erinnert werden willst, oder es war etwas für dich dabei.',
      'A showcase you asked to be reminded of starts soon, or one had something for you.'
    ),
  ],
  demo: [T('Neue Demos', 'New demos'), T('Für ein Spiel von der Wunschliste gibt es jetzt eine Demo.', 'A game on your wishlist now has a demo.')],
  early: [
    T('Early Access beendet', 'Early Access finished'),
    T('Ein Spiel aus Bibliothek oder Wunschliste ist fertig geworden.', 'A game in your library or on your wishlist is finished.'),
  ],
  goal: [T('Wochenziel', 'Weekly goal'), T('Du hast die Erfolge für diese Woche zusammen.', 'You earned this week’s achievements.')],
  badge: [T('Abzeichen', 'Badges'), T('Du hast bei einem Abzeichen eine neue Stufe erreicht.', 'You reached a new level on a badge.')],
  updates: [
    T('Spiele-Updates', 'Game updates'),
    T('Installierte Spiele von Steam, Epic oder GOG brauchen ein Update.', 'Installed games from Steam, Epic or GOG need an update.'),
  ],
  keys: [T('Ablaufende Humble-Keys', 'Expiring Humble keys'), T('Ein Key läuft in den nächsten sieben Tagen ab.', 'A key expires within the next seven days.')],
  app: [T('Neue Version von Leikora', 'New version of Leikora'), T('Auf GitHub ist ein Update erschienen.', 'An update was published on GitHub.')],
  alarm: [
    T('Zeitwecker', 'Time reminder'),
    T('Die Uhrzeit ist erreicht, zu der du erinnert werden wolltest.', 'The time you wanted to be reminded at has come.'),
  ],
  studio: [
    T('Deine Studios', 'Your studios'),
    T(
      'Ein Studio, dem du folgst, kündigt etwas an, nennt einen Termin, veröffentlicht oder reduziert ein Spiel.',
      'A studio you follow announces something, names a date, releases a game or lowers a price.'
    ),
  ],
  mile: [
    T('Meilensteine', 'Milestones'),
    T('Zum Beispiel deine 100. Stunde in einem Spiel oder das 50. durchgespielte.', 'For example your 100th hour in a game or the 50th one you finished.'),
  ],
  trouble: [T('Störungen', 'Outages'), T('Ein verbundener Anbieter hat gerade selbst Probleme.', 'A connected provider is having problems of its own.')],
  mate: [
    T('Freunde online', 'Friends online'),
    T('Ein Freund kommt online, bei dem du „Melden, wenn online“ gewählt hast.', 'A friend comes online for whom you chose “Tell me when online”.'),
  ],
  sync: [T('Probleme beim Abgleich', 'Sync problems'), T('Ein verbundenes Konto lässt sich nicht abgleichen.', 'A connected account cannot be synced.')],
});
const KIND_ICO = {
  price: 'star',
  sale: 'star',
  free: 'gift',
  release: 'cal',
  show: 'play',
  demo: 'play',
  early: 'check',
  goal: 'check',
  badge: 'star',
  updates: 'news',
  keys: 'key',
  sync: 'sync',
  alarm: 'clock',
  studio: 'users',
  mate: 'users',
  mile: 'star',
  trouble: 'info',
  app: 'news',
};

S.notes = [];
const ago_ = s => {
  const m = Math.max(0, now() - s) / 60,
    f = new Intl.RelativeTimeFormat(loc(), { numeric: 'auto' });
  return m < 60 ? f.format(-Math.round(m), 'minute') : m < 1440 ? f.format(-Math.round(m / 60), 'hour') : f.format(-Math.round(m / 1440), 'day');
};
const loadNotes = async args => {
  S.notes = await api('notices', args);
  if (!$('#notes').hidden && S.notes.some(x => !x.read)) {
    drawNotes(new Set(S.notes.filter(x => !x.read).map(x => x.id)));
    S.notes = await api('notices', { read: true });
    return drawBell(true);
  }
  drawBell();
};

function drawBell(kept) {
  const n = S.notes.filter(x => !x.read).length,
    b = $('#bell');
  b.replaceChildren(ico('bell'), n ? h('span.badge2', {}, n > 9 ? '9+' : n) : '');
  b.title = T('Benachrichtigungen', 'Notifications');
  b.setAttribute('aria-label', b.title + (n ? T(`, ${n} neu`, X`, ${n} new`) : ''));
  if (!kept && !$('#notes').hidden) drawNotes();
}

function drawNotes(fresh = new Set()) {
  const follow = x => {
    closeNotes();
    if (x.to?.view === 'mates') showMates(true);
    else if (x.to?.view) go(x.to.view, x.to.view === 'detail' ? pickHit(x.to.arg) : x.to.arg);
  };
  $('#notes').replaceChildren(
    h(
      'header',
      {},
      h('h2', {}, T('Benachrichtigungen', 'Notifications')),
      h(
        'button.btn.icon',
        {
          title: T('Benachrichtigungen einstellen', 'Notification settings'),
          onclick: () => {
            closeNotes();
            go('settings', 'alerts');
          },
        },
        ico('gear')
      )
    ),
    S.notes.length
      ? h(
          'ul',
          {},
          S.notes.map(x =>
            h(
              'li',
              {},
              h(
                'button',
                { class: fresh.has(x.id) ? 'new' : '', onclick: () => follow(x) },
                ico(KIND_ICO[x.kind] || 'bell'),
                h('span', {}, h('b', {}, x.title), h('span', {}, x.text), h('small.muted', {}, ago_(x.at)))
              )
            )
          )
        )
      : h('p.muted', {}, T('Hier stehen Preisalarme, Geschenke, Neuerscheinungen und Updates.', 'Price alerts, giveaways, releases and updates appear here.')),
    S.notes.length ? h('footer', {}, h('button.link', { onclick: guard(() => loadNotes({ clear: true })) }, T('Alle löschen', 'Clear all'))) : ''
  );
}

function closeNotes(refocus) {
  if ($('#notes').hidden) return;
  $('#notes').hidden = true;
  $('#bell').setAttribute('aria-expanded', 'false');
  if (refocus) $('#bell').focus();
}

function toggleNotes() {
  if (!$('#notes').hidden) return closeNotes();
  const fresh = new Set(S.notes.filter(x => !x.read).map(x => x.id));
  $('#notes').hidden = false;
  $('#bell').setAttribute('aria-expanded', 'true');
  drawNotes(fresh);
  if (fresh.size)
    api('notices', { read: true })
      .then(l => {
        S.notes = l;
        const b = $('#bell .badge2');
        b?.remove();
      })
      .catch(() => {});
}

function notifyMenu() {
  const box = h('div.notify');
  api('notify_kinds')
    .then(on =>
      box.replaceChildren(
        ...Object.entries(KIND())
          .filter(([k]) => k !== 'keys' || P('humble').connected)
          .map(([k, [t, d]]) =>
            opt(
              t,
              d,
              segment(
                [
                  ['off', T('Aus', 'Off')],
                  ['bell', T('Glocke', 'Bell')],
                  ['win', T('Glocke und Windows', 'Bell and Windows')],
                ],
                on[k],
                v => save({ notify: { ...S.set.notify, [k]: v } })
              )
            )
          )
      )
    )
    .catch(e => box.replaceChildren(h('p.err', {}, String(e))));
  return box;
}

addEventListener('DOMContentLoaded', () => {
  $('#bell').onclick = toggleNotes;
  drawBell();
  loadNotes().catch(() => {});
  addEventListener(
    'pointerdown',
    e => {
      if (!e.target.closest('#notes,#bell')) closeNotes();
    },
    true
  );
  addEventListener('keydown', e => {
    if (e.key === 'Escape') closeNotes(true);
  });
});
