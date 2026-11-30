/* How long one redraw of the art lens takes (cover flow and grid), in the arrangements listed in window.browseTimingConfigs,
   which an eval sets first: [{ name, grid: { on, size, captions? }, order?: { sort, group, desc } }]. For each: the median of
   15 redraws of render() alone, and of render() up to the second animation frame after it (style, layout and paint
   included), with the album in the middle of the library selected. */
(async function () {
  const sleep = function (ms) { return new Promise(function (r) { setTimeout(r, ms); }); };
  const frame = function () { return new Promise(function (r) { requestAnimationFrame(function () { requestAnimationFrame(r); }); }); };
  const configs = window.browseTimingConfigs;
  if (!Array.isArray(configs)) { throw new Error('set window.browseTimingConfigs first'); }
  const median = function (xs) { const s = xs.slice().sort(function (a, b) { return a - b; }); return Math.round(s[Math.floor(s.length / 2)] * 10) / 10; };
  state.mode = 'art'; state.filter = null; state.full = null; state.focus = null;
  state.selected = ALBUMS[Math.floor(ALBUMS.length / 2)].id;
  const out = { albums: ALBUMS.length, window: [window.innerWidth, window.innerHeight] };
  for (const c of configs) {
    Object.assign(state.grid, c.grid);
    if (c.order !== undefined) { state.order = c.order; }
    render(); await sleep(400);
    const js = []; const painted = [];
    for (let i = 0; i < 15; i++) {
      let t = performance.now(); render(); js.push(performance.now() - t);
      await sleep(80);
      t = performance.now(); render(); await frame(); painted.push(performance.now() - t);
      await sleep(80);
    }
    out[c.name] = { renderMs: median(js), toPaintMs: median(painted), covers: document.querySelectorAll('.cov, .gcov').length,
      headings: document.querySelectorAll('.ghead').length, rulerMarks: document.querySelectorAll('.ruler button').length };
  }
  return out;
})()
