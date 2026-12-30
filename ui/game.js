function gamePage(body, g, listBtn) {
  if (!g) return go('library', null, true);
  const change = async set => {
      await api('meta', { key: g.key, set });
      await loadLib();
      again();
    },
    setMeta = guard(change),
    pcSlot = h('div.box', { hidden: true }),
    onSteam = g.entries.find(e => e.platform === 'steam')?.id,
    online = crowd(onSteam);
  const pcs = [...new Set(g.entries.filter(e => !e.console).map(e => e.platform))],
    main = best(g),
    run = S.run.has(g.key);
  const note = h('textarea', { rows: 3, style: { width: '100%' }, 'aria-label': T('Notiz', 'Note'), value: g.note || '' }),
    keep = guard(async () => {
      if (note.value === (g.note || '')) return;
      g.note = note.value;
      await api('meta', { key: g.key, set: { note: g.note } });
    });
  note.onchange = keep;
  stop.push(keep);
  const about = h('div', {}, h('p.muted', {}, T('Lade Informationen …', 'Loading details …')));
  light([...heroes(g), ...covers(g)]);
  const tagIn = h('input', {
    placeholder: T('Tag hinzufügen', 'Add tag'),
    onkeydown: e => {
      const v = e.target.value.trim();
      if (e.key === 'Enter' && v && !g.tags.includes(v)) setMeta({ tags: [...g.tags, v] });
    },
  });
  body.replaceChildren(
    h(
      'section.show.game',
      {},
      h('div.art', {}, artwork(g)),
      gameTitle(g),
      h(
        'div.do',
        {},
        startBtn(g),
        stats(g),
        main?.size ? h('div.stat', {}, T('Größe', 'Size'), h('b', {}, size(main.size))) : null,
        online,
        h('span.sp'),
        listBtn(),
        h(
          'button.btn.icon.star',
          {
            class: g.favorite ? 'on' : '',
            title: T('Favorit', 'Favourite'),
            'aria-pressed': String(g.favorite),
            onclick: () => setMeta({ favorite: !g.favorite }),
          },
          ico('star')
        ),
        h('button.btn.icon', { title: T('Zeitwecker', 'Time reminder'), onclick: askAlarm }, ico('clock')),
        h('button.btn', { onclick: () => setMeta({ hidden: !g.hidden }) }, g.hidden ? T('Einblenden', 'Unhide') : T('Ausblenden', 'Hide'))
      )
    ),
    h('p.gmates', { id: 'gmates', 'data-key': g.key, hidden: true }),
    h(
      'div.cols',
      {},
      h('div', {}, shotsSection(g), diarySection(g), seriesSection(g.title, onSteam), dlcSection(steamOf(g)), about, similarSection(g.title, onSteam)),
      h(
        'div.slab',
        {},
        h(
          'div.box',
          {},
          h('h3', {}, g.entries.length > 1 ? T('Deine Versionen', 'Your copies') : T('Deine Version', 'Your copy')),
          gameDates(g),
          g.entries.map(e =>
            h(
              'div.copy',
              {},
              dot(e.platform),
              h(
                'div.g',
                {},
                e.extra?.system || P(e.platform).name,
                h(
                  'div.muted',
                  {},
                  isDisc(e)
                    ? e.devices?.[0]
                    : e.console
                      ? (e.devices || []).join(', ')
                      : e.installed
                        ? T('Installiert', 'Installed')
                        : isKey(e)
                          ? T('Key noch nicht eingelöst', 'Key not redeemed yet')
                          : T('Nicht installiert', 'Not installed'),
                  e.extra?.pass && !famOf(e) ? T(', nicht gekauft', ', not bought') : '',
                  e.extra?.discs ? T(`, ${e.extra.discs} Discs`, X`, ${e.extra.discs} discs`) : ''
                ),
                famOf(e) && h('div.muted', {}, famText(famOf(e))),
                famOf(e) && famNow(e),
                e.extra?.editions && editionPick(e)
              ),
              isDisc(e) &&
                h(
                  'button.btn',
                  {
                    onclick: guard(async () => {
                      await api('disc', { title: e.title });
                      await Promise.all([loadLib(), loadState()]);
                      S.lib.some(x => x.key === g.key) ? again() : go('library', null, true);
                    }),
                  },
                  T('Entfernen', 'Remove')
                ),
              !e.console && h('button.btn', { disabled: run, onclick: () => act(g, e, e.installed ? 'play' : 'install') }, verb(e))
            )
          ),
          twiceNote(g),
          betterLine(g, setMeta),
          pcs.length > 1 &&
            h(
              'label',
              {},
              h('span.muted', {}, T('Bevorzugt starten über', 'Preferred platform')),
              ' ',
              h(
                'select',
                { onchange: e => setMeta({ prefer: e.target.value }) },
                h('option', { value: '' }, T('Automatisch', 'Automatic')),
                pcs.map(p => h('option', { value: p, selected: g.prefer === p }, P(p).name))
              )
            )
        ),
        mineBox(g, setMeta),
        achBox(g),
        timesBox(g.title, g.minutes, onSteam),
        pcSlot,
        modsBox(g),
        h(
          'div.box',
          {},
          h('h3', {}, T('Tags', 'Tags')),
          h(
            'div.tags',
            {},
            g.tags.map(t => h('button.tag', { title: T('Entfernen', 'Remove'), onclick: () => setMeta({ tags: g.tags.filter(x => x !== t) }) }, t + ' ×'))
          ),
          h('div', { style: { 'margin-top': g.tags.length ? '12px' : 0 } }, tagIn)
        ),
        h('div.box', {}, h('h3', {}, T('Notiz', 'Note')), note),
        main &&
          h(
            'div.box',
            {},
            h('h3', {}, T('Verwalten', 'Manage')),
            h(
              'div.tags',
              {},
              h('button.btn', { class: g.prep ? 'has' : '', onclick: () => prepDialog(g, change) }, T('Startprofil', 'Launch profile')),
              h('button.btn', { onclick: () => artDialog(g, change) }, T('Bilder ändern', 'Change artwork')),
              main.installed && quickLinks(g),
              !LOCAL.includes(main.platform) && h('button.btn', { onclick: () => act(g, main, 'store') }, T('Shopseite', 'Store page')),
              main.install_dir &&
                h('button.btn', { onclick: guard(() => api('open_dir', { platform: main.platform, id: main.id })) }, T('Ordner öffnen', 'Open folder')),
              main.installed &&
                !LOCAL.includes(main.platform) &&
                h('button.btn', { onclick: () => act(g, main, 'uninstall') }, T('Deinstallieren', 'Uninstall')),
              main.installed &&
                h(
                  'button.btn',
                  { onclick: () => setMeta({ untimed: !g.untimed }) },
                  g.untimed ? T('Spielzeit wieder messen', 'Track playtime again') : T('Spielzeit nicht messen', 'Do not track playtime')
                ),
              main.platform === 'manual' && h('button.btn', { onclick: () => gameDialog(main) }, T('Bearbeiten', 'Edit')),
              main.platform === 'manual' &&
                h(
                  'button.btn',
                  {
                    onclick: guard(async () => {
                      await api('manual_remove', { id: main.id });
                      await loadLib();
                      go('library', null, true);
                    }),
                  },
                  T('Aus Bibliothek entfernen', 'Remove from library')
                )
            )
          )
      )
    )
  );
  const steam = g.entries.find(e => e.platform === 'steam'),
    of = p => g.entries.find(e => e.platform === p),
    own = of('playstation') || of('amazon'),
    hit = {
      title: g.title,
      steam: steam?.id,
      gog: of('gog')?.id,
      epic_ns: of('epic')?.extra?.ns,
      ms: of('xbox')?.extra?.store || of('xbox')?.extra?.products?.[0],
      nintendo: !!of('nintendo'),
      info: own && `info_${own.platform}_${own.id}`,
    };
  api('store_detail', hit)
    .then(d => {
      if (!about.isConnected) return;
      pcSlot.replaceWith(pcBox(d, g.installed));
      if (!onSteam && d.steam) online.replaceWith(crowd(d.steam));
      about.replaceChildren(
        d.short ? h('p', {}, decode(d.short)) : '',
        gameFacts(d),
        d.genres?.length
          ? h(
              'div.tags',
              { style: { 'margin-bottom': '16px' } },
              d.genres.map(x => h('span.tag', {}, x))
            )
          : '',
        d.shots?.length || d.videos?.length ? media(d) : '',
        d.html
          ? clean(d.html)
          : d.short || d.shots?.length
            ? ''
            : h('p.muted', {}, T('Zu diesem Spiel gibt es keine Beschreibung.', 'No description available for this game.')),
        d.features?.length
          ? h(
              'div.tags',
              { style: { margin: '6px 0 16px' } },
              d.features.map(x => h('span.tag', {}, x))
            )
          : '',
        d.source ? h('p.muted', {}, T('Quelle: ', 'Source: ') + d.source) : '',
        h('button.link', { onclick: () => go('detail', { ...hit, ...pickHit(d) }) }, T('Im Store ansehen', 'View in store'))
      );
    })
    .catch(e => about.replaceChildren(h('p.muted', {}, String(e))));
}

const TITLE_ART = {};
function gameTitle(g) {
  const e = h('h1.title', { style: sized(g.title) }, g.title),
    steam = g.entries.find(e => e.platform === 'steam'),
    show = u =>
      new Promise((ok, no) => {
        if (!safeImg(u)) return no();
        const i = h('img', { src: local(u), alt: g.title, draggable: false });
        i.onerror = no;
        i.onload = () => {
          TITLE_ART[g.key] = u;
          e.replaceChildren(i);
          e.classList.add('logo');
          fine(i);
          ok();
        };
      });
  show(TITLE_ART[g.key] || (steam && steamImg(steam.id, 'logo.png')))
    .catch(() => api('logo', { title: g.title }).then(show))
    .catch(() => {});
  return e;
}

const editionPick = e =>
  h(
    'select',
    {
      'aria-label': T('Fassung', 'Edition'),
      onchange: guard(async x => {
        await api('rom_pick', { id: e.id, edition: x.target.value });
        await loadLib();
        again();
      }),
    },
    e.extra.editions.map(n =>
      h('option', { value: n, selected: n === e.extra.edition }, n.replace(/(^|, )./g, c => c.toUpperCase()) || T('Ohne Angabe', 'Unlabelled'))
    )
  );
const gameDates = g => {
  const l = [
    !g.entries.every(isDisc) && padHint(g) && [T('Controller', 'Controller'), padHint(g)],
    g.since && [T('Im Besitz seit', 'Owned since'), day(g.since)],
    g.first && [T('Zum ersten Mal gespielt', 'First played'), day(g.first)],
    g.recent && [T('Letzte 2 Wochen', 'Last 2 weeks'), hours(g.recent)],
    g.timed?.[1] > 0 && [
      T('Selbst gemessen', 'Measured by Leikora'),
      T(`${hours(g.timed[0])}, dazu ${hours(g.timed[1])} Leerlauf`, X`${hours(g.timed[0])}, plus ${hours(g.timed[1])} idle`),
    ],
    g.plays && [T('Gestartet', 'Launched'), N(g.plays, 'Mal', 'Mal', 'time', 'times')],
  ].filter(Boolean);
  return l.length
    ? h(
        'dl.facts',
        { style: { margin: '0 0 14px' } },
        l.flatMap(([t, v]) => fact(t, v))
      )
    : '';
};

const fact = (t, v) => (v && v.length ? [h('dt', {}, t), h('dd', {}, Array.isArray(v) ? v.join(', ') : String(v))] : []);
const gameFacts = d =>
  h(
    'dl.facts',
    {},
    d.reviews
      ? fact(
          T('Steam-Rezensionen', 'Steam reviews'),
          T(`${d.reviews.percent} % positiv von ${num(d.reviews.total)}`, X`${d.reviews.percent}% positive of ${num(d.reviews.total)}`)
        )
      : '',
    d.rating ? fact(T('Bewertung bei Epic', 'Epic rating'), T(`${d.rating.toLocaleString(loc())} von 5`, X`${d.rating.toLocaleString(loc())} of 5`)) : '',
    d.metacritic ? fact('Metacritic', d.metacritic + '/100') : '',
    fact(T('Erschienen', 'Released'), /^\d{4}-\d\d-\d\d$/.test(d.release || '') ? day(Date.parse(d.release) / 1000) : d.release),
    fact(T('Entwickler', 'Developer'), d.developers),
    fact(T('Publisher', 'Publisher'), d.publishers),
    d.dlc_of ? fact(T('Erweitert', 'DLC for'), d.dlc_of) : ''
  );

function mineBox(g, setMeta) {
  const st = h(
    'select',
    {
      'aria-label': T('Status', 'Status'),
      onchange: e => {
        const v = e.target.value;
        setMeta({ status: v || null, done_at: v === 'done' ? g.done_at || Math.floor(now()) : null });
      },
    },
    h('option', { value: '' }, `${T('Automatisch', 'Automatic')}: ${STATUS()[g.minutes || g.last ? 'started' : 'fresh']}`),
    ['planned', 'playing', 'done', 'dropped'].map(k => h('option', { value: k, selected: g.status === k }, STATUS()[k]))
  );
  const stars = h(
    'div.stars',
    { role: 'group', 'aria-label': T('Meine Wertung', 'My rating') },
    [1, 2, 3, 4, 5].map(n =>
      h(
        'button',
        {
          class: g.rating >= n ? 'on' : '',
          'aria-label': N(n, 'Stern', 'Sterne', 'star', 'stars'),
          'aria-pressed': String(g.rating >= n),
          onclick: () => setMeta({ rating: g.rating === n ? null : n }),
        },
        ico('star')
      )
    )
  );
  const hand = S.lists.filter(l => !l.rule),
    row = (t, c) => h('div.line', {}, h('span.muted', {}, t), c);
  return h(
    'div.box',
    {},
    h('h3', {}, T('Mein Stand', 'My progress')),
    row(T('Status', 'Status'), st),
    g.status === 'done' &&
      row(
        T('Durchgespielt am', 'Finished on'),
        h('input', {
          type: 'date',
          value: dkey(g.done_at || now()),
          onchange: e => {
            const t = Date.parse(e.target.value + 'T12:00');
            if (t) setMeta({ done_at: t / 1000 });
          },
        })
      ),
    row(T('Wertung', 'Rating'), stars),
    row(T('Bezahlt', 'Paid'), h('button.link', { onclick: () => editPaid(g, false) }, paidText(g))),
    row(
      T('In-Game-Käufe', 'In-game purchases'),
      h('button.link', { onclick: () => editPaid(g, true) }, g.extra ? amount(g.extra, S.set.currency) : T('Eintragen', 'Add'))
    ),
    h(
      'div.tags',
      { style: { 'margin-top': '12px' } },
      hand.map(l => {
        const on = l.keys.includes(g.key);
        return h(
          'button.tag',
          {
            class: on ? 'sel' : '',
            'aria-pressed': String(on),
            onclick: guard(async () => {
              await saveLists(S.lists.map(x => (x.id === l.id ? { ...x, keys: on ? x.keys.filter(k => k !== g.key) : [...x.keys, g.key] } : x)));
              again();
            }),
          },
          on ? ico('check') : '',
          l.name
        );
      }),
      h(
        'button.tag',
        {
          onclick: () =>
            editList(
              null,
              guard(async d => {
                if (d && !d.rule) await saveLists(S.lists.map(x => (x.id === d.id ? { ...x, keys: [g.key] } : x)));
                again();
              })
            ),
        },
        T('+ Neue Liste', '+ New list')
      )
    )
  );
}

const ACH = ['steam', 'epic', 'gog', 'ea', 'xbox', 'playstation'];
function achBox(g) {
  const l = g.ach || [],
    from = g.entries.filter(e => ACH.includes(e.platform) && (e.platform === 'steam' || l.some(a => a.p === e.platform)));
  if (!l.length && !from.length) return '';
  const view = e => {
    const all = h(
      'button.btn',
      {
        onclick: guard(async () => {
          all.disabled = true;
          try {
            const a = await api('achievements', { platform: e.platform, id: e.id });
            if (!a.length) return toast(T('Dieses Spiel hat keine Erfolge', 'This game has no achievements'));
            dialog(
              T('Erfolge', 'Achievements'),
              h(
                'div.achs',
                {},
                a.map(x =>
                  h(
                    'div.ach',
                    { class: x.got === false ? 'off' : '' },
                    pic([x.icon], ph),
                    h('div', {}, h('b', {}, x.name), h('div.muted', {}, x.hidden ? T('Geheimer Erfolg', 'Hidden achievement') : x.desc || '')),
                    h(
                      'span.muted',
                      { title: x.at ? T('Geholt am ', 'Unlocked ') + day(x.at) : '' },
                      x.at ? day(x.at) + (x.rare != null ? ', ' : '') : '',
                      x.rare != null ? x.rare.toLocaleString(loc()) + ' %' : ''
                    )
                  )
                )
              ),
              [[T('Schließen', 'Close'), null, 'pri']]
            );
          } finally {
            all.disabled = false;
          }
        }),
      },
      from.length > 1 ? P(e.platform).name : T('Alle ansehen', 'View all')
    );
    return all;
  };
  return h(
    'div.box',
    {},
    h('h3', {}, T('Erfolge', 'Achievements')),
    l.map(a =>
      h('div.time', {}, h('span', {}, P(a.p).name), h('b', {}, `${a.got} / ${a.all}`), h('i', { style: { width: Math.max(2, pct(a.got, a.all)) + '%' } }))
    ),
    from.length ? h('div.tags', {}, from.map(view)) : ''
  );
}

function timesBox(title, own, steam) {
  const box = h('div.box'),
    link = h(
      'button.btn',
      { onclick: guard(() => openUrl('https://howlongtobeat.com/?q=' + encodeURIComponent(title))) },
      T('Auf HowLongToBeat ansehen', 'View on HowLongToBeat')
    );
  const draw = (rows, note) =>
    box.replaceChildren(h('h3', {}, T('So lange spielen andere', 'How long others play')), ...rows, note ? h('p.muted.small', {}, note) : '', link);
  draw([]);
  api('playtimes', { title, steam })
    .then(t => {
      const l = [
        [T('Zügig', 'Quick'), t.main],
        [T('Üblich', 'Typical'), t.extra],
        [T('Ausgiebig', 'Thorough'), t.full],
      ].filter(x => x[1] != null);
      if (!l.length) return draw([], T('Für dieses Spiel gibt es noch keine Zeiten.', 'No times for this game yet.'));
      if (own > 0) l.push([T('Deine Spielzeit', 'Your playtime'), own, true]);
      const max = Math.max(...l.map(x => x[1]));
      draw(
        l.map(([n, m, me]) =>
          h('div.time', { class: me ? 'me' : '' }, h('span', {}, n), h('b', {}, hours(m)), h('i', { style: { width: Math.max(3, (m / max) * 100) + '%' } }))
        ),
        T(`Geschätzt aus ${t.count} neuen Steam-Rezensionen`, X`Estimated from ${t.count} recent Steam reviews`)
      );
    })
    .catch(() => draw([]));
  return box;
}

function media(d) {
  const items = [...(d.videos || []).map(v => ({ ...v, video: true })), ...(d.shots || [])].filter(i => i.thumb || i.full);
  const stage = h('div.stage'),
    bar = h('div.thumbs');
  const kill = () => {
    const v = stage.querySelector('video');
    if (!v) return;
    v.pause();
    v.gone = true;
    v.hls?.destroy();
  };
  stop.push(kill);
  const show = i => {
    kill();
    const m = items[i];
    [...bar.children].forEach((b, j) => b.classList.toggle('on', i === j));
    if (m.video && m.web)
      return stage.replaceChildren(
        h(
          'button.stage',
          { onclick: () => openUrl(m.web), title: T('Trailer im Browser öffnen', 'Open trailer in browser') },
          h('img', { src: local(m.thumb), alt: '' })
        )
      );
    if (m.video) {
      const v = h('video', { controls: true, poster: local(safeImg(m.thumb)) || '', muted: true, autoplay: true, playsInline: true });
      if (m.hls || m.mp4) film(v, m);
      stage.replaceChildren(v);
      return;
    }
    stage.replaceChildren(
      h(
        'button.stage',
        {
          onclick: () => {
            const x = h('dialog.full', { onclick: () => x.close() }, h('img', { src: local(m.full), alt: '' }));
            x.addEventListener('close', () => x.remove());
            document.body.append(x);
            x.showModal();
          },
        },
        h('img', { src: local(m.full), alt: T('Screenshot', 'Screenshot') })
      )
    );
  };
  bar.append(
    ...items.map((m, i) =>
      h(
        'button',
        { class: m.video ? 'v' : '', 'aria-label': m.video ? T('Trailer', 'Trailer') : `Screenshot ${i + 1}`, onclick: () => show(i) },
        h('img', { src: local(safeImg(m.thumb || m.full)), alt: '', loading: 'lazy' }),
        m.video ? ico('play') : ''
      )
    )
  );
  if (items.length) show(0);
  return h('div', {}, stage, bar);
}
const shotUrl = (s, small) => (TAURI ? 'http://bild.localhost/' : '/bild/') + s.id + (small && s.thumb ? 't' : '');
const loadShots = fresh => (S.shots && !fresh ? Promise.resolve(S.shots) : api('shots', { fresh: !!fresh }).then(l => (S.shots = l)));
const shotTile = (l, i) =>
  h(
    'button',
    { 'data-tip': day(l[i].at), 'aria-label': T('Bild vom ', 'Image from ') + day(l[i].at), onclick: () => viewer(l, i) },
    h('img', { src: shotUrl(l[i], true), loading: 'lazy', alt: '', draggable: false })
  );

function viewer(l, i) {
  const img = h('img', { alt: '' }),
    info = h('span'),
    show = n => {
      i = (n + l.length) % l.length;
      img.src = shotUrl(l[i]);
      const g = S.lib.find(g => g.key === l[i].key);
      info.textContent = `${g?.title || ''}, ${day(l[i].at)}  ${i + 1} / ${l.length}`;
    };
  const d = h(
    'dialog.full.viewer',
    { 'aria-label': T('Deine Bilder', 'Your screenshots') },
    img,
    h(
      'div',
      {},
      info,
      h('button.btn.icon', { title: T('Voriges Bild', 'Previous'), onclick: () => show(i - 1) }, ico('back')),
      h('button.btn.icon', { title: T('Nächstes Bild', 'Next image'), onclick: () => show(i + 1) }, ico('fwd')),
      h('button.btn', { onclick: guard(() => api('shot_open', { id: l[i].id })) }, T('Öffnen', 'Open')),
      h('button.btn', { onclick: guard(() => api('shot_open', { id: l[i].id, folder: true })) }, T('Ordner', 'Folder')),
      h('button.btn.icon', { title: T('Schließen', 'Close'), onclick: () => d.close() }, ico('close'))
    )
  );
  d.addEventListener('keydown', e => {
    const n = { ArrowLeft: -1, ArrowRight: 1 }[e.key];
    if (!n) return;
    e.preventDefault();
    show(i + n);
  });
  d.addEventListener('close', () => d.remove());
  document.body.append(d);
  show(i);
  d.showModal();
}

function shotsSection(g) {
  const s = h('section.gsec', { hidden: true });
  loadShots()
    .then(a => {
      const l = a.filter(x => x.key === g.key);
      if (!l.length) return;
      let n = 8;
      const draw = () =>
        s.replaceChildren(
          h(
            'div.sect',
            {},
            h('h2', {}, T('Deine Bilder', 'Your screenshots'), h('small', {}, num(l.length))),
            l.length > n
              ? h(
                  'button.btn',
                  {
                    onclick: () => {
                      n = 200;
                      draw();
                    },
                  },
                  T('Alle zeigen', 'Show all')
                )
              : ''
          ),
          h(
            'div.shots',
            {},
            l.slice(0, n).map((_, i) => shotTile(l, i))
          )
        );
      s.hidden = false;
      draw();
    })
    .catch(() => {});
  return s;
}
const MOOD = () => [T('Genervt', 'Annoyed'), T('Mau', 'Meh'), T('Ganz gut', 'Okay'), T('Gut', 'Good'), T('Großartig', 'Great')];
const loadDiary = () => (S.diary ? Promise.resolve(S.diary) : api('diary').then(l => (S.diary = l)));

function moodPick(v, on) {
  const r = h(
    'div.moods',
    { role: 'group', 'aria-label': T('Wie war es?', 'How was it?') },
    MOOD().map((t, i) =>
      h(
        'button.tag',
        {
          type: 'button',
          class: i === v ? 'sel' : '',
          'aria-pressed': String(i === v),
          onclick: () => {
            v = i;
            [...r.children].forEach((b, k) => {
              b.classList.toggle('sel', k === i);
              b.setAttribute('aria-pressed', String(k === i));
            });
            on(i);
          },
        },
        t
      )
    )
  );
  return r;
}

function diaryDialog(g, x, done) {
  let mood = x?.mood ?? 3;
  const text = h('textarea', {
      rows: 4,
      style: { width: '100%' },
      maxLength: 2000,
      value: x?.text || '',
      placeholder: T('Was ist passiert?', 'What happened?'),
    }),
    at = h('input', { type: 'date', value: dkey(x?.at || now()) });
  dialog(
    g.title,
    h(
      'div',
      {},
      moodPick(mood, v => (mood = v)),
      h('label', { style: { 'margin-top': '14px' } }, T('Notiz', 'Note'), text),
      h('label', {}, T('Tag', 'Day'), at)
    ),
    [
      ...(x
        ? [
            [
              T('Löschen', 'Delete'),
              async () => {
                S.diary = await api('diary_del', { id: x.id });
                done();
              },
            ],
          ]
        : []),
      [T('Abbrechen', 'Cancel')],
      [
        T('Speichern', 'Save'),
        async () => {
          const same_ = x && at.value === dkey(x.at);
          S.diary = await api('diary_set', {
            id: x?.id,
            key: g.key,
            mood,
            text: text.value,
            at: same_ ? x.at : at.value === dkey(now()) ? Math.floor(now()) : ((Date.parse(at.value + 'T20:00') || Date.now()) / 1000) | 0,
          });
          done();
        },
        'pri',
      ],
    ]
  );
}
const diaryRow = (x, g, done, withGame) =>
  h(
    'button.entry',
    { onclick: () => diaryDialog(g, x, done) },
    withGame ? pic(covers(g), () => h('div.nocover', { style: colorOf(g) })) : '',
    h('div', {}, h('div.muted', {}, withGame ? h('b', {}, g.title) : '', `${day(x.at)}, ${MOOD()[x.mood]}`), x.text ? h('p', {}, x.text) : '')
  );

function diarySection(g) {
  const s = h('section.gsec'),
    draw = () =>
      loadDiary()
        .then(a => {
          const l = a.filter(x => x.key === g.key);
          s.replaceChildren(
            h(
              'div.sect',
              {},
              h('h2', {}, T('Tagebuch', 'Diary')),
              h('button.btn', { onclick: () => diaryDialog(g, null, draw) }, ico('plus'), T('Eintrag', 'Entry'))
            ),
            l.length
              ? h(
                  'div.entries',
                  {},
                  l.slice(0, 30).map(x => diaryRow(x, g, draw))
                )
              : ''
          );
          s.hidden = !l.length && !(g.minutes || g.last);
        })
        .catch(() => {});
  draw();
  return s;
}

function askDiary(key, secs) {
  const g = S.lib.find(g => g.key === key);
  if (!g || S.set.diary_ask === false || secs < 600) return;
  $('.askcard')?.remove();
  if (S.sofa) return document.querySelector('dialog[open]') ? null : diaryDialog(g, null, () => {});
  let mood = null;
  const text = h('textarea', { rows: 2, maxLength: 2000, placeholder: T('Ein Satz fürs Tagebuch, wenn du magst', 'A line for your diary, if you like') });
  const c = h(
    'section.askcard',
    { 'aria-label': T('Tagebuch', 'Diary') },
    h('h3', {}, T(`Wie war ${g.title}?`, X`How was ${g.title}?`)),
    h('p.muted', {}, T(`${hours(Math.round(secs / 60))} gespielt`, X`Played for ${hours(Math.round(secs / 60))}`)),
    moodPick(-1, v => {
      mood = v;
      ok.disabled = false;
    }),
    text,
    h(
      'div.acts',
      {},
      h(
        'button.link',
        {
          onclick: () => {
            save({ diary_ask: false });
            c.remove();
          },
        },
        T('Nicht mehr fragen', 'Stop asking')
      ),
      h('span.sp'),
      h('button.btn', { onclick: () => c.remove() }, T('Diesmal nicht', 'Not this time'))
    )
  );
  const ok = h(
    'button.btn.pri',
    {
      disabled: true,
      onclick: guard(async () => {
        S.diary = await api('diary_set', { key, mood, text: text.value });
        c.remove();
        toast(T('Im Tagebuch gespeichert', 'Saved to your diary'));
      }),
    },
    T('Speichern', 'Save')
  );
  c.querySelector('.acts').append(ok);
  document.body.append(c);
}
