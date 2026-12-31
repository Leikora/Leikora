const YR = { y: new Date().getFullYear() - (new Date().getMonth() === 0 ? 1 : 0), f: 'post' };
const YSHAPE = {
  post: {
    W: 1080,
    H: 1350,
    y: 0,
    big: [70, 340, 400, 600],
    list: [510, 340, 153, 94, 390],
    cell: (i, n) => [70 + (i * 940) / n, 1170, 940 / n],
    foot: [1010, 1296],
  },
  story: {
    W: 1080,
    H: 1920,
    y: 250,
    big: [70, 340, 400, 600],
    list: [510, 340, 153, 94, 390],
    cell: (i, n) => [70 + (i * 940) / n, 1170, 940 / n],
    foot: [1010, 1296],
  },
  wide: {
    W: 1920,
    H: 1080,
    y: 0,
    big: [800, 120, 460, 690],
    list: [1300, 120, 178, 110, 440],
    cell: i => [70 + (i % 2) * 340, 520 + (i >> 1) * 190, 330],
    foot: [1850, 1026],
  },
};

const inYear = (t, y) => !!t && new Date(t * 1000).getFullYear() === y;

function hoursIn(d, y) {
  const steam = S.replay?.years[y]?.g || [],
    byId = new Map(d.l.flatMap(g => g.entries.filter(e => e.platform === 'steam').map(e => [e.id, g]))),
    known = new Map(),
    months = new Map(),
    log = d.log.filter(x => inYear(x[2], y));
  const add = (m, k, v) => m.set(k, (m.get(k) || 0) + v);
  const part = (g, p, m, v, src) => {
    const k = g.key + '|' + p + '|' + m,
      e = months.get(k) || { g, p, log: 0, steam: 0 };
    e[src] += v;
    months.set(k, e);
  };
  for (const [id, m, secs] of steam) {
    const title = S.replay.names[id],
      g = byId.get(id) || d.by.get(norm(title || '')) || (title && { key: norm(title), title, minutes: 0, entries: [{ platform: 'steam', id }], gone: true });
    if (g) part(g, 'steam', m, secs / 60, 'steam');
  }
  for (const [key, p, at, min] of log) if (d.by.has(key)) part(d.by.get(key), p, new Date(at * 1000).getMonth() + 1, min, 'log');
  const per = new Map(),
    games = new Map(d.l.map(g => [g.key, g]));
  for (const e of months.values()) {
    if (!games.has(e.g.key)) games.set(e.g.key, e.g);
    add(per, e.g.key + '|' + e.p, Math.max(e.log, e.steam));
  }
  for (const g of d.l)
    for (const e of g.entries)
      if (e.playtime_min > 0 && inYear(e.extra?.first, y) && inYear(e.last_played, y))
        per.set(g.key + '|' + e.platform, Math.max(per.get(g.key + '|' + e.platform) || 0, e.playtime_min));
  for (const [k, m] of per) add(known, k.slice(0, k.lastIndexOf('|')), m);
  return { known, games, log };
}

function yearOf(d, y) {
  const { known, games, log } = hoursIn(d, y),
    touched = [...games.values()].filter(g => inYear(g.last, y) || known.has(g.key)),
    ranked = touched
      .map(g => ({ g, m: known.get(g.key) || 0 }))
      .filter(x => x.m >= 1)
      .sort((a, b) => b.m - a.m),
    whole = d.from <= new Date(y, 0, 2) / 1000,
    days = new Map([...d.days].filter(([k]) => k.startsWith(y)));
  let long = null;
  for (const x of log) if (x[4] && x[4] !== 3 && (!long || x[3] > long[3])) long = x;
  return {
    y,
    min: [...known.values()].reduce((a, m) => a + m, 0),
    touched,
    ranked: ranked.length > 0,
    top: (ranked.length ? ranked : touched.sort((a, b) => b.last - a.last).map(g => ({ g }))).slice(0, 5),
    blank: touched.filter(g => g.minutes > 0 && !known.has(g.key)),
    days: whole ? days.size : 0,
    streak: Math.max(streaks(days).best, S.replay?.years[y]?.streak || 0),
    long: whole ? long : null,
    tag: topTags(touched, g => (ranked.length ? known.get(g.key) || 0 : 1))[0],
    done: d.l.filter(g => g.status === 'done' && inYear(g.done_at, y)),
    fresh: d.l.filter(g => inYear(S.added.get(g.key), y)),
    paid: ordersIn(S.set.currency).filter(o => o.amount > 0 && inYear(o.at, y)),
  };
}

function yearNote(r) {
  const n = r.blank.length,
    from = [...new Set(r.blank.flatMap(g => g.entries.filter(e => e.playtime_min > 0).map(e => P(e.platform).name)))].join(', '),
    p = t => h('p.muted', {}, t);
  return [
    r.paid.length ? unpriced() : '',
    S.replay.failed || S.replay.miss?.includes(r.y)
      ? p(
          T(
            'Steam liefert die Stunden je Jahr gerade nicht. Versuch es später noch einmal.',
            'Steam does not provide the hours per year right now. Try again later.'
          )
        )
      : '',
    n
      ? p(
          T(
            `Ohne bekannte Stunden in diesem Jahr: ${games_(n)} (${from}). Als angefasst zählen sie mit.`,
            X`No known hours for this year: ${games_(n)} (${from}). They still count as touched.`
          )
        )
      : '',
    !r.ranked && r.touched.length
      ? p(T('Das Bild zeigt deshalb die zuletzt gespielten Spiele ohne Stunden.', 'The picture therefore shows the games you played last, without hours.'))
      : '',
  ];
}

function pYear(box, d) {
  if (!S.replay) {
    box.append(h('div.loading', {}, T('Lade deine Spielejahre …', 'Loading your gaming years …')));
    return api('replay')
      .catch(() => ({ years: {}, names: {}, failed: P('steam').connected }))
      .then(r => {
        S.replay = r;
        if (hist[pos].view === 'profile' && hist[pos].arg === 'year') again();
      });
  }
  const years = [
    ...new Set([
      new Date().getFullYear(),
      ...d.played.filter(g => g.last).map(g => new Date(g.last * 1000).getFullYear()),
      ...[...d.days.keys()].map(k => +k.slice(0, 4)),
      ...Object.keys(S.replay.years).map(Number),
    ]),
  ]
    .sort((a, b) => b - a)
    .slice(0, 8);
  if (!years.includes(YR.y)) YR.y = years[0];
  const r = yearOf(d, YR.y),
    can = h('canvas', {
      width: YSHAPE[YR.f].W,
      height: YSHAPE[YR.f].H,
      role: 'img',
      'aria-label': T(`Rückblick ${r.y} als Bild`, X`${r.y} in review as an image`),
    });
  const png = () => can.toDataURL('image/png').split(',')[1],
    bs = [
      h(
        'button.btn.pri',
        {
          disabled: true,
          onclick: guard(async () => {
            await api('save_image', {
              name: T(`Rückblick ${r.y}`, X`Review ${r.y}`) + { post: '', story: ' Story', wide: ' Discord' }[YR.f],
              png: png(),
              show: true,
            });
            toast(T('Gespeichert unter Bilder, Leikora', 'Saved to Pictures, Leikora'));
          }),
        },
        T('Bild speichern', 'Save image')
      ),
      h(
        'button.btn',
        {
          disabled: true,
          onclick: guard(async () => {
            const b = await new Promise(f => can.toBlob(f));
            await navigator.clipboard.write([new ClipboardItem({ 'image/png': b })]);
            toast(T('Bild kopiert', 'Image copied'));
          }),
        },
        T('Bild kopieren', 'Copy image')
      ),
    ];
  const li = (n, t) => h('div.say', {}, h('b', {}, n), h('span', {}, t));
  box.append(
    h(
      'div.sect',
      {},
      h('h2', {}, T(`Dein Spielejahr ${r.y}`, X`Your gaming year ${r.y}`)),
      years.length > 1
        ? h(
            'select',
            {
              'aria-label': T('Jahr', 'Year'),
              onchange: e => {
                YR.y = +e.target.value;
                again();
              },
            },
            years.map(y => h('option', { value: y, selected: y === YR.y }, y))
          )
        : ''
    ),
    h(
      'div.yr',
      {},
      h(
        'div',
        {},
        r.min >= 1 ? li(hours(Math.round(r.min)), T('gespielt', 'played')) : '',
        li(num(r.touched.length), label(r.touched.length, 'Spiel angefasst', 'Spiele angefasst', 'game touched', 'games touched')),
        r.done.length ? li(num(r.done.length), T('durchgespielt', 'finished')) : '',
        r.fresh.length ? li(num(r.fresh.length), T('neu dazugekommen', 'added')) : '',
        r.days ? li(num(r.days), label(r.days, 'Tag mit Spielzeit', 'Tage mit Spielzeit', 'day with playtime', 'days with playtime')) : '',
        r.streak > 1 ? li(num(r.streak), label(r.streak, 'Tag am Stück', 'Tage am Stück', 'day in a row', 'days in a row')) : '',
        r.long ? li(hours(r.long[3]), [T('längste Sitzung', 'longest session'), d.by.get(r.long[0])?.title].filter(Boolean).join(', ')) : '',
        r.tag ? li(r.tag.t, T('dein Genre des Jahres', 'your genre of the year')) : '',
        r.paid.length
          ? li(
              amount(
                r.paid.reduce((a, o) => a + o.amount, 0),
                S.set.currency || 'EUR'
              ),
              T('ausgegeben', 'spent')
            )
          : '',
        yearNote(r)
      ),
      h(
        'div.shot',
        {},
        segment(
          [
            ['post', T('Beitrag', 'Post')],
            ['story', T('Story', 'Story')],
            ['wide', T('Discord', 'Discord')],
          ],
          YR.f,
          v => {
            YR.f = v;
            again();
          }
        ),
        can,
        h('div.acts2', {}, bs)
      )
    )
  );
  loadDiary()
    .then(a => {
      const l = a
        .filter(x => x.text && d.by.has(x.key) && new Date(x.at * 1000).getFullYear() === r.y)
        .sort((a, b) => b.mood - a.mood)
        .slice(0, 4);
      if (l.length)
        box.append(
          sect(
            T('Aus deinem Tagebuch', 'From your diary'),
            h(
              'div.entries',
              {},
              l.map(x => diaryRow(x, d.by.get(x.key), () => again(), true))
            )
          )
        );
    })
    .catch(() => {});
  if (!r.touched.length) return;
  drawYear(can, r)
    .then(() => bs.forEach(b => (b.disabled = false)))
    .catch(e => toast(e, true));
}
const imgCache = {};

async function pixel(urls) {
  for (const u of urls.map(safeImg).filter(Boolean).slice(0, 5)) {
    if (imgCache[u]) return imgCache[u];
    try {
      const src = u.startsWith('data:') ? u : await api('image_data', { url: u }),
        i = new Image();
      i.src = src;
      await i.decode();
      return (imgCache[u] = i);
    } catch {}
  }
  return null;
}

async function drawYear(can, r) {
  const x = can.getContext('2d'),
    css = getComputedStyle(document.documentElement),
    v = n => css.getPropertyValue('--' + n).trim(),
    L = YSHAPE[YR.f],
    { W, H } = L,
    txt = 'Onest, sans-serif';
  await Promise.all([document.fonts.load('700 90px Onest'), document.fonts.load('500 30px Onest')]);
  const cover = (i, a, b, w, hh, rad) => {
    x.save();
    x.beginPath();
    x.roundRect(a, b, w, hh, rad);
    x.clip();
    if (i) {
      const s = Math.max(w / i.width, hh / i.height);
      x.drawImage(i, a + (w - i.width * s) / 2, b + (hh - i.height * s) / 2, i.width * s, i.height * s);
    } else {
      x.fillStyle = v('raised');
      x.fillRect(a, b, w, hh);
    }
    x.restore();
  };
  const fit = (t, max, size, w, f) => {
    do {
      x.font = `${w} ${size}px ${f}`;
    } while (x.measureText(t).width > max && (size -= 2) > 20);
    let s = t;
    while (s.length > 3 && x.measureText(s === t ? s : s + '…').width > max) s = s.slice(0, -1);
    return s === t ? s : s.trimEnd() + '…';
  };
  const arts = await Promise.all(
      r.top.map(t => {
        const [tall] = boxOf(t.g);
        return pixel([tall, ...covers(t.g)]);
      })
    ),
    hero = r.top[0] && (await pixel([...heroes(r.top[0].g), ...covers(r.top[0].g)]));
  x.fillStyle = v('bg');
  x.fillRect(0, 0, W, H);
  if (hero) {
    x.save();
    x.filter = 'blur(60px) saturate(1.5)';
    x.globalAlpha = 0.75;
    const s = Math.max(W / hero.width, (H * 0.67) / hero.height) * 1.2;
    x.drawImage(hero, (W - hero.width * s) / 2, -80, hero.width * s, hero.height * s);
    x.restore();
    const g = x.createLinearGradient(0, 0, 0, H);
    g.addColorStop(0, v('bg') + '55');
    g.addColorStop(0.62, v('bg'));
    x.fillStyle = g;
    x.fillRect(0, 0, W, H);
  }
  x.textBaseline = 'alphabetic';
  x.translate(0, L.y);
  x.fillStyle = v('text');
  x.font = `600 34px ${txt}`;
  x.fillText(S.set.profile_name || S.me?.name || T('Mein Spielejahr', 'My gaming year'), 70, 108);
  x.font = `760 210px ${txt}`;
  x.fillText(r.y, 58, 288);
  const [bx, by, bw, bh] = L.big,
    [lx, ly, step, cw, room] = L.list;
  cover(arts[0], bx, by, bw, bh, 26);
  r.top.slice(1).forEach((t, i) => {
    const y = ly + i * step;
    cover(arts[i + 1], lx, y, cw, cw * 1.5, 14);
    x.fillStyle = v('text');
    x.fillText(fit(t.g.title, room, 34, 640, txt), lx + cw + 26, y + 64);
    x.fillStyle = v('muted');
    x.font = `500 28px ${txt}`;
    if (t.m) x.fillText(hours(Math.round(t.m)), lx + cw + 26, y + 104);
  });
  if (r.top[0]) {
    x.fillStyle = v('text');
    x.fillText(fit(r.top[0].g.title, bw, 40, 680, txt), bx, by + bh + 56);
    x.fillStyle = v('muted');
    x.font = `500 28px ${txt}`;
    if (r.top[0].m) x.fillText(hours(Math.round(r.top[0].m)), bx, by + bh + 96);
  }
  const cells = [
    [r.min >= 60 ? hours(Math.round(r.min)) : null, T('gespielt', 'played')],
    [num(r.touched.length), T('Spiele', 'games')],
    [r.done.length ? num(r.done.length) : null, T('durchgespielt', 'finished')],
    [r.fresh.length ? num(r.fresh.length) : null, T('neu', 'new')],
    [r.streak > 1 ? num(r.streak) : null, label(r.streak, 'Tag am Stück', 'Tage am Stück', 'day in a row', 'days in a row')],
    [r.tag?.t || null, T('Lieblingsgenre', 'top genre')],
  ]
    .filter(c => c[0])
    .slice(0, 4);
  cells.forEach(([n, t], i) => {
    const [a, b, w] = L.cell(i, cells.length);
    x.fillStyle = v('accent');
    x.fillText(fit(n, w - 24, 62, 720, txt), a, b);
    x.fillStyle = v('muted');
    x.font = `500 27px ${txt}`;
    x.fillText(t, a, b + 42);
  });
  x.fillStyle = v('muted');
  x.font = `500 24px ${txt}`;
  x.textAlign = 'right';
  x.fillText('Leikora', ...L.foot);
  x.textAlign = 'left';
}
