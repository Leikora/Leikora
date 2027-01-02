const DK = { sel: new Set(), old: false };

function diskPage(box) {
  const out = h(
    'div',
    {},
    h('div.loading', {}, T('Messe Ordner, das kann beim ersten Mal etwas dauern …', 'Measuring folders, this can take a while the first time …'))
  );
  box.append(out);
  const gb = b => (b / 2 ** 30).toLocaleString(loc(), { maximumFractionDigits: b < 2 ** 34 ? 1 : 0 }) + ' GB';
  api('storage')
    .then(s => {
      const l = s.games
          .map(x => ({ ...x, g: byKey(x.key) }))
          .filter(x => x.g)
          .sort((a, b) => (b.size || 0) - (a.size || 0)),
        total = l.reduce((a, x) => a + (x.size || 0), 0),
        stale = x => !x.g.last || x.g.last < now() - 90 * 86400,
        list = h('div'),
        sumB = h('div.sumbar');
      if (!l.length)
        return out.replaceChildren(h('p.muted', {}, T('Auf diesem PC ist gerade kein Spiel installiert.', 'No games are installed on this PC right now.')));
      const id = x => x.platform + ':' + x.id,
        pickSum = () => {
          const p = l.filter(x => DK.sel.has(id(x))),
            b = p.reduce((a, x) => a + (x.size || 0), 0);
          sumB.replaceChildren(
            ...(p.length
              ? [
                  h('b', {}, T(`${gb(b)} werden frei`, X`${gb(b)} will be freed`)),
                  h('span.muted', {}, games_(p.length)),
                  h(
                    'button.btn',
                    {
                      onclick: () => {
                        DK.sel.clear();
                        draw();
                      },
                    },
                    T('Auswahl aufheben', 'Clear')
                  ),
                  h(
                    'button.btn.pri',
                    {
                      onclick: guard(async () => {
                        for (const x of p) await act(x.g, { platform: x.platform, id: x.id }, 'uninstall');
                        toast(T('Bestätige das Entfernen in den Clients', 'Confirm the removal in each client'));
                        DK.sel.clear();
                        draw();
                      }),
                    },
                    T('Deinstallieren', 'Uninstall')
                  ),
                ]
              : [])
          );
        };
      const draw = () => {
        const v = l.filter(x => !DK.old || stale(x)),
          max = Math.max(1, ...l.map(x => x.size || 0));
        list.replaceChildren(
          v.length
            ? h(
                'div.list2',
                {},
                v.map(x => {
                  const c = h('input', {
                    type: 'checkbox',
                    checked: DK.sel.has(id(x)),
                    'aria-label': T('Auswählen: ', 'Select: ') + x.title,
                    disabled: LOCAL.includes(x.platform),
                    onchange: e => {
                      e.target.checked ? DK.sel.add(id(x)) : DK.sel.delete(id(x));
                      pickSum();
                    },
                  });
                  return h(
                    'div.disk',
                    {},
                    mini(
                      x.g,
                      (x.g.last ? T('Zuletzt gespielt ', 'Last played ') + day(x.g.last) : T('Nie gespielt', 'Never played')) +
                        (x.drive ? T(`, auf ${x.drive}`, X`, on ${x.drive}`) : '')
                    ),
                    h('i', {}, h('u', { style: { width: ((x.size || 0) / max) * 100 + '%' } })),
                    h('b', {}, x.size ? gb(x.size) : T('unbekannt', 'unknown')),
                    c
                  );
                })
              )
            : h('p.muted', {}, T('Alles davon hast du in den letzten drei Monaten gespielt.', 'You have played all of these in the last three months.'))
        );
        pickSum();
      };
      draw();
      const old = l.filter(stale),
        oldB = old.reduce((a, x) => a + (x.size || 0), 0);
      out.replaceChildren(
        h(
          'div.figs',
          {},
          fig(T('Belegt durch Spiele', 'Used by games'), gb(total), games_(l.length)),
          old.length ? fig(T('Seit drei Monaten nicht gespielt', 'Not played for three months'), gb(oldB), games_(old.length)) : ''
        ),
        s.drives.length
          ? sect(
              T('Laufwerke', 'Drives'),
              h(
                'div.drives',
                {},
                s.drives.map(v => {
                  const u = v.total - v.free,
                    gsum = l.filter(x => x.drive === v.drive).reduce((a, x) => a + (x.size || 0), 0);
                  return h(
                    'div.drive',
                    {},
                    h('h3', {}, v.drive),
                    h(
                      'i',
                      {},
                      h('u', { style: { width: (gsum / v.total) * 100 + '%' } }),
                      h('s', { style: { width: (Math.max(0, u - gsum) / v.total) * 100 + '%' } })
                    ),
                    h(
                      'p.muted',
                      {},
                      T(
                        `${gb(gsum)} Spiele, ${gb(Math.max(0, u - gsum))} anderes, ${gb(v.free)} frei`,
                        X`${gb(gsum)} games, ${gb(Math.max(0, u - gsum))} other, ${gb(v.free)} free`
                      )
                    )
                  );
                })
              )
            )
          : '',
        twiceSect(l, gb, e => {
          DK.sel.add(id(e));
          DK.old = false;
          draw();
        }),
        h(
          'section.psec',
          {},
          h(
            'div.sect',
            {},
            h('h2', {}, T('Installierte Spiele', 'Installed games')),
            segment(
              [
                [false, T('Alle', 'All')],
                [true, T('Lange nicht gespielt', 'Not played lately')],
              ],
              DK.old,
              v => {
                DK.old = v;
                draw();
              }
            )
          ),
          list
        ),
        sumB
      );
    })
    .catch(e => out.replaceChildren(h('p.err', {}, String(e))));
}
