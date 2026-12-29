const plate = (w, h) => {
  const c = Object.assign(document.createElement('canvas'), { width: w, height: h }),
    x = c.getContext('2d');
  x.imageSmoothingQuality = 'high';
  return [c, x];
};
const even = (n, box) => ((Math.round(n) - box) % 2 ? Math.round(n) + (n > box ? 1 : -1) : Math.round(n));
const fineOf = new WeakMap(),
  inSight = new WeakSet(),
  fineQueue = [];
let fineBusy = false;

async function bicubic(img, w, h) {
  let k = 0;
  while (w << k < img.naturalWidth && (w << (k + 1)) * (h << (k + 1)) < 9e6) k++;
  await img.decode();
  let [s, x] = plate(w << k, h << k);
  x.drawImage(img, 0, 0, s.width, s.height);
  while (k-- > 0) {
    const [c, y] = plate(w << k, h << k);
    y.drawImage(s, 0, 0, c.width, c.height);
    s.width = 0;
    s = c;
  }
  return s;
}
function fineSize(e, img, box) {
  const [w, h] = box || [e.clientWidth, e.clientHeight].map(n => Math.round(n * devicePixelRatio)),
    fit = getComputedStyle(e).objectFit,
    W = img.naturalWidth,
    H = img.naturalHeight;
  if (!w || !h || !W || !H) return;
  if (!['cover', 'contain'].includes(fit)) return W > w * 1.02 && [w, h];
  const s = Math[fit === 'cover' ? 'max' : 'min'](w / W, h / H);
  if (s > 0.98) return;
  return w / W === s ? [w, Math.max(1, even(H * s, h))] : [Math.max(1, even(W * s, w)), h];
}
async function finish(e, box) {
  const img = fineOf.get(e) || e,
    size = e.isConnected && fineSize(e, img, box);
  if (!size || size[0] * size[1] > 1.5e6) return e !== img && back(e, img);
  if (e !== img && e.width === size[0] && e.height === size[1]) return;
  const art = await bicubic(img, ...size).catch(() => null);
  if (!art || !e.isConnected) return;
  if (e !== img) {
    [e.width, e.height] = size;
    e.getContext('2d').drawImage(art, 0, 0);
    return;
  }
  const [c, x] = plate(...size),
    wide = img.getBoundingClientRect().width,
    own = img.clientWidth;
  x.drawImage(art, 0, 0);
  c.className = `${img.className} fine`.trim();
  c.style.cssText = img.style.cssText;
  if (img.alt) {
    c.setAttribute('role', 'img');
    c.setAttribute('aria-label', img.alt);
  }
  fineOf.set(c, img);
  img.replaceWith(c);
  if (Math.abs(c.getBoundingClientRect().width - wide) > 1) c.style.width = own + 'px';
  forget(img);
  watch(c);
  inSight.add(c);
}
function back(c, img) {
  forget(c);
  if (c.isConnected) {
    c.replaceWith(img);
    watch(img);
  }
  c.width = c.height = 0;
}
async function fineRun() {
  if (fineBusy) return;
  fineBusy = true;
  for (let job; (job = fineQueue.pop());) {
    if (!inSight.has(job[0])) continue;
    await finish(...job).catch(() => {});
    await new Promise(r => setTimeout(r));
  }
  fineBusy = false;
}
const refine = (e, box) => {
  const old = fineQueue.find(j => j[0] === e);
  if (old) old[1] = box;
  else fineQueue.push([e, box]);
  fineRun();
};
const fineSeen = new IntersectionObserver(
  l => {
    for (const { target: e, isIntersecting: on } of l) {
      const img = fineOf.get(e);
      inSight[on ? 'add' : 'delete'](e);
      if (on && !img) refine(e);
      else if (!on && img && e.isConnected) back(e, img);
    }
  },
  { rootMargin: '1000px', scrollMargin: '1000px' }
);
const fineWait = new WeakMap();
const fineGrown = new ResizeObserver(l => {
  for (const r of l) {
    const b = r.devicePixelContentBoxSize[0];
    clearTimeout(fineWait.get(r.target));
    if (b.inlineSize && inSight.has(r.target))
      fineWait.set(
        r.target,
        setTimeout(() => refine(r.target, [b.inlineSize, b.blockSize]), 90)
      );
  }
});
function watch(e) {
  fineSeen.observe(e);
  fineGrown.observe(e, { box: 'device-pixel-content-box' });
}
function forget(e) {
  fineSeen.unobserve(e);
  fineGrown.unobserve(e);
  inSight.delete(e);
}
const fine = img => watch(img);
