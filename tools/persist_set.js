/* Puts the app into a distinctive state to check what survives a restart; returns that state for comparison. */
(async function () {
  const sleep = function (ms) { return new Promise(function (r) { setTimeout(r, ms); }); };
  const a = ALBUMS.filter(function (x) { return !x.untagged && x.tracks.length >= 10; });
  state.queue = albumQueue(a[3]).concat(albumQueue(a[4])); state.qi = 12; loadTrack();
  state.pos = 1.5;
  state.mode = 'time'; state.colour = { mode: 'selected', bg: 120, accent: 300 }; state.timeFront = 'oldest'; state.loop = false; state.scope = true;
  state.layout = defaultLayout();
  state.layout.sizes = [2.2, 6.0, 1.8];
  ACTIONS.splitArea({ id: String(state.layout.children[2].children[1].id), dir: 'row' });
  render(); saveState(); await sleep(500);
  return JSON.stringify(window.coucouPersistView());
})()
