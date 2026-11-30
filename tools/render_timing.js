/* How long one redraw takes in each lens with the current library, and how many covers the shelf draws. */
(async function () {
  const sleep = function (ms) { return new Promise(function (r) { setTimeout(r, ms); }); };
  const out = { albums: ALBUMS.length, timings: window.coucouTimings };
  for (const mode of ['art', 'time', 'groups', 'people', 'lists']) {
    state.mode = mode; state.focus = null;
    const runs = [];
    for (let i = 0; i < 5; i++) { const t = performance.now(); render(); runs.push(performance.now() - t); await sleep(50); }
    runs.sort(function (a, b) { return a - b; });
    out[mode] = { medianRenderMs: Math.round(runs[2] * 10) / 10, elements: document.getElementById('main').getElementsByTagName('*').length, covers: document.querySelectorAll('.cov').length };
  }
  state.mode = 'art'; render();
  return out;
})()
