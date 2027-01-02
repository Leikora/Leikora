const BUSY = { at: -1e9 };
for (const n of ['wheel', 'scroll', 'keydown', 'pointerdown', 'input'])
  addEventListener(n, () => (BUSY.at = performance.now()), { capture: true, passive: true });
const quiet = async ms => {
  for (let left; (left = BUSY.at + ms - performance.now()) > 0;) await new Promise(f => setTimeout(f, Math.max(16, left)));
};
const idle = (wait = 2000) => new Promise(f => (window.requestIdleCallback ? requestIdleCallback(f, { timeout: wait }) : setTimeout(f, 50)));

function roll(scroller, box, items, make, near = 1100) {
  const n = items.length;
  let cols = 1,
    step = 1,
    gap = 0,
    from = -1,
    to = -1,
    frame;
  const above = () => box.getBoundingClientRect().top - scroller.getBoundingClientRect().top + scroller.scrollTop;
  const measure = () => {
    if (!n || !box.isConnected) return;
    if (!box.firstElementChild) box.append(make(items[0]));
    const s = getComputedStyle(box),
      y = scroller.scrollTop - above(),
      old = [cols, step];
    cols = s.display === 'grid' ? s.gridTemplateColumns.split(' ').length : 1;
    gap = parseFloat(s.rowGap) || 0;
    step = box.firstElementChild.getBoundingClientRect().height + gap || 1;
    if (from >= 0 && y > 0 && (cols !== old[0] || step !== old[1])) {
      const at = Math.floor((Math.floor(y / old[1]) * old[0]) / cols) * step + (y % old[1]);
      box.style.paddingBottom = Math.ceil(n / cols) * step + 'px';
      scroller.scrollTop = above() + at;
    }
    from = -1;
    fill();
  };
  const fill = () => {
    frame = 0;
    if (!box.isConnected) return;
    const rows = Math.ceil(n / cols),
      y = scroller.scrollTop - above(),
      a = Math.min(Math.max(0, Math.floor((y - near) / step)), Math.max(0, rows - 1)),
      b = Math.max(a + 1, Math.min(rows, Math.ceil((y + scroller.clientHeight + near) / step)));
    if (a === from && b === to) return;
    [from, to] = [a, b];
    const want = items.slice(a * cols, b * cols).map(make),
      keep = new Set(want);
    for (const e of [...box.children]) if (!keep.has(e)) e.remove();
    want.forEach((e, i) => box.children[i] !== e && box.insertBefore(e, box.children[i] || null));
    box.style.paddingTop = a * step + 'px';
    box.style.paddingBottom = (rows - b) * step + 'px';
  };
  const wake_ = () => (frame ||= requestAnimationFrame(fill)),
    size = new ResizeObserver(measure);
  scroller.addEventListener('scroll', wake_, { passive: true });
  measure();
  size.observe(scroller);
  return {
    show: i => (scroller.scrollTop = Math.max(0, above() + Math.floor(i / cols) * step - scroller.clientHeight / 2)) && fill(),
    end: () => {
      scroller.removeEventListener('scroll', wake_);
      size.disconnect();
      cancelAnimationFrame(frame);
    },
  };
}
