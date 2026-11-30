"""Checks the 0.5.0 changes in the running app through its DevTools port, with real mouse and key events where a person
would use them: the People lens (Various and unknown artists last, side columns from track and featured artists, rows
by decade), the playlist's selection (Ctrl-click, Shift-click, Delete, the right-click menu), the layouts in the
settings (the four built-in ones, saving one) and the fullscreen browser (the album rising and sinking, the lone
play/pause button, up and down in the grid). Prints what it saw; an assertion stops it where a check fails. The volume
is set to 0. The settings it saves (a layout) go into the app's database: run it on a test data folder.
Usage: python wave3_check.py <port> [part ...]  (parts: people playlist layouts fullscreen)"""
import json
import sys
import time

from cdp import Page

port = int(sys.argv[1])
parts = sys.argv[2:] if len(sys.argv) > 2 else ['people', 'playlist', 'layouts', 'fullscreen']
p = Page(port)
CTRL, SHIFT = 2, 8


def ev(js):
    return p.eval(js)


def centre(selector):
    r = ev('(function(){const e=document.querySelector(%s); if(!e) return null; const b=e.getBoundingClientRect(); return [b.left+b.width/2,b.top+b.height/2];})()' % json.dumps(selector))
    assert r is not None, 'no element ' + selector
    return r


def mouse(x, y, button='left', mods=0, count=1):
    p.move(x, y)
    for t in ('mousePressed', 'mouseReleased'):
        p.call('Input.dispatchMouseEvent', type=t, x=x, y=y, button=button, clickCount=count, modifiers=mods)
    time.sleep(0.3)


def click(selector, mods=0, button='left'):
    x, y = centre(selector)
    mouse(x, y, button, mods)


def key(code, vk, key_name):
    for t in ('keyDown', 'keyUp'):
        p.call('Input.dispatchKeyEvent', type=t, code=code, key=key_name, windowsVirtualKeyCode=vk)
    time.sleep(0.3)


ev("state.volume = 0; state.muted = false; applyVolume(); $('vol').value = '0'; setPlaying(false); state.full = null; state.filter = null; $('q').value = ''; applySearch(); state.layout = defaultLayout(); render(); 'ok'")

if 'people' in parts:
    ev("state.mode = 'people'; state.focus = null; render(); 'ok'")
    order = ev("(function(){const ps=allPeople(); const i=ps.findIndex(function(x){return notAPerson(x.name);}); return {n: ps.length, first: i, tail: ps.slice(i).map(function(x){return x.name;}), before: ps.slice(0, i).some(function(x){return notAPerson(x.name);})};})()")
    print('people: %d names, set apart from %d: %s' % (order['n'], order['first'], order['tail']))
    assert order['first'] > 0 and not order['before'] and len(order['tail']) > 0, 'Various and unknown artists stand last'
    ev("(function(){const sc=document.querySelector('.ed-browse [data-scroll=\"people\"]'); sc.scrollTop=sc.scrollHeight;})()")
    time.sleep(0.5)
    shown = ev("({head: Array.from(document.querySelectorAll('.ed-browse .ghead')).map(function(h){return h.textContent;}), last: Array.from(document.querySelectorAll('.ed-browse .card b')).slice(-%d).map(function(b){return b.textContent;})})" % len(order['tail']))
    print('people: heading', shown['head'], 'last cards', shown['last'])
    assert len(shown['head']) == 1 and shown['head'][0].startswith('Various and unknown artists') and shown['last'] == order['tail'], 'the set-apart names stand under their heading at the end'
    # a person's view: open one through a real click on the album panel's artist, then follow a side column
    for name in ('Within Temptation', 'Lindsey Stirling', 'Gotye'):
        span = ev("(function(){const ys=ALBUMS.filter(function(a){return closeness(a, %s)>0 && a.year!==0;}).map(function(a){return a.year;}); return Math.max.apply(null, ys)-Math.min.apply(null, ys);})()" % json.dumps(name))
        want_decades = span > 10
        ev("(function(){const a=ALBUMS.find(function(x){return x.artist===%s;}); state.selected=a.id; state.mode='art'; render();})()" % json.dumps(name))
        click('.ed-album .artbtn')
        view = ev("({focus: state.focus, rows: Array.from(document.querySelectorAll('.ed-browse .fyear')).map(function(e){return e.textContent;}), sides: Array.from(document.querySelectorAll('.ed-browse .fside button')).map(function(b){return b.innerText.split('\\n').join(' | ');}), items: document.querySelectorAll('.ed-browse .fitem').length})")
        print('person %s: years span %d, rows %s, %d records, side columns %s' % (name, span, view['rows'], view['items'], view['sides']))
        assert view['focus'] == name and len(view['sides']) > 0, 'the side columns are filled'
        assert all(r.endswith('s') for r in view['rows']) == want_decades, 'rows by decade only for a long career'
    side = ev("document.querySelector('.ed-browse .fside button b').textContent")
    click('.ed-browse .fside button')
    after = ev("({focus: state.focus, items: Array.from(document.querySelectorAll('.ed-browse .fitem')).map(function(b){return b.title;})})")
    print('side column click: %s, records %s' % (after['focus'], after['items']))
    assert after['focus'] == side and len(after['items']) > 0, 'a side person opens with their records'
    print('people: passed')

if 'layouts' in parts:
    shapes = {}
    for k in ('classic', 'browse', 'listen', 'gallery'):
        if not ev("settingsOpen"):
            click('#stbtn')
            time.sleep(0.7)   # since 0.5.1 the settings slide down for 0.6 s
        click('#st-layouts [data-key="%s"]' % k)
        shapes[k] = ev("Array.from(document.querySelectorAll('#main .area')).map(function(a){return a.className.split(' ')[1].slice(3);}).join(' ')")
        print('layout %s: %s (settings open: %s)' % (k, shapes[k], ev("settingsOpen")))
    assert shapes == {'classic': 'artists genres browse album queue related', 'browse': 'artists genres browse album',
                      'listen': 'browse album queue playlists', 'gallery': 'browse album'}, 'the built-in layouts'
    n0 = ev('state.layouts.length')
    click('#st-lname')
    p.call('Input.insertText', text='Mon écoute')
    key('Enter', 13, 'Enter')
    saved = ev("({names: state.layouts.map(function(l){return l.name;}), button: document.querySelector('#st-layouts [data-key=\"%d\"]').textContent})" % n0)
    print('saved layout:', saved)
    assert saved['names'][-1] == 'Mon écoute' and saved['button'] == 'Mon écoute', 'the layout is saved under its name'
    click('#st-layouts [data-key="classic"]')
    click('#st-layouts [data-key="%d"]' % n0)
    back = ev("Array.from(document.querySelectorAll('#main .area')).map(function(a){return a.className.split(' ')[1].slice(3);}).join(' ')")
    print('saved layout applied:', back)
    assert back == shapes['gallery'], 'the saved layout comes back as saved'
    key('Escape', 27, 'Escape')
    print('layouts: passed')

if 'playlist' in parts:
    ev("ACTIONS.preset({key: 'listen'}); state.mode = 'art'; (function(){const big=ALBUMS.filter(function(a){return playable(a) && a.tracks.length>=6;}); state.queue=albumQueue(big[10]).concat(albumQueue(big[20])).slice(0, 12); state.qi=3; setPlaying(false);})(); render(); 'ok'")
    ids = ev('state.queue.map(function(q){return q.id;})')
    row = lambda i: '.ed-queue .qrow[data-q="%d"] .li' % i
    click(row(1))
    click(row(5), CTRL)
    click(row(8), SHIFT)
    click(row(0), CTRL)
    sel = ev('state.qsel.slice()')
    print('selection after click 1, Ctrl 5, Shift 8, Ctrl 0:', sel)
    assert sel == [ids[5], ids[6], ids[7], ids[8], ids[0]], 'Ctrl and Shift select'
    key('Delete', 46, 'Delete')
    q = ev('({ids: state.queue.map(function(q){return q.id;}), cur: state.queue[state.qi].id})')
    print('after Delete:', q)
    assert q['ids'] == [ids[i] for i in (1, 2, 3, 4, 9, 10, 11)] and q['cur'] == ids[3], 'Delete takes the selection out; the current entry stays current'
    # the right-click menu on the playing entry and its neighbours, while playing (volume 0)
    x, y = centre(row(2))
    mouse(x, y, count=1)
    mouse(x, y, count=2)
    playing = ev('state.playing')
    click(row(1))
    click(row(3), SHIFT)
    click(row(2), button='right')
    menu = ev("$('ctx').hidden ? null : $('ctx').innerText")
    print('right-click menu:', menu, 'playing:', playing)
    assert playing and menu == 'Remove 3 tracks', 'the menu offers to remove the selection'
    click('#ctx button')
    q = ev('({ids: state.queue.map(function(q){return q.id;}), cur: state.queue[state.qi].id, playing: state.playing, menu: $("ctx").hidden})')
    print('after Remove:', q)
    assert q['ids'] == [ids[i] for i in (1, 9, 10, 11)] and q['cur'] == ids[9] and q['playing'] and q['menu'], 'the playing entry gone, the next one plays'
    click('#play')
    assert not ev('state.playing'), 'paused again'
    click(row(0))
    click('.ed-album .head')
    assert ev('state.qsel.length') == 0, 'a click outside lets go of the selection'
    print('playlist: passed')

if 'fullscreen' in parts:
    ev("ACTIONS.preset({key: 'classic'}); state.mode = 'art'; state.grid.on = true; state.grid.size = 150; state.order = {sort: 'year', group: null, desc: false}; setPlaying(false); render(); 'ok'")
    assert ev("document.querySelectorAll('.ed-album [data-a=\"fullToggle\"]').length") == 0, 'the album panel has no fullscreen button'
    click('.ed-browse [data-a="fullToggle"]')
    assert ev('fullBrowser()') and ev("document.getElementById('fsplay') !== null"), 'fullscreen browser with its play button'
    target = ev("(function(){const cs=Array.from(document.querySelectorAll('.area.full .gcov')).filter(function(e){const b=e.getBoundingClientRect(); return b.top>80 && b.bottom<innerHeight*0.45;}); const b=cs[2].getBoundingClientRect(); return [b.left+b.width/2, b.top+b.height/2, cs[2].title];})()")
    mouse(target[0], target[1])
    time.sleep(0.7)
    up = ev("(function(){const e=document.querySelector('.area.rise'); const b=e.getBoundingClientRect(); return {rise: rise, opacity: getComputedStyle(e).opacity, top: b.top, bottom: b.bottom, h: innerHeight, title: e.querySelector('.ttl').textContent, sel: album(state.selected).title};})()")
    print('picked %s: %s' % (target[2], up))
    assert up['rise'] and up['opacity'] == '1' and up['bottom'] <= up['h'] and up['title'] == up['sel'], 'the album panel rose with the picked album'
    p.move(5, 120)
    time.sleep(3.9)
    down = ev("({rise: rise, opacity: getComputedStyle(document.querySelector('.area.rise')).opacity})")
    print('3.9 s later:', down)
    assert not down['rise'] and down['opacity'] == '0', 'the album panel sank again'
    cols = ev("(function(){const v=VLISTS[document.querySelector('.area.full .vlist.g').dataset.v]; return Math.max.apply(null, v.layout.rows.map(function(r){return r.to-r.from;}));})()")
    i0 = ev('lensList().findIndex(function(a){return a.id===state.selected;})')
    key('ArrowDown', 40, 'ArrowDown')
    i1 = ev('lensList().findIndex(function(a){return a.id===state.selected;})')
    key('ArrowUp', 38, 'ArrowUp')
    i2 = ev('lensList().findIndex(function(a){return a.id===state.selected;})')
    print('grid of %d columns: %d, down %d, up %d; risen: %s' % (cols, i0, i1, i2, ev('rise')))
    assert i1 == i0 + cols and i2 == i0, 'up and down move one row'
    SHOWS = "(function(name){const t=document.createElement('div'); t.innerHTML=icon(name, ''); return document.getElementById('fsplay').innerHTML===t.innerHTML;})"
    click('#fsplay')
    on = ev("[state.playing, %s('pause')]" % SHOWS)
    click('#fsplay')
    off = ev("[state.playing, %s('play')]" % SHOWS)
    print('lone button: playing %s, then %s' % (on, off))
    assert on == [True, True] and off == [False, True], 'the lone button plays and pauses'
    key('Escape', 27, 'Escape')
    assert ev("state.full === null && document.querySelector('.area.rise') === null"), 'Esc leaves fullscreen'
    print('fullscreen: passed')
