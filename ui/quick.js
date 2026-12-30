'use strict';

const TAURI = window.__TAURI__;
const api = async (method, args = {}) => {
  if (TAURI) return TAURI.core.invoke('api', { method, args });
  const j = await (await fetch('/api', { method: 'POST', body: JSON.stringify({ method, args }) })).json();
  if (j.err) throw j.err;
  return j.ok;
};
const $ = s => document.querySelector(s),
  el = (t, c, x) => {
    const e = document.createElement(t);
    if (c) e.className = c;
    if (x) e.textContent = x;
    return e;
  };
const input = $('input'),
  box = $('#hits'),
  plain = s =>
    s
      .toLowerCase()
      .normalize('NFD')
      .replace(/[\u0300-\u036f]/g, '')
      .replace(/[^\p{L}\p{N}]+/gu, ' ')
      .trim();
let lib = [],
  hits = [],
  at = 0,
  lang = 'de',
  say = null,
  busy = false;
const T = (d, e, x) => (lang === 'de' ? d : (say?.[e] || e).replace('{0}', x));
const best = g => g.entries.find(e => e.installed) || g.entries.find(e => !e.console);
const hide = () => TAURI && TAURI.core.invoke('quick_hide');

function score(g, q) {
  if (!q) return g.last ? 1 + g.last / 1e11 : 0;
  const t = plain(g.title),
    w = t.split(' ');
  let s = t.startsWith(q)
    ? 5
    : w.some(x => x.startsWith(q))
      ? 4
      : w
            .map(x => x[0])
            .join('')
            .startsWith(q.replace(/ /g, '')) && q.length > 1
        ? 3.5
        : t.includes(q)
          ? 3
          : q.split(' ').every(p => t.includes(p))
            ? 2
            : 0;
  return s && s + (best(g).installed ? 1.2 : 0) + (g.last ? g.last / 1e10 : 0) + (g.favorite ? 0.1 : 0);
}
function draw() {
  const q = plain(input.value);
  hits = lib
    .map(g => [g, score(g, q)])
    .filter(x => x[1])
    .sort((a, b) => b[1] - a[1])
    .slice(0, 6)
    .map(x => x[0]);
  at = Math.min(at, Math.max(0, hits.length - 1));
  box.replaceChildren(
    ...(hits.length
      ? hits.map((g, i) => {
          const b = el('button', i === at ? 'on' : ''),
            u = [g.cover, ...(g.auto || []), ...g.entries.map(e => e.cover)].find(x => /^https:/.test(x || '')),
            e = best(g);
          b.setAttribute('role', 'option');
          b.setAttribute('aria-selected', String(i === at));
          if (u) {
            const p = el('img');
            p.src = (TAURI ? 'http://bild.localhost/netz?u=' : '/netz?u=') + encodeURIComponent(u);
            p.alt = '';
            p.onload = () => fine(p);
            p.onerror = () => p.replaceWith(el('i'));
            b.append(p);
          } else b.append(el('i'));
          b.append(
            el('b', '', g.title),
            el(
              'span',
              'muted',
              i === at
                ? e.installed
                  ? T('Eingabetaste startet', 'Enter to play')
                  : T('Eingabetaste installiert', 'Enter to install')
                : e.installed
                  ? ''
                  : T('Nicht installiert', 'Not installed')
            )
          );
          b.onmousemove = () => {
            if (at !== i) {
              at = i;
              draw();
            }
          };
          b.onclick = () => {
            at = i;
            run();
          };
          return b;
        })
      : [el('p', 'muted', q ? T('Kein Spiel gefunden', 'No game found') : T('Tippe einen Titel', 'Type a title'))])
  );
}
async function run() {
  const g = hits[at];
  if (!g || busy) return;
  busy = true;
  const e = best(g);
  hide();
  try {
    const r = await api('action', { platform: e.platform, id: e.id, action: e.installed ? 'play' : 'install' });
    if (r?.missing_client) throw T(`${r.name} ist nicht installiert`, '{0} is not installed', r.name);
  } catch (x) {
    if (TAURI) await TAURI.core.invoke('quick_show');
    box.replaceChildren(el('p', 'err', String(x)));
  } finally {
    busy = false;
  }
}
async function opened() {
  input.value = '';
  at = 0;
  input.focus();
  const s = await api('state');
  if (lang !== s.settings.lang) [lang, say] = [s.settings.lang, await api('words')];
  document.documentElement.lang = lang;
  document.documentElement.dir = ['ar', 'he'].includes(lang) ? 'rtl' : 'ltr';
  const v = s.settings.look || {};
  for (const [k, x] of Object.entries(v)) document.documentElement.style.setProperty(k, x);
  input.placeholder = T('Welches Spiel?', 'Which game?');
  lib = (await api('library')).filter(g => !g.hidden && best(g));
  draw();
}
input.oninput = () => {
  at = 0;
  draw();
};
addEventListener('keydown', e => {
  if (e.key === 'Escape') hide();
  else if (e.key === 'Enter') run();
  else if (e.key === 'ArrowDown') {
    at = Math.min(at + 1, hits.length - 1);
    draw();
  } else if (e.key === 'ArrowUp') {
    at = Math.max(at - 1, 0);
    draw();
  } else return;
  e.preventDefault();
});
opened();
