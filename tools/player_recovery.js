/* The player meets a missing file, reports it, and plays the next thing it is given. Then the removal chain: with
   entries A B C D and B being decoded, B and then A are taken out; the player must go on to C. */
(async function () {
  const sleep = function (ms) { return new Promise(function (r) { setTimeout(r, ms); }); };
  const log = [];
  const vol = document.getElementById('vol'); vol.value = '0'; vol.dispatchEvent(new Event('input'));
  await invoke('play', { entries: [{ id: 900001, path: 'C:' + String.fromCharCode(92) + 'no such folder' + String.fromCharCode(92) + 'missing.mp3' }], index: 0, secs: 0, gen: 900001 });
  await sleep(400);
  log.push('missing file: ' + JSON.stringify(frame.status));
  const a = ALBUMS.filter(function (x) { return !x.untagged && x.tracks.length >= 4; })[7];
  const e = a.tracks.slice(0, 4).map(function (t, i) { return { id: 910000 + i, path: t.path }; });
  await invoke('play', { entries: e, index: 1, secs: 2.5, gen: 900002 });   /* B, half a second before its end */
  await sleep(150);
  log.push('after playing B near its end: ' + JSON.stringify(frame.status));
  await invoke('set_queue', { entries: [e[0], e[2], e[3]] });   /* B taken out */
  await invoke('set_queue', { entries: [e[2], e[3]] });         /* then A */
  await sleep(1200);
  log.push('after taking out B and A: now entry ' + frame.status.entry + ' (C is ' + e[2].id + ', D is ' + e[3].id + '), ' + JSON.stringify(frame.status));
  await invoke('pause');
  return log;
})()
