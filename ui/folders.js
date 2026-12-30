S.folders = [];
const foldersOf = key => S.folders.filter(f => f.keys.includes(key));
const inFolder = id =>
  id == null ? S.wish : id ? S.wish.filter(w => S.folders.some(f => f.id === id && f.keys.includes(w.key))) : S.wish.filter(w => !foldersOf(w.key).length);
const saveFolders = async l => {
  S.folders = await api('wish_folders_set', { lists: l });
};

async function putIn(keys, id) {
  const l = S.folders.map(f => {
    const rest = f.keys.filter(k => !keys.includes(k));
    return { ...f, keys: !id ? rest : f.id === id ? [...rest, ...keys] : f.keys };
  });
  await saveFolders(l);
  const f = l.find(f => f.id === id),
    one = keys.length === 1 && S.wish.find(w => w.key === keys[0])?.title,
    who = one || games_(keys.length);
  toast(f ? T(`${who}: jetzt in „${f.name}“`, X`${who}: now in “${f.name}”`) : T(`${who}: in keinem Ordner mehr`, X`${who}: no longer in a folder`));
}

const whereTo = () => (syncShops().length ? T('Ordner und Shops', 'Folders and shops') : T('In Ordner legen', 'Put in folder'));

async function addWish(hit, done) {
  await api('wish_set', hit);
  await loadWish();
  done();
  if (S.folders.length || syncShops().length) pickFolder([norm(hit.title)], done, hit);
}

function editFolder(f, keys, done) {
  const name = h('input', {
    type: 'text',
    value: f?.name || '',
    maxLength: 40,
    placeholder: T('zum Beispiel Koop oder Warten auf Sale', 'for example Co-op or Waiting for a sale'),
    onkeydown: e => e.key === 'Enter' && !S.sofa && d.querySelector('.end .pri').click(),
  });
  const save = async () => {
    const n = name.value.trim();
    if (!n) throw T('Gib dem Ordner einen Namen', 'Give the folder a name');
    if (S.folders.some(x => x.id !== f?.id && x.name.toLowerCase() === n.toLowerCase()))
      throw T('Einen Ordner mit diesem Namen gibt es schon', 'There is already a folder with this name');
    const id = f?.id || Date.now().toString(36);
    await saveFolders(f ? S.folders.map(x => (x.id === id ? { ...x, name: n } : x)) : [...S.folders, { id, name: n, keys: [] }]);
    if (keys?.length) await putIn(keys, id);
    done(id);
  };
  const drop = async () => {
    await saveFolders(S.folders.filter(x => x.id !== f.id));
    done(null);
  };
  const d = dialog(
    f ? T('Ordner bearbeiten', 'Edit folder') : T('Neuer Ordner', 'New folder'),
    h(
      'div',
      {},
      h('label', {}, T('Name', 'Name'), name),
      f && h('p.muted', {}, T('Beim Löschen bleiben die Spiele auf der Wunschliste.', 'If you delete the folder, its games stay on the wishlist.'))
    ),
    [
      ...(f ? [[T('Ordner löschen', 'Delete folder'), drop]] : []),
      [T('Abbrechen', 'Cancel')],
      [f ? T('Speichern', 'Save') : T('Ordner anlegen', 'Create folder'), save, 'pri'],
    ]
  );
  name.focus();
}

function pickFolder(keys, done, added) {
  const l = S.folders.map(f => {
    const n = keys.filter(k => f.keys.includes(k)).length;
    return { id: f.id, name: f.name, on: n === keys.length, some: n > 0 && n < keys.length };
  });
  const list = h('div.pick.checks'),
    drop = h('button.dropdown', {
      type: 'button',
      onclick: () => {
        list.hidden = !list.hidden;
        head();
      },
    }),
    fresh = h('input', {
      type: 'text',
      maxLength: 40,
      placeholder: T('Neuer Ordner', 'New folder'),
      'aria-label': T('Neuer Ordner', 'New folder'),
      onkeydown: e => {
        if (e.key !== 'Enter' || S.sofa) return;
        e.preventDefault();
        make();
      },
    });
  const head = () => {
    const on = l.filter(x => x.on).map(x => x.name);
    drop.replaceChildren(ico('folder'), h('span', {}, on.join(', ') || T('Kein Ordner gewählt', 'No folder selected')), ico('fwd'));
    drop.setAttribute('aria-expanded', String(!list.hidden));
    drop.hidden = !l.length;
  };
  const rows = (l, flipped) =>
    l.map(x => {
      const b = h(
        'button',
        {
          type: 'button',
          role: 'checkbox',
          disabled: x.off,
          'aria-checked': x.some ? 'mixed' : String(x.on),
          onclick: () => {
            x.on = !x.on;
            x.some = false;
            b.setAttribute('aria-checked', String(x.on));
            flipped?.();
          },
        },
        h('i.tick', {}, ico('check')),
        x.shop && dot(x.shop),
        h('span', {}, x.name),
        x.note && h('small.muted', {}, x.note)
      );
      return b;
    });
  const draw = () => {
    list.replaceChildren(...rows(l, head));
    if (!l.length) list.hidden = true;
    head();
  };
  const make = () => {
    const name = fresh.value.trim();
    if (!name) return;
    const old = l.find(x => x.name.toLowerCase() === name.toLowerCase());
    if (old) Object.assign(old, { on: true, some: false });
    else l.push({ id: Date.now().toString(36), name, on: true });
    fresh.value = '';
    list.hidden = false;
    draw();
    list.scrollTop = list.scrollHeight;
  };
  const save = async () => {
    make();
    const to = l.map(x => {
      const f = S.folders.find(f => f.id === x.id) || { id: x.id, name: x.name, keys: [] };
      return x.some ? f : { ...f, name: x.name, keys: f.keys.filter(k => !keys.includes(k)).concat(x.on ? keys : []) };
    });
    await saveFolders(to);
    done();
    shops.keep();
    guard(async () => {
      await pushWish(shops.jobs());
      done(true);
    })();
  };
  draw();
  const shops = shopTicks(keys, added, rows);
  const d = dialog(
    keys.length === 1
      ? T('Wo soll das Spiel hin?', 'Where should this game go?')
      : T(`Wo sollen ${keys.length} Spiele hin?`, X`Where should ${games_(keys.length)} go?`),
    h(
      'div.tofolder',
      {},
      added &&
        h(
          'div.mini',
          {},
          pic(imgs(added), ph),
          h('div', {}, h('b', {}, added.title), h('span.muted', {}, T('Steht jetzt auf deiner Wunschliste', 'Now on your wishlist')))
        ),
      h('h3', {}, T('Ordner in Leikora', 'Folders in Leikora')),
      drop,
      list,
      h('div.newin', {}, fresh, h('button.btn.icon', { type: 'button', title: T('Ordner anlegen', 'Create folder'), onclick: make }, ico('plus'))),
      shops.any && h('h3', {}, T('Wunschliste im Shop', 'Wishlist at the shop')),
      shops.any && shops.box
    ),
    [[added ? T('Nur auf die Liste', 'Just the wishlist') : T('Abbrechen', 'Cancel')], [T('Fertig', 'Done'), save, 'pri']]
  );
  if (!shops.busy) return;
  const ok = d.querySelector('.end .pri');
  ok.disabled = true;
  ok.textContent = T('Prüfe Shops …', 'Checking shops …');
  shops.ready.finally(() => {
    ok.disabled = false;
    ok.textContent = T('Fertig', 'Done');
  });
}

const DRAG = { keys: [] };
function dragOut(e, keys, title) {
  DRAG.keys = keys;
  const g = h('div.ghost', {}, ico('folder'), keys.length > 1 ? games_(keys.length) : title);
  document.body.append(g);
  e.dataTransfer.effectAllowed = 'move';
  e.dataTransfer.setData('text/plain', title);
  e.dataTransfer.setDragImage(g, 18, 18);
  setTimeout(() => {
    g.remove();
    document.body.classList.add('drags');
  });
}
const dragEnd = () => {
  DRAG.keys = [];
  document.body.classList.remove('drags');
};

function folderBar(at, open, enter, changed) {
  const card = (id, name, l) => {
    const sale = l.filter(w => w.best?.cut > 0).length,
      art = l.filter(w => imgs(w).length).slice(0, 3);
    const e = h(
      'button.fcard',
      { class: id === at ? 'on' : '', 'data-id': String(id), 'aria-pressed': String(id === at), onclick: () => open(id) },
      h('span.stack', {}, art.length ? art.map(w => pic(imgs(w), ph)) : ico('folder')),
      h('b', {}, name),
      h('small', {}, games_(l.length), sale ? h('em', {}, T(`${sale} im Angebot`, X`${sale} on sale`)) : '')
    );
    if (id != null) dropOn(e, keys => putIn(keys, id).then(changed));
    return e;
  };
  const dropOn = (e, f) => {
    e.ondragover = ev => {
      if (!DRAG.keys.length) return;
      ev.preventDefault();
      e.classList.add('over');
    };
    e.ondragleave = () => e.classList.remove('over');
    e.ondrop = guard(async ev => {
      ev.preventDefault();
      const keys = DRAG.keys;
      dragEnd();
      e.classList.remove('over');
      if (keys.length) await f(keys);
    });
  };
  const add = h(
    'button.fcard.new',
    { onclick: () => editFolder(null, [], enter) },
    ico('plus'),
    h('b', {}, T('Neuer Ordner', 'New folder')),
    !S.folders.length && h('small', {}, T('Sortiere deine Wünsche, wie du magst', 'Sort your wishes any way you like'))
  );
  dropOn(add, keys => editFolder(null, keys, changed));
  return h(
    'nav.folders',
    { 'aria-label': T('Ordner', 'Folders') },
    card(null, T('Alle Spiele', 'All games'), S.wish),
    S.folders.map(f => card(f.id, f.name, inFolder(f.id))),
    S.folders.length ? card('', T('Ohne Ordner', 'No folder'), inFolder('')) : '',
    add
  );
}
