const all = (s, f) => document.querySelectorAll(s).forEach(f),
  root = document.documentElement,
  light = document.getElementById('light'),
  big = document.getElementById('big');

all('[data-de]', e => (e.dataset.en = e.innerHTML));
all('[data-de-label]', e => (e.dataset.enLabel = e.getAttribute('aria-label')));
all('[data-de-alt]', e => (e.dataset.enAlt = e.alt));
function speak(l) {
  const de = l === 'de';
  root.lang = l;
  document.title = de ? 'Leikora: alle deine Spiele in einer Bibliothek' : 'Leikora: all your games in one library';
  all('[data-de]', e => (e.innerHTML = de ? e.dataset.de : e.dataset.en));
  all('[data-de-label]', e => e.setAttribute('aria-label', de ? e.dataset.deLabel : e.dataset.enLabel));
  all('[data-de-alt]', e => (e.alt = de ? e.dataset.deAlt : e.dataset.enAlt));
  all('[data-lang]', b => b.setAttribute('aria-pressed', b.dataset.lang === l));
}
all('[data-lang]', b => (b.onclick = () => speak(b.dataset.lang)));
if (/^de/i.test(navigator.language)) speak('de');

const lamps = {};
function glow(n) {
  if (!lamps[n]) {
    lamps[n] = light.appendChild(document.createElement('i'));
    lamps[n].style.backgroundImage = `url(site/${n}-glow.webp)`;
    lamps[n].offsetWidth;
  }
  for (const [k, e] of Object.entries(lamps)) e.classList.toggle('on', k === n);
}
glow('library');
const seen = new IntersectionObserver(l => l.forEach(x => x.isIntersecting && glow(x.target.dataset.glow)), { rootMargin: '-45% 0px -45% 0px' });
all('[data-glow]', e => seen.observe(e));

const lum = c => {
  const v = [1, 3, 5].map(i => parseInt(c.slice(i, i + 2), 16) / 255).map(x => (x <= 0.03928 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4));
  return 0.2126 * v[0] + 0.7152 * v[1] + 0.0722 * v[2];
};
all('.theme', b => {
  b.onclick = () => {
    const c = b.dataset.c.split(' '),
      bright = lum(c[0]) > 0.4,
      set = (k, v) => root.style.setProperty('--' + k, v);
    ['bg', 'panel', 'raised', 'text', 'muted', 'accent', 'play'].forEach((k, i) => set(k, c[i]));
    set('radius', b.dataset.r);
    set('on-play', lum(c[6]) > 0.22 ? '#0a1118' : '#ffffff');
    set('line', bright ? '#00000024' : '#ffffff1c');
    set('glow', bright ? 0.2 : 0.62);
    root.style.colorScheme = bright ? 'light' : 'dark';
    document.querySelector('meta[name=theme-color]').content = c[0];
    all('.theme', x => x.setAttribute('aria-pressed', x === b));
  };
});

all('.shot', b => {
  b.onclick = () => {
    const i = b.querySelector('img'),
      o = big.querySelector('img');
    o.src = `site/${b.dataset.shot}.webp`;
    o.alt = i.alt;
    big.showModal();
  };
});
big.onclick = () => big.close();

const bar = () => document.getElementById('top').classList.toggle('solid', scrollY > 20);
addEventListener('scroll', bar, { passive: true });
bar();

fetch('https://api.github.com/repos/Leikora/Leikora/releases/latest')
  .then(r => (r.ok ? r.json() : Promise.reject()))
  .then(r => {
    document.getElementById('ver').textContent = 'Version ' + r.tag_name.replace(/^v/, '');
    const f = r.assets.find(a => /setup\.exe$/.test(a.name));
    if (f) all('[data-dl]', a => (a.href = f.browser_download_url));
  })
  .catch(() => {});
