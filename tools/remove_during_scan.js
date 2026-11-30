/* Takes the library folder out and adds it again, then takes it out once more while that scan runs. No tracks of it may
   stay or come back. Then adds it again and waits for the full scan. */
(async function () {
  const sleep = function (ms) { return new Promise(function (r) { setTimeout(r, ms); }); };
  const waitScan = async function () { const t0 = performance.now(); while (window.coucouTimings.lastScan === undefined && performance.now() - t0 < 120000) { await sleep(100); } };
  const path = FOLDERS[0];
  const log = [];
  await invoke('remove_folder', { path: path });
  window.coucouTimings.lastScan = undefined;
  await invoke('add_folder', { path: path });
  await sleep(500);
  ACTIONS.removeFolder({ path: path });
  await waitScan(); await sleep(2500);
  log.push('removed during its scan: scan cancelled=' + window.coucouTimings.lastScan.cancelled + ' read=' + window.coucouTimings.lastScan.read + '; albums in the library now ' + (await invoke('library')).length + ', shown ' + ALBUMS.length + ', welcome shown ' + (document.querySelector('.welcome') !== null));
  await sleep(4000);
  log.push('4 s later: albums in the library ' + (await invoke('library')).length + ', folders ' + JSON.stringify(await invoke('folders')));
  window.coucouTimings.lastScan = undefined;
  await invoke('add_folder', { path: path }); await loadFolders();
  await waitScan(); await sleep(2500);
  const s = window.coucouTimings.lastScan;
  log.push('added again: read ' + s.read + ' in ' + s.seconds.toFixed(2) + ' s, albums ' + ALBUMS.length + ', state ' + (state !== null));
  return log;
})()
