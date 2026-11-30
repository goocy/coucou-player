/* Waits until a scan has finished and the library is shown, then reports the scan and the start-up timings. */
(async function () {
  const sleep = function (ms) { return new Promise(function (r) { setTimeout(r, ms); }); };
  const t0 = performance.now();
  while ((window.coucouTimings.lastScan === undefined || state === null) && performance.now() - t0 < 600000) { await sleep(250); }
  await sleep(1500);
  return JSON.stringify({ waitedS: (performance.now() - t0) / 1000, albums: ALBUMS.length, tracks: ALBUMS.reduce(function (n, a) { return n + a.tracks.length; }, 0),
    scan: window.coucouTimings.lastScan, timings: window.coucouTimings, message: document.getElementById('scanmsg').textContent });
})()
