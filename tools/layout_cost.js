/* How long the page needs to lay itself out again after one spectrum bar changes, in two lenses. */
(async function () {
  const sleep = function (ms) { return new Promise(function (r) { setTimeout(r, ms); }); };
  const out = {};
  for (const mode of ['art', 'lists', 'art']) {
    state.mode = mode; render(); await sleep(800);
    const bar = document.querySelector('#spec i');
    const runs = [];
    for (let i = 0; i < 30; i++) {
      bar.style.height = (10 + (i % 2) * 5) + 'px';
      const t = performance.now(); void document.body.offsetHeight; runs.push(performance.now() - t);
    }
    runs.sort(function (a, b) { return a - b; });
    out[mode] = { medianLayoutMs: Math.round(runs[15] * 100) / 100, elements: document.getElementsByTagName('*').length };
  }
  return JSON.stringify(out);
})()
