/* Takes the library folder out and adds it again, then stops the scan shortly after it starts. Returns the summary. */
(async function () {
  const sleep = function (ms) { return new Promise(function (r) { setTimeout(r, ms); }); };
  const path = FOLDERS[0];
  await invoke('remove_folder', { path: path });
  window.coucouTimings.lastScan = undefined;
  await invoke('add_folder', { path: path });
  await sleep(350);
  await invoke('cancel_scan');
  const t0 = performance.now();
  while (window.coucouTimings.lastScan === undefined && performance.now() - t0 < 60000) { await sleep(100); }
  await sleep(1500);
  const s = window.coucouTimings.lastScan;
  return JSON.stringify({ cancelled: s.cancelled, read: s.read, found: s.found, albumsNow: ALBUMS.length, message: document.getElementById('scanmsg').textContent,
    pending: (await invoke('get_settings')).scan_pending });
})()
