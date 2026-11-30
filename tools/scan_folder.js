/* Runs the Folder… button's code with the folder given here instead of the one a person would pick in the dialog.
   Used through cdp.py evalfile after the folder path has been filled in below. */
(async function () {
  const folder = FOLDER_PLACEHOLDER;
  const real = invoke;
  invoke = function (cmd, args) { return cmd === 'pick_folder' ? Promise.resolve(folder) : real(cmd, args); };
  try { await chooseFolder(); } finally { invoke = real; }
  return JSON.stringify({ albums: ALBUMS.length, scan: window.coucouTimings.lastScan, palettesMs: window.coucouTimings.palettesMs, message: document.getElementById('scanmsg').textContent,
    shelf: Array.from(document.querySelectorAll('.cov')).slice(0, 8).map(function (b) { return b.title; }) });
})()
