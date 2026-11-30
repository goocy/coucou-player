/* Replaces every library folder by the one filled in below (FOLDER_PLACEHOLDER), waits for its scan, and reports the
   scan and the library's shape. Run through run_scan_js.py-like filling (see swap_folder.py). */
(async function () {
  const sleep = function (ms) { return new Promise(function (r) { setTimeout(r, ms); }); };
  const folder = FOLDER_PLACEHOLDER;
  for (const f of await invoke('folders')) { await invoke('remove_folder', { path: f }); }
  window.coucouTimings.lastScan = undefined;
  const t0 = performance.now();
  await invoke('add_folder', { path: folder });
  await loadFolders();
  while ((window.coucouTimings.lastScan === undefined || window.coucouTimings.lastScan.sub !== folder) && performance.now() - t0 < 1800000) { await sleep(500); }
  await sleep(3000);
  const s = window.coucouTimings.lastScan;
  const albums = ALBUMS;
  return JSON.stringify({ wallSeconds: (performance.now() - t0) / 1000, scan: { found: s.found, read: s.read, errors: s.errors, cover_errors: s.cover_errors, unreadable: s.unreadable.length, seconds: s.seconds, cancelled: s.cancelled },
    albums: albums.length, untagged: albums.filter(function (a) { return a.untagged; }).length, singleTrack: albums.filter(function (a) { return a.tracks.length === 1; }).length,
    multiDisc: albums.filter(function (a) { return a.tracks.some(function (t) { return t.pos.indexOf('-') !== -1; }); }).length,
    withCover: albums.filter(function (a) { return a.image !== null; }).length, noYear: albums.filter(function (a) { return a.year === 0; }).length,
    various: albums.filter(function (a) { return a.artist === 'Various'; }).length });
})()
