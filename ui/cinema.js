const KINO = { seen: new Set() };
const needHls = () =>
  (needHls.p ||= new Promise((ok, no) => {
    const s = h('script', { src: 'vendor/hls.js' });
    s.onload = ok;
    s.onerror = () => {
      needHls.p = null;
      no(T('Der Trailer lässt sich nicht abspielen', 'The trailer cannot be played'));
    };
    document.head.append(s);
  }));

async function film(v, m) {
  v.hls?.destroy();
  v.hls = null;
  if (m.hls) await needHls().catch(() => {});
  if (v.gone) return;
  if (m.hls && window.Hls?.isSupported()) {
    const x = (v.hls = new Hls({ capLevelToPlayerSize: true }));
    x.loadSource(m.hls);
    x.attachMedia(v);
    x.on(Hls.Events.ERROR, (_, e) => {
      if (!e.fatal) return;
      x.destroy();
      if (v.hls === x) v.hls = null;
      if (m.mp4 && v.src !== m.mp4) v.src = m.mp4;
      else v.dispatchEvent(new Event('failed'));
    });
  } else if (m.mp4) v.src = m.mp4;
  else v.dispatchEvent(new Event('failed'));
}

async function reel() {
  const you = tasteOf(),
    free = l => (l || []).filter(i => !mine(i) && !KINO.seen.has(norm(i.title))),
    [cal, gems] = await Promise.all([api('calendar').catch(() => []), shown('steam') ? api('gems').catch(() => []) : []]),
    soon = free(cal)
      .filter(i => i.steam)
      .slice(0, 80),
    tags = soon.length ? await api('store_tags', { ids: soon.map(i => i.steam) }).catch(() => ({})) : {};
  for (const i of soon) i.t = tags[i.steam] || [];
  const best = l => (you ? rankFor(you, l) : l).slice(0, 40).sort(() => Math.random() - 0.5);
  return joined(weave([best(soon.map(i => ({ ...i, soon: true }))), best(free(gems).map(i => ({ ...i, p: 'steam' })))]));
}

function sound(v, calm) {
  const at = { vol: 50, off: false, ...S.set.cinema };
  let blocked = false,
    later;
  const pic = h('button.btn.icon', { onclick: () => set({ off: !at.off }) }),
    knob = h('input', {
      type: 'range',
      min: 0,
      max: 100,
      step: 5,
      'aria-label': T('Lautstärke', 'Volume'),
      oninput: () => set({ vol: +knob.value, off: false }),
      onpointerup: () => knob.blur(),
    }),
    show = h('output', {});
  const apply = () => {
    const off = at.off || !at.vol,
      t = off ? T('Ton einschalten', 'Turn sound on') : T('Ton ausschalten', 'Turn sound off');
    v.volume = at.vol / 100;
    v.muted = off || blocked;
    knob.value = at.vol;
    show.textContent = off ? T('Stumm', 'Muted') : (at.vol / 100).toLocaleString(loc(), { style: 'percent' });
    pic.replaceChildren(ico(off ? 'mute' : 'sound'));
    pic.title = t;
    pic.setAttribute('aria-label', t);
  };
  const set = x => {
    if (x.off === false && !at.vol && x.vol == null) x.vol = 50;
    Object.assign(at, x);
    blocked = false;
    S.set.cinema = { ...at };
    apply();
    calm();
    clearTimeout(later);
    later = setTimeout(() => save({ cinema: { ...at } }), 400);
  };
  apply();
  return {
    el: h('div.kvol', { role: 'group', 'aria-label': T('Lautstärke', 'Volume') }, pic, knob, show),
    turn: d => set({ vol: Math.min(100, Math.max(0, at.vol + d)), off: false }),
    toggle: () => set({ off: !at.off }),
    play: () =>
      v.play().catch(e => {
        if (e.name !== 'NotAllowedError' || v.muted) return;
        blocked = true;
        apply();
        v.play().catch(() => {});
      }),
    wake: () => {
      if (!blocked) return;
      blocked = false;
      apply();
    },
  };
}

function cinema(main) {
  const v = h('video', { autoplay: true, playsInline: true }),
    info = h('div.kinfo'),
    bar = h('div.kbar'),
    box = h('div.kino', {}, v, info, bar);
  main.replaceChildren(box);
  info.append(h('p.loading', { role: 'status' }, T('Stelle Trailer für dich zusammen …', 'Putting trailers together for you …')));
  let l = [],
    n = -1,
    cur = null,
    turn = 0,
    alive = true,
    still;
  stop.push(() => {
    alive = false;
    v.gone = true;
    v.hls?.destroy();
    v.removeAttribute('src');
    clearTimeout(still);
    PAD.own = null;
    removeEventListener('keydown', keys, true);
    ['pointerdown', 'keydown'].forEach(t => removeEventListener(t, vol.wake, true));
  });
  const calm = () => {
    box.classList.remove('calm');
    clearTimeout(still);
    still = setTimeout(() => box.classList.add('calm'), 6000);
  };
  const vol = sound(v, calm);
  ['pointerdown', 'keydown'].forEach(t => addEventListener(t, vol.wake, true));
  const wish = once(async () => {
    if (!cur) return;
    const w = wishOf(cur);
    if (w) await dropWish([w.key], draw);
    else {
      await addWish(pickHit(cur), draw);
      toast(T(`${cur.title} steht auf der Wunschliste`, X`${cur.title} is on your wishlist`));
    }
  });
  const btn = (i, t, f, c) => h('button.btn', { class: c || '', onclick: f }, i && ico(i), t);
  const draw = () => {
    if (!cur || !alive) return;
    info.replaceChildren(
      h('h1.title', { style: sized(cur.title) }, cur.title),
      cur.fits?.length ? h('span.own', {}, T('Passt zu dir: ', 'Your taste: ') + cur.fits.join(', ')) : '',
      cur.about ? h('p', {}, cur.about) : '',
      cur.soon
        ? h('b', {}, T('Erscheint: ', 'Coming: ') + inQuarter({ ...cur, date: cur.at || cur.date, prec: cur.prec || 'day' }))
        : h('span.price', {}, price(cur))
    );
    bar.replaceChildren(
      btn(
        wishOf(cur) ? 'check' : 'star',
        wishOf(cur) ? T('Gemerkt', 'Wishlisted') : T('Auf die Wunschliste', 'Add to wishlist'),
        wish,
        wishOf(cur) ? 'has' : 'pri'
      ),
      btn('fwd', T('Nächster', 'Next'), () => next(1)),
      btn('info', T('Zum Spiel', 'Game page'), () => go('detail', pickHit(cur))),
      btn('back', T('Kino verlassen', 'Leave the cinema'), () => step(-1)),
      vol.el
    );
    calm();
  };
  const next = async d => {
    const me = ++turn;
    v.pause();
    for (n += d; alive && me === turn; n += d < 0 ? -1 : 1) {
      if (n < 0) return ((n = -1), next(1));
      const i = l[n];
      if (!i) {
        cur = null;
        info.replaceChildren(h('p', {}, T('Das war alles für heute.', 'That is all for today.')));
        bar.replaceChildren(btn('back', T('Kino verlassen', 'Leave the cinema'), () => step(-1), 'pri'));
        return;
      }
      const s = await api('store_detail', pickHit(i)).catch(() => null);
      if (!alive || me !== turn) return;
      const m = s?.videos?.find(x => x.hls || x.mp4);
      if (!m) continue;
      cur = i;
      i.about = decode(s.short || '').slice(0, 220);
      KINO.seen.add(norm(i.title));
      v.poster = local(safeImg(m.thumb)) || '';
      draw();
      await film(v, m);
      vol.play();
      return;
    }
  };
  v.addEventListener('ended', () => next(1));
  v.addEventListener('failed', () => next(1));
  v.addEventListener('error', () => v.src && next(1));
  v.onclick = () => (v.paused ? v.play() : v.pause());
  box.onmousemove = calm;
  const pause = () => (v.paused ? v.play() : v.pause());
  const keys = e => {
    if (document.querySelector('dialog[open]') || S.sofa) return;
    const f = {
      ArrowRight: () => next(1),
      ArrowLeft: () => next(-1),
      ArrowUp: () => vol.turn(5),
      ArrowDown: () => vol.turn(-5),
      m: vol.toggle,
      ' ': pause,
      w: wish,
      Escape: () => step(-1),
    }[e.key];
    if (!f || (e.key.startsWith('Arrow') && e.target.matches?.('input')) || (e.key === ' ' && e.target.matches?.('button'))) return;
    e.preventDefault();
    f(e.key === 'w' ? { currentTarget: bar } : e);
  };
  addEventListener('keydown', keys, true);
  PAD.own = {
    live: () => scopeOf() === $('#main'),
    r: () => next(1),
    l: () => next(-1),
    u: () => vol.turn(5),
    d: () => vol.turn(-5),
    a: () => wish({ currentTarget: bar }),
    x: () => cur && go('detail', pickHit(cur)),
    y: pause,
    hints: () => [
      ['a', T('Merken', 'Wishlist')],
      ['x', T('Details', 'Details')],
      ['y', T('Pause', 'Pause')],
      ['u d', T('Lautstärke', 'Volume')],
      ['b', T('Zurück', 'Back')],
    ],
  };
  hints();
  reel()
    .then(r => {
      if (!alive) return;
      l = r;
      next(1);
    })
    .catch(e => info.replaceChildren(h('p.err', {}, String(e))));
}
