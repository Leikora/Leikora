const BORING = new Set([4182, 3859, 4166, 492, 113, 3839, 1697, 4004, 5350, 7208, 1693]);
const topTags = (l, w) => {
  const m = new Map();
  for (const g of l)
    for (const t of (g.facts?.t || []).filter(t => !BORING.has(t) && S.tags[t]).slice(0, 5)) {
      const e = m.get(t) || { t: S.tags[t], id: t, v: 0, n: 0 };
      e.v += w(g);
      e.n++;
      m.set(t, e);
    }
  return [...m.values()].sort((a, b) => b.v - a.v);
};
const group = (l, key, w) => {
  const m = new Map();
  for (const g of l) {
    const k = key(g);
    if (k == null || k === '') continue;
    const e = m.get(k) || { t: k, v: 0, n: 0 };
    e.v += w(g);
    e.n++;
    m.set(k, e);
  }
  return [...m.values()].sort((a, b) => b.v - a.v);
};

function streaks(days) {
  let best = 0,
    run = 0;
  const l = [...days.keys()].sort();
  let prev;
  for (const k of l) {
    const t = Date.parse(k + 'T12:00');
    run = prev && Math.round((t - prev) / 864e5) === 1 ? run + 1 : 1;
    best = Math.max(best, run);
    prev = t;
  }
  return { best, cur: l.at(-1) >= dkey(now() - 86400) ? run : 0 };
}

function facts() {
  const l = S.lib.filter(kept),
    veiled = new Set(S.lib.filter(g => g.hidden).map(g => g.key)),
    log = S.act.log.filter(x => !veiled.has(x[0])),
    by = new Map(l.map(g => [g.key, g]));
  const days = new Map(),
    daily = new Map(),
    hour = Array(24).fill(0),
    week = Array(7).fill(0),
    months = new Map();
  let longest = null,
    exact = 0;
  for (const [k, , at, m, own] of log) {
    const d = dkey(at),
      dt = new Date(at * 1000);
    days.set(d, (days.get(d) || 0) + m);
    if (!daily.has(d)) daily.set(d, new Map());
    daily.get(d).set(k, (daily.get(d).get(k) || 0) + m);
    months.set(d.slice(0, 7), (months.get(d.slice(0, 7)) || 0) + m);
    week[(dt.getDay() + 6) % 7] += m;
    if (own && own !== 3) {
      exact += m;
      let t = dt.getHours(),
        rest = m,
        f = 60 - dt.getMinutes();
      while (rest > 0) {
        const x = Math.min(rest, f);
        hour[t] += x;
        rest -= x;
        f = 60;
        t = (t + 1) % 24;
      }
      if (by.has(k) && (!longest || m > longest.m)) longest = { k, m, at };
    }
  }
  const total = l.reduce((a, g) => a + g.minutes, 0),
    played = l.filter(g => g.minutes || g.last),
    st = {};
  for (const g of l) {
    const s = statusOf(g);
    st[s] = (st[s] || 0) + 1;
  }
  const ach = l.flatMap(g => (g.ach || []).map(a => ({ ...a, g })));
  return {
    l,
    by,
    log,
    days,
    daily,
    hour,
    week,
    months,
    longest,
    exact,
    total,
    played,
    st,
    ach,
    streak: streaks(days),
    top: [...l].filter(g => g.minutes).sort((a, b) => b.minutes - a.minutes),
    since: S.act.since,
    from: Math.min(...log.filter(x => x[4] === 2).map(x => x[2]), S.act.since || Infinity),
    bought: group(
      l,
      g => g.since && new Date(g.since * 1000).getFullYear(),
      () => 1
    ),
    elder: l.filter(g => g.since).sort((a, b) => a.since - b.since)[0],
    debut: l.filter(g => g.first).sort((a, b) => a.first - b.first)[0],
  };
}
