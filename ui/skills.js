const SKILLS = {
  steam: { all: 1, buy: 1, run: 1, time: 1, ach: 1, wish: 1, upd: 1, shop: 1, more: ['friends'] },
  epic: { all: 1, buy: 1, run: 1, time: 1, ach: 1, wish: 1, upd: 1, shop: 1, more: ['mates'] },
  gog: { all: 1, buy: 1, run: 1, time: 1, ach: 1, wish: 1, upd: 1, shop: 1, more: ['mates', 'free'] },
  xbox: { all: 1, buy: 1, run: 1, time: 1, ach: 1, wish: 1, shop: 1, more: ['mates', 'pass'] },
  ea: { all: 1, buy: 1, run: 1, time: 1, ach: 1, more: ['names', 'play'] },
  ubisoft: { all: 1, run: 1, time: 1, more: ['mates'] },
  battlenet: { all: 1, buy: 1, run: 1, time: 'own' },
  amazon: { all: 1, run: 1, time: 'own' },
  playstation: { all: 'played', buy: 1, time: 1, ach: 1, wish: 1, shop: 1, more: ['mates'] },
  nintendo: { all: 1, buy: 1, time: 1, wish: 'site', shop: 1 },
  humble: { all: 1, buy: 1, run: 'page', time: 'own', more: ['keys'] },
  itch: { all: 'app', run: 1, time: 1 },
  indiegala: { all: 'app', run: 'client', time: 1, shop: 1 },
  riot: { all: 1, run: 1, time: 'own' },
  rockstar: { run: 'start', time: 'own' },
  hoyoplay: { run: 'start', time: 'own' },
  wargaming: { run: 'start', time: 'own' },
  paradox: { run: 'start', time: 'own' },
  minecraft: { run: 'start', time: 'own' },
};
const SKILL_ROWS = () => [
  ['all', T('Deine Sammlung', 'Your collection'), T('Nur installierte Spiele', 'Installed games only')],
  ['run', T('Starten und installieren', 'Play and install'), T('Nur auf der Konsole spielbar', 'Playable on the console only')],
  ['time', T('Spielzeiten', 'Playtime')],
  ['ach', T('Erfolge', 'Achievements')],
  ['wish', T('Wunschliste abgleichen', 'Wishlist sync')],
  ['buy', T('Käufe übernehmen', 'Import purchases')],
  ['shop', T('Angebote im Leikora-Store', 'Deals in the Leikora store')],
  ['upd', T('Wartende Updates anzeigen', 'Shows pending updates')],
];
const SKILL_NOTES = () => ({
  own: T('nur was du über Leikora startest', 'only what you start through Leikora'),
  played: T('nur bereits gespielte Titel', 'only titles you have played'),
  app: T('sobald du in der App des Anbieters angemeldet bist', 'once you are signed in to the provider’s app'),
  page: T('Installieren geht über die Webseite', 'installing goes through the website'),
  client: T('Installieren geht über den IGClient', 'installing goes through the IGClient'),
  site: T('nach einmaliger Anmeldung auf der Nintendo-Seite', 'after signing in once on the Nintendo website'),
  start: T('Installieren geht nur beim Anbieter', 'installing only works at the provider'),
});
const SKILL_MORE = () => ({
  friends: T('Freunde und gemeinsame Spiele', 'Friends and games in common'),
  mates: T('Freunde in der Freundesliste', 'Friends in the friends list'),
  names: T('Freunde in der Freundesliste, ohne Online-Status', 'Friends in the friends list, without online status'),
  free: T('DRM-freie Spiele starten ohne Galaxy', 'DRM-free games start without Galaxy'),
  pass: T('Kennt PC Game Pass', 'Knows PC Game Pass'),
  play: T('Kennt EA Play', 'Knows EA Play'),
  keys: T('Offene Keys mit Ablaufdatum', 'Unredeemed keys with expiry date'),
});

function skillCard(p) {
  const s = SKILLS[p.id],
    notes = SKILL_NOTES(),
    more = SKILL_MORE(),
    line = (on, t, note) => h('li', { class: on ? '' : 'no' }, ico(on ? 'check' : 'close'), h('span', {}, t, note && h('small', {}, note)));
  return h(
    'div.skills',
    { role: 'tooltip', id: 'skills' },
    h('b', {}, dot(p.id), p.name),
    h(
      'ul',
      {},
      SKILL_ROWS().map(([k, t, no]) => line(s[k], s[k] || !no ? t : no, notes[s[k]])),
      (s.more || []).map(k => line(1, more[k]))
    ),
    p.login && !p.connected && h('p', {}, T('Vieles davon erst nach dem Verbinden.', 'Much of this needs a connected account.'))
  );
}

let skillWait, skillPop, skillAt;
function hideSkills() {
  clearTimeout(skillWait);
  skillPop?.remove();
  skillAt?.removeAttribute('aria-describedby');
  skillPop = skillAt = null;
}
function showSkills(b, p) {
  if (skillAt === b) return;
  hideSkills();
  if (!b.isConnected) return;
  skillAt = b;
  skillPop = skillCard(p);
  document.body.append(skillPop);
  b.setAttribute('aria-describedby', 'skills');
  const r = b.getBoundingClientRect(),
    [w, t] = [skillPop.offsetWidth, skillPop.offsetHeight],
    low = r.bottom + 8;
  skillPop.style.left = Math.max(8, Math.min(innerWidth - w - 8, r.left + r.width / 2 - w / 2)) + 'px';
  skillPop.style.top = Math.max(8, low + t < innerHeight - 8 ? low : r.top - t - 8) + 'px';
}
function skillBtn(p) {
  if (!SKILLS[p.id]) return '';
  const soon = () => {
    clearTimeout(skillWait);
    skillWait = setTimeout(() => showSkills(b, p), 350);
  };
  const b = h(
    'button.skill',
    {
      type: 'button',
      'aria-label': T(`Was Leikora mit ${p.name} kann`, X`What Leikora can do with ${p.name}`),
      onpointerenter: soon,
      onpointerleave: hideSkills,
      onfocus: soon,
      onblur: hideSkills,
      onclick: () => {
        clearTimeout(skillWait);
        showSkills(b, p);
      },
    },
    ico('info')
  );
  return b;
}
addEventListener('scroll', hideSkills, true);
addEventListener('keydown', e => e.key === 'Escape' && hideSkills());
