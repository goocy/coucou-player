/* Exercises the player through the interface's own controls: track click, play/pause, seek, and the change of track
   in the Gapless Test album. Volume is set to 0 first through the slider. Returns a log of what the page showed. */
(async function () {
  const sleep = function (ms) { return new Promise(function (r) { setTimeout(r, ms); }); };
  const log = [];
  const snap = function (what) {
    const s = frame.status;
    log.push(what + ': ui playing=' + state.playing + ' qi=' + state.qi + ' pos=' + state.pos.toFixed(3) + ' shown=' + document.getElementById('t0').textContent
      + ' | native index=' + s.index + ' pos=' + s.pos.toFixed(3) + ' playing=' + s.playing + ' ended=' + s.ended + ' underruns=' + s.underruns + ' error=' + s.error
      + ' | title=' + document.getElementById('now-t').textContent + ' | bars=' + frame.bins.slice(1, 19).reduce(function (m, v) { return Math.max(m, v); }, 0));
  };
  const vol = document.getElementById('vol'); vol.value = '0'; vol.dispatchEvent(new Event('input'));
  const gap = ALBUMS.find(function (a) { return a.title === 'Gapless Test'; });
  document.querySelector('.cov[data-id="' + gap.id + '"]').click(); await sleep(400);
  document.querySelectorAll('.ed-album .trk')[0].click(); await sleep(1500); snap('1.5 s after clicking track 1');
  document.getElementById('play').click(); await sleep(200); const pausedAt = frame.status.pos; await sleep(1000); snap('1 s after pause (paused at ' + pausedAt.toFixed(3) + ')');
  document.getElementById('play').click(); await sleep(500); snap('0.5 s after resume');
  const seek = document.getElementById('seek'); const box = seek.getBoundingClientRect();
  seek.dispatchEvent(new MouseEvent('click', { bubbles: true, clientX: box.left + box.width * 0.8, clientY: box.top + 2 })); await sleep(300); snap('0.3 s after seeking to 80 %');
  window.coucouFrameReset();
  await sleep(1500); snap('1.8 s after the seek: past the end of track 1');
  await sleep(3000); snap('3 s later, inside track 2');
  const stats = window.coucouFrameStats();
  document.getElementById('play').click(); await sleep(200); snap('paused again');
  return { log: log, frameStatsDuringPlayback: stats };
})()
