/* After a scan in a freshly installed app: plays one track at volume 0, reports what the page loaded from where
   (fonts above all), the version shown in the settings window, and the library. */
(async function () {
  const sleep = function (ms) { return new Promise(function (r) { setTimeout(r, ms); }); };
  const vol = document.getElementById('vol'); vol.value = '0'; vol.dispatchEvent(new Event('input'));
  state.selected = ALBUMS.filter(function (a) { return !a.untagged; })[3].id; render(); await sleep(200);
  document.querySelectorAll('.ed-album .trk')[0].click(); await sleep(1200);
  const hosts = {};
  performance.getEntriesByType('resource').forEach(function (r) { const h = new URL(r.name).host; hosts[h] = (hosts[h] || 0) + 1; });
  const fontsLoaded = Array.from(document.fonts).filter(function (f) { return f.status === 'loaded'; }).map(function (f) { return f.family + ' ' + f.weight; });
  const out = { albums: ALBUMS.length, playing: frame.status, about: document.getElementById('st-about').textContent, resourceHosts: hosts,
    fontsLoaded: fontsLoaded, mainFont: getComputedStyle(document.body).fontFamily };
  document.getElementById('play').click();
  return JSON.stringify(out);
})()
