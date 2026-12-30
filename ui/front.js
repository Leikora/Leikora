const SALE = { sale: true, sort: 'pop' };
const FRONT = { at: 0, sig: '', open: new Map() };
const REST = 1800;
const frontSig = () => JSON.stringify([catalog(), S.set.lang, S.set.country, S.set.currency]);
const held = () => {
  const sig = frontSig();
  if (FRONT.of !== sig) [FRONT.of, FRONT.held] = [sig, new Map()];
  return FRONT.held;
};
const older = (method, args = {}) => {
  const k = JSON.stringify([method, args]),
    m = held();
  if (m.has(k)) return Promise.resolve(m.get(k));
  return api(method, { ...args, kept: true }).then(
    v => {
      if (v && !m.has(k)) m.set(k, v);
      return v;
    },
    () => null
  );
};
const newest = (method, args = {}) => {
  const k = JSON.stringify([method, args]),
    m = held();
  if (!FRONT.open.has(k))
    FRONT.open.set(
      k,
      api(method, args)
        .then(v => {
          m.set(k, v);
          return v;
        })
        .finally(() => FRONT.open.delete(k))
    );
  return FRONT.open.get(k);
};
const frontRest = (age = REST) => FRONT.sig === frontSig() && now() - FRONT.at < age;

function frontData(ask) {
  const shops = catalog(),
    steam = shown('steam'),
    others = shops.filter(s => s !== 'steam' && s !== 'playstation' && !DEALERS[s]),
    pc = others.filter(s => ['gog', 'epic'].includes(s)),
    each = (l, f) => Object.fromEntries(l.map(s => [s, f(s)])),
    list = filter => shop => ask('browse', { shop, filter }).then(r => r?.items);
  const d = {
    cards: each(shops, shop => ask('browse', { shop, filter: SALE })),
    pools: each(shops, shop => ask('store_pool', { shop }).catch(() => list(SALE)(shop))),
    gems: steam ? ask('gems') : Promise.resolve([]),
    home: steam ? ask('store_home') : Promise.resolve(null),
    gifts: ask('freebies'),
    calendar: ask('calendar'),
    demos: catalogRun({ ...B0, demo: true, sort: 'new', shops: ['steam', 'gog'] }, ask).next(160),
    top: each(others, list({ sort: 'pop' })),
    fresh: each(steam || pc.length ? pc : others.slice(0, 3), list({ sort: 'new' })),
  };
  d.all = Promise.allSettled(Object.values(d).flatMap(x => (x.then ? [x] : Object.values(x))));
  return d;
}
function frontNew() {
  const sig = frontSig(),
    d = frontData(newest);
  d.all.then(async () => {
    const l = await Promise.allSettled(Object.values(d.pools));
    if (l.some(x => x.value?.length)) [FRONT.at, FRONT.sig] = [now(), sig];
  });
  return d;
}
const warmFront = () => {
  if (!hist.length || hist[pos].view === 'store' || document.hidden || offline() || S.run.size || frontRest(2 * REST)) return;
  if (!S.set.setup_done && !S.plats.some(p => p.connected)) return;
  frontNew();
};

function steady(sc) {
  const todo = new Map();
  let t;
  const near = (top, bottom) => {
    const v = sc.getBoundingClientRect();
    return !document.hidden && bottom > v.top - 60 && top < v.bottom + 60;
  };
  const seen = e => {
    if (!document.hidden && e.contains(document.activeElement)) return true;
    let x = e;
    while (x && !x.getClientRects().length) x = x.nextElementSibling;
    if (!x) return false;
    const r = x.getBoundingClientRect();
    return near(r.top, x === e ? r.bottom : r.top);
  };
  const quiet = (e, f) => {
    todo.delete(e);
    if (seen(e)) todo.set(e, () => quiet(e, f));
    else f();
  };
  const run = () => [...todo.values()].forEach(f => f());
  const soon = () => {
    clearTimeout(t);
    t = setTimeout(run, 250);
  };
  sc.addEventListener('scroll', soon, { passive: true });
  document.addEventListener('visibilitychange', soon);
  stop.push(() => {
    clearTimeout(t);
    document.removeEventListener('visibilitychange', soon);
  });

  function swap(sec, tiles, list) {
    todo.delete(sec);
    const wait = () => todo.set(sec, () => swap(sec, tiles, list)),
      slots = [...tiles.querySelectorAll('.tile')];
    if (sec.hidden && !list.length) return;
    if (sec.hidden || !list.length || !slots.length) {
      if (seen(sec)) return wait();
      sec.hidden = !list.length;
      return tiles.replaceChildren(...list.map(tile));
    }
    const name = i => norm(i.title),
      held = slots.map(seen),
      last = held.lastIndexOf(true),
      by = new Map(list.map(i => [name(i), i])),
      stay = new Set(slots.filter((_, n) => held[n]).map(e => name(e.item))),
      next = list.filter(i => !stay.has(name(i))),
      end = tiles.getBoundingClientRect().bottom;
    let late = false;
    slots.forEach((e, n) => {
      const i = held[n] ? by.get(name(e.item)) : next.shift();
      if (held[n]) {
        if (i) retile(e, i);
        late ||= !i || list[n] !== i;
      } else if (!i) n > last ? e.remove() : (late = true);
      else if (name(e.item) === name(i)) retile(e, i);
      else e.replaceWith(tile(i));
    });
    const room = next.slice(0, Math.max(0, list.length - tiles.children.length));
    if (room.length) near(end, end) ? (late = true) : tiles.append(...room.map(tile));
    if (late) wait();
  }
  return { quiet, swap };
}
