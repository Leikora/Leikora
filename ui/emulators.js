const EMU_ARGS = [
  [/dolphin/i, '-b -e "{rom}"'],
  [/pcsx2|duckstation/i, '-batch "{rom}"'],
  [/cemu/i, '-g "{rom}"'],
  [/retroarch/i, '-L "cores\\core.dll" "{rom}"'],
];

function emulators() {
  const box = h('section.emus');
  let d = { systems: [], list: [] };
  const store_ = async list => {
    S.plats = await api('emulators_set', { list });
    await loadLib();
    d = await api('emulators');
    draw();
  };
  const edit = i => {
    const f = { system: 'snes', exe: '', dir: '', args: '"{rom}"', ...d.list[i] };
    const row = (k, t, cmd, hint) => {
      const inp = h('input', {
        value: f[k],
        placeholder: hint,
        oninput: e => {
          f[k] = e.target.value.trim();
        },
      });
      return h(
        'label',
        {},
        t,
        inp,
        cmd && TAURI
          ? h(
              'button.btn',
              {
                type: 'button',
                onclick: guard(async () => {
                  const p = await TAURI.core.invoke(cmd);
                  if (p) {
                    f[k] = inp.value = p;
                    if (k === 'exe') preset();
                  }
                }),
              },
              T('Durchsuchen …', 'Browse …')
            )
          : ''
      );
    };
    const args = row('args', T('Startoptionen, {rom} steht für die Spieldatei', 'Launch options, {rom} stands for the game file'), null, '"{rom}"'),
      preset = () => {
        const p = EMU_ARGS.find(([r]) => r.test(f.exe));
        f.args = args.querySelector('input').value = p ? p[1] : '"{rom}"';
      };
    const exe = row('exe', T('Emulator (.exe)', 'Emulator (.exe)'), 'pick_exe', 'D:\\Emulators\\snes9x\\snes9x-x64.exe');
    exe.querySelector('input').addEventListener('change', preset);
    dialog(
      d.list[i] ? T('Ordner bearbeiten', 'Edit folder') : T('ROM-Ordner hinzufügen', 'Add a ROM folder'),
      h(
        'div',
        {},
        h(
          'label',
          {},
          T('System', 'System'),
          h(
            'select',
            {
              onchange: e => {
                f.system = e.target.value;
              },
            },
            d.systems.map(s => h('option', { value: s.id, selected: s.id === f.system }, s.name))
          )
        ),
        exe,
        row('dir', T('Ordner mit den Spielen', 'Folder with the games'), 'pick_dir', 'D:\\Roms\\SNES'),
        args
      ),
      [
        [T('Abbrechen', 'Cancel')],
        [
          T('Speichern', 'Save'),
          async () => {
            const l = [...d.list];
            l[i ?? l.length] = f;
            await store_(l);
            toast(T('Spiele eingelesen', 'Games added'));
          },
          'pri',
        ],
      ]
    );
  };
  const seekAll = async e => {
    const b = e.currentTarget,
      old = [...b.childNodes];
    b.disabled = true;
    b.replaceChildren(T('Durchsuche deine Laufwerke …', 'Searching your drives …'));
    let l;
    try {
      l = await api('emulators_find');
    } finally {
      b.disabled = false;
      b.replaceChildren(...old);
    }
    if (!l.length) return toast(T('Keine weiteren Emulatoren gefunden', 'No further emulators found'));
    const taken = new Set(d.list.map(x => x.system)),
      rows = l.map(f => {
        const on = !!f.dir && !taken.has(f.system),
          c = h('input', { type: 'checkbox', checked: on, 'aria-label': `${f.emulator}, ${f.name}` }),
          dir = h('input', {
            type: 'text',
            value: f.dir || '',
            placeholder: T('Ordner mit den Spielen', 'Folder with the games'),
            'aria-label': T('Ordner mit den Spielen', 'Folder with the games'),
            oninput: () => (c.checked = !!dir.value.trim()),
          });
        if (on) taken.add(f.system);
        return { f, c, dir };
      });
    dialog(
      T('Gefundene Emulatoren', 'Emulators found'),
      h(
        'div.emufound',
        {},
        h(
          'p.muted',
          {},
          T(
            'Wähle, was Leikora übernehmen soll. Fehlt der Ordner mit den Spielen, trag ihn ein.',
            'Choose what Leikora should add. If the folder with the games is missing, enter it.'
          )
        ),
        rows.map(({ f, c, dir }) =>
          h(
            'div.emurow',
            {},
            h('label.fcheck', {}, c, h('b', {}, f.name), h('span.muted', {}, f.emulator)),
            h(
              'span.keys',
              {},
              dir,
              TAURI
                ? h(
                    'button.btn',
                    {
                      type: 'button',
                      onclick: guard(async () => {
                        const p = await TAURI.core.invoke('pick_dir');
                        if (p) {
                          dir.value = p;
                          c.checked = true;
                        }
                      }),
                    },
                    T('Durchsuchen …', 'Browse …')
                  )
                : ''
            )
          )
        )
      ),
      [
        [T('Abbrechen', 'Cancel')],
        [
          T('Übernehmen', 'Add'),
          async () => {
            const pick = rows.filter(r => r.c.checked);
            if (pick.some(r => !r.dir.value.trim())) throw T('Bei einem Emulator fehlt der Ordner', 'One emulator has no folder yet');
            if (!pick.length) return;
            await store_([...d.list, ...pick.map(({ f, dir }) => ({ system: f.system, exe: f.exe, dir: dir.value.trim(), args: f.args }))]);
            toast(T('Spiele eingelesen', 'Games added'));
          },
          'pri',
        ],
      ]
    ).classList.add('wide');
  };
  const draw = () =>
    box.replaceChildren(
      h(
        'div.head',
        {},
        h('h2', {}, T('Emulatoren', 'Emulators')),
        h(
          'div.acts2',
          {},
          h('button.btn.pri', { onclick: once(seekAll) }, ico('find'), T('Emulatoren suchen', 'Find emulators')),
          h('button.btn', { onclick: () => edit() }, ico('plus'), T('ROM-Ordner hinzufügen', 'Add a ROM folder'))
        )
      ),
      d.list.length
        ? h(
            'div.list2',
            {},
            d.list.map((e, i) =>
              h(
                'div.both',
                {},
                h('div', {}, h('b', {}, d.systems.find(s => s.id === e.system)?.name || e.system), h('div.muted.small', {}, e.dir)),
                h(
                  'div.acts',
                  {},
                  h('button.btn', { onclick: () => edit(i) }, T('Bearbeiten', 'Edit')),
                  h('button.btn', { onclick: guard(() => store_(d.list.filter((_, n) => n !== i))) }, T('Entfernen', 'Remove'))
                )
              )
            )
          )
        : h(
            'p.muted',
            {},
            T(
              'Leikora findet installierte Emulatoren und ihre Spieleordner. Titel kommen aus den Dateinamen, Regionen, Versionen und Discs eines Spiels werden ein Eintrag.',
              'Leikora finds installed emulators and their game folders. Titles come from the file names, and the regions, versions and discs of a game become one entry.'
            )
          )
    );
  api('emulators')
    .then(x => {
      d = x;
      draw();
    })
    .catch(e => box.append(h('p.err', {}, String(e))));
  return box;
}
