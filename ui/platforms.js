const DEALERS = {
  gamesplanet: ['Gamesplanet', '#f2a900'],
  gmg: ['Green Man Gaming', '#7ac142'],
  indiegala: ['IndieGala', '#e2482d'],
  fanatical: ['Fanatical', '#ff9800'],
  gamersgate: ['GamersGate', '#d8233b'],
  instantgaming: ['Instant Gaming', '#ff5400'],
};
const P = id => S.plats.find(p => p.id === id) || (DEALERS[id] && { id, name: DEALERS[id][0], color: DEALERS[id][1] }) || { id, name: id, color: '#888' };
const SHORT = {
  epic: 'Epic',
  xbox: 'Xbox',
  ea: 'EA',
  ubisoft: 'Ubisoft',
  amazon: 'Amazon',
  rockstar: 'Rockstar',
  humble: 'Humble',
  riot: 'Riot',
  minecraft: 'Minecraft',
  gmg: 'Green Man',
};
const LOGOS = {
  steam: ['https://store.steampowered.com/favicon.ico'],
  epic: ['https://store.epicgames.com/favicon.ico', 'https://static-assets-prod.epicgames.com/epic-store/static/favicon.ico'],
  gog: ['https://www.gog.com/apple-touch-icon.png', 'https://www.gog.com/favicon.ico'],
  xbox: ['https://www.xbox.com/favicon.ico'],
  ea: ['https://help.ea.com/favicon.ico'],
  ubisoft: ['https://www.ubisoft.com/favicon.ico', 'https://store.ubisoft.com/favicon.ico'],
  battlenet: ['https://shop.battle.net/favicon.ico', 'https://eu.shop.battle.net/favicon.ico'],
  amazon: ['https://www.amazongames.com/favicon.ico', 'https://www.amazon.com/favicon.ico'],
  playstation: ['https://store.playstation.com/favicon.ico', 'https://gmedia.playstation.com/is/image/SIEPDC/ps-logo-favicon'],
  nintendo: ['https://www.nintendo.com/favicon.ico', 'https://ec.nintendo.com/favicon.ico'],
  rockstar: ['https://www.rockstargames.com/favicon.ico', 'https://store.rockstargames.com/favicon.ico'],
  humble: ['https://www.humblebundle.com/favicon.ico'],
  indiegala: ['https://www.indiegala.com/favicon.ico'],
  riot: [
    'https://www.riotgames.com/assets/img/meta/87021767499a895b42bbe1e6a9edaf27/apple-touch-icon-precomposed-180x180.png',
    'https://www.riotgames.com/assets/img/meta/6e86ac3d497a87330d381e3ee6e193c3/favicon.ico',
  ],
  hoyoplay: ['https://hoyoplay.hoyoverse.com/favicon.ico', 'https://www.hoyoverse.com/favicon.ico'],
  wargaming: ['https://wargaming.net/favicon.ico'],
  paradox: ['https://www.paradoxinteractive.com/favicons/apple-touch-icon.png', 'https://www.paradoxinteractive.com/favicons/favicon.ico'],
  minecraft: ['https://www.minecraft.net/favicon.ico'],
  gamesplanet: ['https://de.gamesplanet.com/favicon.ico'],
  gmg: ['https://images.greenmangaming.com/static/favicon.ico'],
  fanatical: ['https://www.fanatical.com/favicon.ico'],
  gamersgate: ['https://www.gamersgate.com/favicon/apple-touch-icon.png', 'https://www.gamersgate.com/favicon/favicon.ico'],
  instantgaming: ['https://www.instant-gaming.com/apple-touch-icon.png', 'https://www.instant-gaming.com/favicon.ico'],
  itch: ['https://static.itch.io/images/itchio-square-144.png', 'https://itch.io/favicon.ico'],
};
const logos = {};

function dot(id) {
  const e = h('i.dot', { style: { '--c': P(id).color }, title: P(id).name, role: 'img', 'aria-label': P(id).name });
  e.dataset.p = id;
  const put = x => {
    x.style.backgroundImage = `url("${logos[id]}")`;
    x.classList.add('logo');
  };
  if (logos[id]) put(e);
  else if (LOGOS[id] && !(id in logos)) {
    logos[id] = null;
    const l = LOGOS[id],
      img = new Image();
    let i = 0;
    img.referrerPolicy = 'no-referrer';
    img.onload = () => {
      logos[id] = img.src;
      document.querySelectorAll(`i.dot[data-p="${id}"]`).forEach(put);
    };
    img.onerror = () => {
      if (++i < l.length) img.src = l[i];
    };
    img.src = l[0];
  }
  return e;
}
const shown = id => (DEALERS[id] ? !(S.set.dealers_off || []).includes(id) : S.plats.find(p => p.id === id)?.shown !== false);
const namesOf = (...ids) => new Intl.ListFormat(loc()).format(ids.filter(shown).map(id => SHORT[id] || P(id).name));
const known_ = id => P(id).was !== false;
const LOCAL = ['manual', 'emulator', 'disc'];
const isKey = e => !!e.extra?.key && e.platform === 'humble';
const CLIENTS = {
  steam: 'https://store.steampowered.com/about/',
  epic: 'https://store.epicgames.com/download',
  gog: 'https://www.gog.com/galaxy',
  ea: 'https://www.ea.com/ea-app',
  ubisoft: 'https://www.ubisoft.com/ubisoft-connect',
  battlenet: 'https://download.battle.net/',
  amazon: 'https://www.amazongames.com/en-us/support/prime-gaming/articles/download-and-install-the-amazon-games-app',
  itch: 'https://itch.io/app',
};

async function crawl(id) {
  if (S.busy.has(id)) return;
  S.busy.add(id);
  redraw();
  try {
    S.plats = await api('sync', { platform: id });
  } catch (e) {
    toast(P(id).name + ': ' + e, true);
    await loadState();
  } finally {
    S.busy.delete(id);
    await loadLib();
    redraw();
  }
}
const syncAll = guard(async () => {
  if (S.all) return;
  S.all = true;
  try {
    for (const id of S.plats.map(p => p.id)) await crawl(id);
    await (S.gift ? S.gift(true) : api('freebies', { fresh: true })).catch(() => {});
  } finally {
    S.all = false;
    redraw();
  }
});

async function login(p, args) {
  if (S.linking.has(p.id)) return;
  S.linking.add(p.id);
  redraw();
  try {
    S.plats = await api('login', { platform: p.id, ...args });
  } finally {
    S.linking.delete(p.id);
    redraw();
  }
  toast(T(`${p.name} ist verbunden`, X`${p.name} connected`));
  crawl(p.id);
}
const codeLogin = guard(async p => {
  if (S.linking.has(p.id)) return;
  S.linking.add(p.id);
  redraw();
  let c;
  try {
    c = await api('login_code', { platform: p.id });
  } catch (e) {
    S.linking.delete(p.id);
    redraw();
    throw e;
  }
  let open = true;
  const copy = guard(async () => {
    await navigator.clipboard.writeText(c.code);
    toast(T('Code kopiert', 'Code copied'));
  });
  const d = dialog(
    T(`${p.name} verbinden`, X`Connect ${p.name}`),
    h(
      'div',
      {},
      h(
        'p',
        {},
        T(
          'Im Browser hat sich eine Seite von Microsoft geöffnet. Gib dort diesen Code ein und melde dich an:',
          'A Microsoft page opened in your browser. Enter this code there and sign in:'
        )
      ),
      h('button.code', { type: 'button', title: T('Kopieren', 'Copy'), onclick: copy }, c.code),
      h(
        'p.muted',
        {},
        T(
          'Klick auf den Code kopiert ihn. Dieses Fenster schließt sich von selbst, sobald du fertig bist.',
          'Click the code to copy it. This window closes by itself once you are done.'
        )
      ),
      h('div.loading', {}, T('Warte auf Microsoft …', 'Waiting for Microsoft …'))
    ),
    [
      [T('Abbrechen', 'Cancel')],
      [
        T('Seite erneut öffnen', 'Open page again'),
        async () => {
          await openUrl(c.uri);
          return false;
        },
      ],
    ]
  );
  d.addEventListener('close', () => {
    open = false;
    S.linking.delete(p.id);
    setTimeout(redraw);
  });
  const end = Date.now() + c.expires * 1000;
  while (open && Date.now() < end) {
    await new Promise(r => setTimeout(r, c.interval * 1000));
    if (!open) return;
    let r;
    try {
      r = await api('login_code_poll', { platform: p.id, device: c.device });
    } catch (e) {
      d.close();
      throw e;
    }
    if (r.platforms) {
      S.plats = r.platforms;
      d.close();
      toast(T(`${p.name} ist verbunden`, X`${p.name} connected`));
      crawl(p.id);
      return;
    }
  }
  if (open) {
    d.close();
    throw T('Der Code ist abgelaufen. Bitte neu verbinden.', 'The code expired. Please connect again.');
  }
});

function connect(p) {
  if (S.sofa) toast(T('Für die Anmeldung brauchst du Tastatur und Maus', 'You need a keyboard and mouse to sign in'));
  if (p.code_login) return codeLogin(p);
  if (!p.browser_login) return guard(login)(p);
  const field = h('textarea', { rows: 4, style: { width: '100%' }, 'aria-label': T('Kopierter Text', 'Copied text') });
  const what =
    p.id === 'epic'
      ? T(
          'Danach zeigt Epic eine Seite mit etwas Text. Kopiere alles (Strg+A, Strg+C) und füge es hier ein:',
          'Epic then shows a page with some text. Copy all of it (Ctrl+A, Ctrl+C) and paste it here:'
        )
      : p.id === 'amazon'
        ? T(
            'Danach öffnet sich die Amazon-Startseite, das ist richtig so. Der Code steckt in der Adresszeile: Klick hinein, kopiere die ganze lange Adresse und füge sie hier ein.',
            'You then land on the Amazon home page, which is expected. The code is in the address bar: click it, copy the whole long address and paste it here.'
          )
        : T(
            'Danach landest du auf einer fast leeren Seite. Kopiere die ganze Adresse aus der Adresszeile und füge sie hier ein:',
            'You then land on a nearly empty page. Copy the full address from the address bar and paste it here:'
          );
  const viaBrowser = () => {
    api('login_browser', { platform: p.id }).catch(e => toast(e, true));
    dialog(
      T(`Bei ${p.name} im Browser anmelden`, X`Sign in to ${p.name} in your browser`),
      h(
        'div',
        {},
        h('p', {}, T('Melde dich in dem Browserfenster an, das sich gerade geöffnet hat.', 'Sign in using the browser window that just opened.')),
        h('p', {}, what),
        field,
        h(
          'p.muted',
          {},
          T(
            'Der Text enthält einen Einmalcode für dein Konto. Gib ihn niemandem weiter.',
            'The text contains a one-time code for your account. Do not share it.'
          )
        )
      ),
      [
        [T('Abbrechen', 'Cancel')],
        [
          T('Verbinden', 'Connect'),
          async () => {
            if (!field.value.trim()) throw T('Füge zuerst den Text ein', 'Paste the text first');
            await login(p, { text: field.value });
          },
          'pri',
        ],
      ]
    );
  };
  const epic = p.id === 'epic',
    win = [
      T('Eigenes Fenster', 'Built-in window'),
      () => {
        guard(login)(p);
      },
    ],
    web = [T('Im Browser', 'In browser'), viaBrowser];
  dialog(
    T(`${p.name} verbinden`, X`Connect ${p.name}`),
    h(
      'p',
      {},
      epic
        ? T(
            'Im Browser funktionieren alle Anmeldearten, auch Google und Apple. Mit E-Mail und Passwort geht es schneller im eigenen Fenster.',
            'Your browser supports every sign-in method, including Google and Apple. With email and password, the built-in window is quicker.'
          )
        : T(
            'Im eigenen Fenster geht nach der Anmeldung alles von selbst. Den Browser brauchst du nur, falls das nicht klappt.',
            'The built-in window does everything for you after you sign in. Use the browser only if that fails.'
          )
    ),
    [[T('Abbrechen', 'Cancel')], ...(epic ? [win, [...web, 'pri']] : [web, [...win, 'pri']])]
  );
}
const redraw = () => {
  if (onPlatforms()) {
    again();
  } else foot();
};
const PASS = { gamepass: 'PC Game Pass', eaplay: 'EA Play' };
const PASS_ON = { gamepass: 'xbox', eaplay: 'ea' },
  passes = () => Object.keys(PASS).filter(p => shown(PASS_ON[p]) || (p === 'eaplay' && shown('xbox')));
const passOf = t => {
  const k = norm(t);
  return passes()
    .filter(p => S.subs?.[p]?.has(k))
    .map(p => PASS[p]);
};
const hasPass = t => {
  const k = norm(t);
  return passes()
    .filter(p => (S.set.subs || []).includes(p) && S.subs?.[p]?.has(k))
    .map(p => PASS[p]);
};
const LIB = {};
const inLib = () => {
  if (LIB.of === S.lib) return LIB;
  Object.assign(LIB, { of: S.lib, by: new Map(), steam: new Set(), gog: new Set() });
  for (const g of S.lib) {
    LIB.by.has(g.key) ? LIB.by.get(g.key).push(g) : LIB.by.set(g.key, [g]);
    for (const e of g.entries) if (e.platform === 'gog' || (e.platform === 'steam' && !famOf(e))) LIB[e.platform].add(e.id);
  }
  return LIB;
};
const owned = title =>
  inLib()
    .by.get(norm(title))
    ?.find(g => g.entries.some(e => !e.extra?.pass));
const mine = i =>
  S.set.hide_owned !== false && !!(owned(i.title) || (i.steam && inLib().steam.has(String(i.steam))) || (i.gog && inLib().gog.has(String(i.gog))));
const onPlatforms = () =>
  ((hist[pos].view === 'settings' && hist[pos].arg === 'platforms') || hist[pos].view === 'setup') && !document.querySelector('dialog[open]');

const signedOut = p =>
  h(
    'div.muted',
    {},
    p.status.out
      ? T(
          `Spieleliste vom ${day(p.status.out)}. Zum Aktualisieren verlangt ${p.name} eine neue Anmeldung. `,
          X`Game list from ${day(p.status.out)}. ${p.name} asks you to sign in again to update it. `
        )
      : T(
          `Deine Spieleliste bleibt erhalten. Zum Aktualisieren verlangt ${p.name} eine neue Anmeldung. `,
          X`Your game list is kept. ${p.name} asks you to sign in again to update it. `
        ),
    h('button.link', { onclick: () => connect(p) }, T('Liste aktualisieren', 'Update the list'))
  );
function wishTrouble(p) {
  if (!p.status.wish_login)
    return h(
      'div.muted',
      { 'data-tip': p.status.wish_error },
      T(
        'Die Wunschliste ließ sich diesmal nicht laden. Leikora versucht es beim nächsten Abgleich wieder, deine Einträge bleiben stehen.',
        'The wishlist could not be loaded this time. Leikora tries again at the next sync, your entries stay.'
      )
    );
  if (p.id !== 'nintendo')
    return h('div.muted', {}, T(`Für deine Wunschliste verbinde ${p.name} bitte neu.`, X`Please reconnect ${p.name} to read your wishlist.`));
  return h(
    'div.muted',
    {},
    T(
      'Deine Spiele sind da. Die Wunschliste gibt Nintendo erst frei, wenn du dich einmal auf der Nintendo-Seite anmeldest. ',
      'Your games are here. Nintendo shares the wishlist only after you sign in once on the Nintendo website. '
    ),
    h(
      'button.link',
      {
        onclick: once(async () => {
          S.plats = await api('wish_login', { platform: p.id });
          await loadWish();
          again();
          toast(T('Nintendo-Wunschliste übernommen', 'Nintendo wishlist imported'));
        }),
      },
      T('Wunschliste freigeben', 'Allow the wishlist')
    )
  );
}
