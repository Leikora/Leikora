const TALK = { list: [], bar: null };
const keyOf = t => {
  const s = t.trim();
  if (s.length < 2 || !/\p{L}/u.test(s)) return null;
  if (!S.words) return { k: s, t: s };
  const esc = x => x.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'),
    all = Object.entries(S.words).flatMap(([k, v]) => (typeof v === 'string' ? [[k, v]] : Object.values(v).map(x => [k.replace('|', ' / '), x])));
  const hit =
    all.find(([, v]) => v.trim() === s) ||
    all.find(
      ([, v]) =>
        /\{\d\}/.test(v) &&
        v.replace(/\{\d\}/g, '').trim().length > 2 &&
        new RegExp(
          '^' +
            v
              .trim()
              .split(/\{\d\}/)
              .map(esc)
              .join('.+') +
            '$',
          'su'
        ).test(s)
    );
  return hit && { k: hit[0], t: hit[1] };
};
const textsAt = e => {
  const out = [],
    box = e.closest('button,label,option,select,h1,h2,h3,p,li,span,small,b,div') || e;
  const w = document.createTreeWalker(e.childNodes.length ? e : box, NodeFilter.SHOW_TEXT);
  while (w.nextNode() && out.length < 12) out.push(w.currentNode.data);
  for (const x of [e, box]) for (const a of ['title', 'placeholder', 'aria-label']) if (x.getAttribute?.(a)) out.push(x.getAttribute(a));
  const seen = new Map();
  for (const t of out) {
    const k = keyOf(t);
    if (k && !seen.has(k.k)) seen.set(k.k, k);
  }
  return [...seen.values()].slice(0, 6);
};
function talkBar() {
  const n = TALK.list.length;
  TALK.bar.replaceChildren(
    h(
      'span',
      {},
      n
        ? N(n, 'Vorschlag gemerkt', 'Vorschläge gemerkt', 'suggestion saved', 'suggestions saved')
        : T('Klick auf einen Text, der besser klingen könnte.', 'Click a text that could sound better.')
    ),
    n ? h('button.btn.pri', { onclick: once(sendTalk) }, T('Auf GitHub einreichen', 'Submit on GitHub')) : '',
    h('button.btn', { onclick: endTalk }, T('Beenden', 'Quit'))
  );
}
function startTalk() {
  if (TALK.bar) return;
  TALK.bar = h('div.talkbar', { role: 'status' });
  document.body.append(TALK.bar);
  document.body.classList.add('talking');
  addEventListener('click', pickTalk, true);
  talkBar();
}
function endTalk() {
  removeEventListener('click', pickTalk, true);
  document.body.classList.remove('talking');
  TALK.bar?.remove();
  TALK.bar = null;
}
function pickTalk(e) {
  if (e.target.closest('.talkbar,dialog,#nav,#toasts') || !e.isTrusted) return;
  e.preventDefault();
  e.stopPropagation();
  const l = textsAt(e.target);
  if (!l.length) return toast(T('Diesen Text liefert der Shop, nicht Leikora.', 'This text comes from the shop, not from Leikora.'));
  const f = h('div', {}),
    fields = l.map(x => {
      const old = TALK.list.find(y => y.k === x.k),
        i = h('textarea', { rows: 2, value: old?.v || x.t, 'aria-label': T('Dein Vorschlag', 'Your suggestion') });
      f.append(h('div.talkone', {}, x.k !== x.t ? h('small.muted', {}, 'English: ' + x.k) : '', h('div', {}, x.t), i));
      return [x, i];
    });
  f.append(
    h(
      'p.muted',
      {},
      T(
        'Platzhalter wie {0} müssen erhalten bleiben. Dort setzt Leikora Namen oder Zahlen ein.',
        'Placeholders like {0} have to stay. Leikora puts names or numbers there.'
      )
    )
  );
  dialog(T('Übersetzung verbessern', 'Improve the translation'), f, [
    [T('Abbrechen', 'Cancel')],
    [
      T('Merken', 'Save'),
      () => {
        for (const [x, i] of fields) {
          const v = i.value.trim(),
            holes = t => (t.match(/\{\d\}/g) || []).sort().join();
          if (v && v !== x.t && holes(v) !== holes(x.t)) throw T('Ein Platzhalter fehlt', 'A placeholder is missing');
          TALK.list = TALK.list.filter(y => y.k !== x.k);
          if (v && v !== x.t) TALK.list.push({ ...x, v });
        }
        talkBar();
      },
      'pri',
    ],
  ]);
}
async function sendTalk() {
  const l = TALK.list,
    q = t => t.replace(/\s+/g, ' ').replace(/`/g, "'"),
    body = [
      `Language: ${LANG()} (${LANGS[LANG()]})`,
      `Version: ${S.st.version}`,
      '',
      ...l.flatMap(x => [`- English: \`${q(x.k)}\``, `  Now: \`${q(x.t)}\``, `  Better: \`${q(x.v)}\``]),
    ].join('\n');
  let url = `https://github.com/Leikora/Leikora/issues/new?labels=translation&title=${encodeURIComponent(`Translation (${LANG()}): ${l.length}`)}&body=`;
  if ((url + encodeURIComponent(body)).length > 7000) {
    await navigator.clipboard.writeText(body);
    toast(T('Deine Vorschläge sind kopiert. Füge sie auf GitHub mit Strg+V ein.', 'Your suggestions are copied. Paste them on GitHub with Ctrl+V.'));
  } else url += encodeURIComponent(body);
  await openUrl(url);
  TALK.list = [];
  endTalk();
}
