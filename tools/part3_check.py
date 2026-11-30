"""Checks playlists, labels, dates, and Discogs token handling in the running app through its DevTools port, with real mouse and key events where a person would use them: the Playlists editor (save, replace, load, play by double click, rename, delete, the .m3u import with the file dialog stubbed to given files), the label line in the album panel, the date added, and the + Discogs window without a token. Prints what it saw; an assertion stops it where a check fails.
The volume is set to 0 first. Usage: python part3_check.py <port> <part> [args]
  parts: playlists | m3u <file>... | labels | dates | discogs-notoken"""
import json
import sys
import time

from cdp import Page

port = int(sys.argv[1])
part = sys.argv[2]
p = Page(port)


def ev(js):
    return p.eval(js)


def centre(selector, index=0):
    r = ev('(function(){const e=document.querySelectorAll(%s)[%d]; if(!e) return null; const b=e.getBoundingClientRect(); return [b.left+b.width/2, b.top+b.height/2, b.width, b.height];})()' % (json.dumps(selector), index))
    assert r is not None, 'no element ' + selector
    return r


def click(x, y, count=1):
    for t in ('mousePressed', 'mouseReleased'):
        p.call('Input.dispatchMouseEvent', type=t, x=x, y=y, button='left', clickCount=count)
    time.sleep(0.3)


def click_on(selector, index=0):
    c = centre(selector, index)
    click(c[0], c[1])


def double_click_on(selector, index=0):
    c = centre(selector, index)
    click(c[0], c[1], 1)
    click(c[0], c[1], 2)


def hover(selector, index=0):
    c = centre(selector, index)
    p.move(c[0], c[1])
    time.sleep(0.2)


def type_text(text):
    p.call('Input.insertText', text=text)
    time.sleep(0.2)


def key(code, vk):
    for t in ('keyDown', 'keyUp'):
        p.call('Input.dispatchKeyEvent', type=t, code=code, key=code, windowsVirtualKeyCode=vk)
    time.sleep(0.4)


def wait(js, seconds=10):
    end = time.time() + seconds
    while time.time() < end:
        if ev(js):
            return
        time.sleep(0.1)
    raise AssertionError('timed out waiting for ' + js)


ev("state.volume = 0; state.muted = false; applyVolume(); $('vol').value = '0'; setPlaying(false); state.full = null; state.filter = null; render(); 'ok'")
assert ev('state.volume') == 0


def playlists_area():
    # the sketch's layout has the Playlists editor; put it back so the check sees it where Coucou will
    ev("state.layout = defaultLayout(); render(); 'ok'")
    assert ev("document.querySelector('.area.ed-playlists') !== null"), 'the Playlists editor is in the layout'


def names():
    return ev('PL.list.map(function (x) { return x.name + ":" + x.entries + ":" + x.missing; })')


def queue_paths():
    return ev('state.queue.map(function (q) { return trackOf(q).path; })')


if part == 'playlists':
    playlists_area()
    for n in ev('PL.list.map(function (x) { return x.id; })'):
        ev('invoke("delete_playlist", { id: %d })' % n)
    ev("loadPlaylists().then(render).then(function(){return 'ok';})")
    # the playlist: two albums, the first and the tenth playable ones
    ev("(function(){ const a = ALBUMS.filter(playable); ACTIONS.playTrack({ id: a[0].id, idx: '0' }); setPlaying(false); ACTIONS.enqueue({ id: a[9].id }); render(); return state.queue.length; })()")
    first = queue_paths()
    print('playlist of', len(first), 'entries')
    # save it with a typed name and Enter
    click_on('.ed-playlists [data-a="plSaveStart"]')
    assert ev("document.activeElement !== null && document.activeElement.classList.contains('plname')"), 'the name field has the typing'
    type_text('Test one')
    assert ev("document.querySelector('.plgo').textContent") == 'Save'
    key('Enter', 13)
    wait("PL.edit === null && PL.list.length === 1")
    print('saved:', names(), '|', ev('PL.msg'))
    # change the playlist and save under the same name: the button offers Replace
    ev("(function(){ const a = ALBUMS.filter(playable); ACTIONS.enqueue({ id: a[20].id }); render(); return state.queue.length; })()")
    second = queue_paths()
    click_on('.ed-playlists [data-a="plSaveStart"]')
    type_text('Test one')
    assert ev("document.querySelector('.plgo').textContent") == 'Replace', 'a name in use offers Replace'
    click_on('.plgo')
    wait("PL.edit === null && PL.list[0].entries === %d" % len(second))
    print('replaced:', names(), '|', ev('PL.msg'))
    # a second one under another name, from a one-album playlist
    ev("(function(){ const a = ALBUMS.filter(playable); ACTIONS.playTrack({ id: a[5].id, idx: '0' }); setPlaying(false); render(); return 'ok'; })()")
    third = queue_paths()
    click_on('.ed-playlists [data-a="plSaveStart"]')
    type_text('Another')
    key('Enter', 13)
    wait("PL.list.length === 2")
    print('two saved:', names())
    # Esc in the field cancels without saving
    click_on('.ed-playlists [data-a="plSaveStart"]')
    type_text('Not kept')
    key('Escape', 27)
    assert ev('PL.edit === null && PL.list.length === 2'), 'Esc cancels'
    # load without playing: hover the row, click "load"
    idx = ev("PL.list.findIndex(function (x) { return x.name === 'Test one'; })")
    hover('.ed-playlists .plrow', idx)
    click_on('.ed-playlists .plrow [data-a="plLoad"]', idx)
    wait("state.queue.length === %d" % len(second))
    assert queue_paths() == second, 'load puts the saved entries into the playlist in order'
    assert ev('state.playing') is False
    print('loaded without playing:', len(second), 'entries |', ev('PL.msg'))
    # a single click only picks; a double click plays the other one
    idx2 = ev("PL.list.findIndex(function (x) { return x.name === 'Another'; })")
    click_on('.ed-playlists .plrow .li', idx2)
    assert ev('PL.pick') == ev('PL.list[%d].id' % idx2) and queue_paths() == second, 'one click only picks'
    double_click_on('.ed-playlists .plrow .li', idx2)
    wait("state.playing === true && state.queue.length === %d" % len(third))
    assert queue_paths() == third
    time.sleep(1.5)
    st = ev('frame.status')
    print('double click plays: page playing', ev('state.playing'), '| player entry', st['entry'], 'page entry', ev('state.queue[state.qi].id'), '| volume', ev('state.volume'))
    ev("setPlaying(false); render(); 'ok'")
    # rename with ✎, typing replaces the selected name
    idx = ev("PL.list.findIndex(function (x) { return x.name === 'Another'; })")
    hover('.ed-playlists .plrow', idx)
    click_on('.ed-playlists .plrow [data-a="plRenameStart"]', idx)
    ev("(function(){ const f = document.querySelector('.plname'); f.select(); return 'ok'; })()")
    type_text('Renamed')
    assert ev("document.querySelector('.plgo').textContent") == 'Rename'
    key('Enter', 13)
    wait("PL.list.some(function (x) { return x.name === 'Renamed'; })")
    print('renamed:', names())
    # rename onto a name in use is refused
    idx = ev("PL.list.findIndex(function (x) { return x.name === 'Renamed'; })")
    hover('.ed-playlists .plrow', idx)
    click_on('.ed-playlists .plrow [data-a="plRenameStart"]', idx)
    ev("(function(){ const f = document.querySelector('.plname'); f.select(); return 'ok'; })()")
    type_text('Test one')
    key('Enter', 13)
    time.sleep(0.5)
    print('rename onto a used name:', ev('PL.msg'), '|', names())
    key('Escape', 27)
    # delete asks first; Keep keeps, Delete deletes
    idx = ev("PL.list.findIndex(function (x) { return x.name === 'Renamed'; })")
    hover('.ed-playlists .plrow', idx)
    click_on('.ed-playlists .plrow [data-a="plAskDelete"]', idx)
    assert ev("document.querySelector('.plrow.conf') !== null")
    click_on('.plrow.conf [data-a="plKeep"]')
    assert ev('PL.list.length') == 2
    hover('.ed-playlists .plrow', idx)
    click_on('.ed-playlists .plrow [data-a="plAskDelete"]', idx)
    click_on('.plrow.conf [data-a="plDelete"]')
    wait('PL.list.length === 1')
    print('deleted:', names(), '|', ev('PL.msg'))
    # the database holds it: read back through the command
    pid = ev('PL.list[0].id')
    assert ev('invoke("playlist_entries", { id: %d })' % pid) == second
    print('database entries equal the saved playlist:', len(second))
elif part == 'm3u':
    playlists_area()
    files = sys.argv[3:]
    ev("(function(){ window.realInvoke = invoke; invoke = function (cmd, args) { return cmd === 'pick_m3u' ? Promise.resolve(%s) : window.realInvoke(cmd, args); }; return 'ok'; })()" % json.dumps(files))
    try:
        click_on('.ed-playlists [data-a="plImport"]')
        wait('window.coucouTimings.lastM3u !== undefined && window.coucouTimings.lastM3u.length === %d' % len(files), 30)
    finally:
        ev("(function(){ invoke = window.realInvoke; return 'ok'; })()")
    for d in ev('window.coucouTimings.lastM3u'):
        if d['error'] is not None:
            print(d['file'], '-> refused:', d['error'])
        else:
            r = d['report']
            print(r['name'], '->', r['entries'], 'entries,', r['matched'], 'found,', len(r['unmatched']), 'not', '(' + r['encoding'] + ')', [u.split(':')[0] for u in r['unmatched']])
    print('saved:', names())
    print('report text:', ev("document.querySelector('.plreport').innerText")[:600])
elif part == 'labels':
    out = ev("""(function(){
      const lib = ALBUMS.filter(function (a) { return !a.added; });
      const withLabel = lib.filter(function (a) { return a.labels.length > 0; });
      const a = withLabel.find(function (x) { return x.catalogs.length > 0; }) || withLabel[0];
      state.mode = 'art'; state.selected = a.id; render();
      const line = document.querySelector('.area.ed-album .allabel');
      const none = lib.find(function (x) { return x.labels.length === 0 && x.catalogs.length === 0; });
      return { albums: lib.length, withLabel: withLabel.length, withCatalog: lib.filter(function (x) { return x.catalogs.length > 0; }).length,
        shown: line === null ? null : line.textContent, title: a.title, noneShows: (function(){ state.selected = none.id; render(); return document.querySelector('.area.ed-album .allabel'); })() };
    })()""")
    print(json.dumps(out, ensure_ascii=False))
elif part == 'dates':
    out = ev("""(function(){
      const lib = ALBUMS.filter(function (a) { return !a.added; });
      const months = {};
      lib.forEach(function (a) { const k = a.dateAdded === null ? 'none' : monthText(monthOf(a.dateAdded)); months[k] = (months[k] || 0) + 1; });
      state.mode = 'art'; state.order = { sort: 'added', group: 'added', desc: true }; state.grid.on = true; render();
      const heads = Array.from(document.querySelectorAll('.ghead')).map(function (h) { return h.textContent; });
      return { albums: lib.length, undated: lib.filter(function (a) { return a.dateAdded === null; }).length, groups: Object.keys(months).length, months: months, headsInView: heads };
    })()""")
    print(json.dumps(out, ensure_ascii=False))
elif part == 'discogs-notoken':
    ev("localStorage.removeItem(TOKEN_KEY); $('dg-token').value = ''; dg.status = ''; $('dg').hidden = true; openSettings(false); render(); 'ok'")
    click_on('#dgbtn')
    print('window opened without a token:', ev("$('dg-need').hidden ? '(no hint shown)' : $('dg-need').textContent"))
    ev("$('dg-q').value = 'Kraftwerk'; 'ok'")
    click_on('#dg-form button')
    time.sleep(0.5)
    print('search without a token:', ev("$('dg-status').textContent"))
    key('Escape', 27)
else:
    raise SystemExit(__doc__)
