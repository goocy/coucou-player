/* Step 2 playlist test, through the interface's own controls (volume 0): "+ playlist", track click, dragging an entry,
   taking one out, and the change of track following the edited order. Returns a log. */
(async function () {
  const sleep = function (ms) { return new Promise(function (r) { setTimeout(r, ms); }); };
  const log = [];
  const titles = function () { return state.queue.map(function (q) { return trackOf(q).title; }); };
  const st = function () { const s = frame.status; return 'playing entry ' + s.entry + ' at ' + s.pos.toFixed(2) + ' s, qi=' + state.qi + ' (' + trackOf(state.queue[state.qi]).title + '), underruns=' + s.underruns + ', error=' + s.error; };
  const vol = document.getElementById('vol'); vol.value = '0'; vol.dispatchEvent(new Event('input'));
  state.mode = 'art'; render();
  const albums = ALBUMS.filter(function (a) { return !a.untagged && a.tracks.length >= 8; }).slice(0, 2);
  /* select the first album and play its first track */
  state.selected = albums[0].id; render(); await sleep(200);
  document.querySelectorAll('.ed-album .trk')[0].click(); await sleep(800);
  log.push('after clicking track 1 of ' + albums[0].title + ': queue ' + state.queue.length + ', ' + st());
  /* add the second album with its "+ playlist" button */
  state.selected = albums[1].id; render(); await sleep(200);
  document.querySelector('.ed-album .qadd').click(); await sleep(300);
  log.push('after + playlist: queue ' + state.queue.length + ' entries');
  /* drag the 12th entry (second album, track 2) onto entry 2 by real drag events on the playlist rows */
  const fire = function (el, type, dt) { el.dispatchEvent(new DragEvent(type, { bubbles: true, cancelable: true, dataTransfer: dt })); };
  const rowAt = function (i) { const body = document.querySelector('.ed-queue .body'); body.scrollTop = Math.max(0, i * 36 - 40); fillVlists(); return document.querySelector('.qrow[data-q="' + i + '"]'); };
  const dt = new DataTransfer();
  const src = rowAt(11); const moved = trackOf(state.queue[11]).title; fire(src, 'dragstart', dt);
  const dst = rowAt(1); fire(dst, 'dragover', dt); fire(dst, 'drop', dt); fire(src, 'dragend', dt); await sleep(300);
  log.push('dragged "' + moved + '" onto entry 2: order now ' + titles().slice(0, 4).join(' | ') + ' …');
  /* take the 3rd entry out with its ✕ */
  const out = trackOf(state.queue[2]).title;
  rowAt(2).querySelector('.qx').click(); await sleep(300);
  log.push('took out "' + out + '": queue ' + state.queue.length + ', order ' + titles().slice(0, 4).join(' | ') + ' …');
  /* seek near the end of the playing track: the player must go on to the entry that now follows it */
  const expectNext = trackOf(state.queue[state.qi + 1]).title;
  const seek = document.getElementById('seek'); const box = seek.getBoundingClientRect();
  seek.dispatchEvent(new MouseEvent('click', { bubbles: true, clientX: box.left + box.width * 0.85, clientY: box.top + 2 })); await sleep(1500);
  log.push('after seeking to 85 % and waiting: ' + st() + '; expected next "' + expectNext + '"');
  /* click twice on a cover in the shelf plays its album */
  const third = ALBUMS.filter(function (a) { return !a.untagged; })[5];
  state.selected = third.id; render(); await sleep(200);
  const cov = document.querySelector('.cov[data-id="' + third.id + '"]'); cov.click(); await sleep(120); document.querySelector('.cov[data-id="' + third.id + '"]').click(); await sleep(800);
  log.push('after clicking the cover of ' + third.title + ' twice: queue ' + state.queue.length + ', ' + st());
  saveState(); await sleep(300);
  const saved = await invoke('get_settings');
  log.push('saved playlist: ' + JSON.parse(saved.playlist).paths.length + ' paths, qi ' + JSON.parse(saved.playlist).qi + '; saved ui keys: ' + Object.keys(JSON.parse(saved.ui)).join(','));
  document.getElementById('play').click(); await sleep(200);
  return log;
})()
