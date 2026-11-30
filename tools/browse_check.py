"""Checks browsing features in the running app through its DevTools port, with real mouse and key events: popups closing, grid captions, the year link, rating by clicking the stars, the ruler in the grid, and the sort and group dropdown. Prints what it saw; an assertion stops it where a check fails.
The volume is set to 0 first. Usage: python browse_check.py <port> [part ...]  (parts: popups captions year rate ruler order)"""
import json
import sys
import time

from cdp import Page

port = int(sys.argv[1])
parts = sys.argv[2:] if len(sys.argv) > 2 else ['popups', 'captions', 'year', 'rate', 'ruler', 'order']
p = Page(port)


def ev(js):
    return p.eval(js)


def centre(selector, index=0):
    r = ev('(function(){const e=document.querySelectorAll(%s)[%d]; if(!e) return null; const b=e.getBoundingClientRect(); return [b.left+b.width/2, b.top+b.height/2, b.width, b.height];})()' % (json.dumps(selector), index))
    assert r is not None, 'no element ' + selector
    return r


def click(x, y):
    p.click(x, y)
    time.sleep(0.25)


def click_on(selector, index=0, dx=0.0):
    c = centre(selector, index)
    click(c[0] + dx * c[2] / 2, c[1])


def hidden(id_):
    return ev('document.getElementById(%s).hidden' % json.dumps(id_))


def settings_shut():
    # since 0.5.1 the settings slide up for 0.6 s before they are hidden; whether they are open is settingsOpen
    return not ev('settingsOpen')


ev("state.volume = 0; state.muted = false; applyVolume(); $('vol').value = '0'; setPlaying(false); state.full = null; state.filter = null; render(); 'ok'")


def popups():
    # the settings: open with its button, close by a press outside, by Esc, by its button again
    for how in ['outside', 'cover', 'escape', 'button']:
        ev("state.mode = 'art'; state.grid.on = false; render(); 'ok'")
        click_on('#stbtn')
        assert not settings_shut(), 'settings open'
        time.sleep(0.7)   # since 0.5.1 the settings slide down for 0.6 s, pushing the areas down
        if how == 'outside':
            click_on('#modename')
        elif how == 'cover':
            before = ev('state.selected')
            click_on('.cov.sel')  # the cover in the middle: a click on it selects it again
            n = ev('document.querySelectorAll(".cov").length')
            # a cover beside the middle one: the press closes the settings and the click selects that cover
            idx = ev('Array.from(document.querySelectorAll(".cov")).findIndex(function(c){return c.classList.contains("sel");})')
            assert n > idx + 1
            click_on('#stbtn')
            assert not settings_shut()
            time.sleep(0.7)
            c = ev('(function(){const s=document.querySelector(".cov.sel").getBoundingClientRect(); return [s.right + 40, s.top + s.height/2];})()')
            click(c[0], c[1])
            assert ev('state.selected') != before, 'the click beside also selected a cover'
        elif how == 'escape':
            p.key('Escape')
            time.sleep(0.2)
        else:
            click_on('#stbtn')
        print('settings closed by', how, ':', settings_shut())
        assert settings_shut()
        time.sleep(0.7)
    # a press inside the settings keeps them open
    click_on('#stbtn')
    time.sleep(0.7)
    click_on('#st b')
    print('settings stay open on a press inside:', not settings_shut())
    assert not settings_shut()
    # the Discogs window: the settings button while it is open swaps the two
    click_on('#dgbtn')
    print('Discogs open, settings closed:', not hidden('dg'), settings_shut())
    assert not hidden('dg') and settings_shut()
    click_on('#dg-q')
    assert not hidden('dg'), 'a press in its search field keeps it open'
    p.key('Escape')
    time.sleep(0.2)
    print('Discogs closed by Esc from its search field:', hidden('dg'))
    assert hidden('dg')
    click_on('#dgbtn')
    click_on('#now')  # the title of what plays, in the player bar (not a button)
    print('Discogs closed by a press on the player bar:', hidden('dg'))
    assert hidden('dg')
    click_on('#dgbtn')
    click_on('#stbtn')
    print('settings button while Discogs is open: Discogs closed, settings open:', hidden('dg'), not settings_shut())
    assert hidden('dg') and not settings_shut()
    click_on('#stbtn')
    assert settings_shut()
    time.sleep(0.8)
    print('settings hidden once slid up:', hidden('st'))
    assert hidden('st')


def captions():
    ev("state.mode = 'art'; state.order = {sort:'year', group:null, desc:false}; state.grid.on = true; state.grid.captions = false; state.grid.size = 150; render(); 'ok'")
    assert ev('document.querySelectorAll(".gcap").length') == 0
    click_on('.corner .cbtn', 0)  # the first corner button in the grid: captions
    caps = ev('[state.grid.captions, document.querySelectorAll(".gcap").length, document.querySelectorAll(".gcov").length]')
    print('captions after a click on their button (on, captions drawn, covers drawn):', caps)
    assert caps[0] and caps[1] == caps[2] and caps[1] > 0
    sample = ev('(function(){const s=document.querySelector(".gcov.sel")||document.querySelector(".gcov"); const i=s.querySelector(".gimg").getBoundingClientRect(); const c=s.querySelector(".gcap").getBoundingClientRect(); return {title:s.querySelector(".gcap b").textContent, artist:s.querySelector(".gcap small").textContent, img:[i.width,i.height], capTop:c.top-i.bottom, capH:c.height};})()')
    print('a captioned cell:', sample)
    # the prism still points at the selected cover's middle
    for size in [70, 150, 340]:
        # forget which cell was scrolled to, so the grid brings the selected cover into view at the new size
        ev('state.grid.size = %d; Object.keys(vlistFocused).forEach(function(k){delete vlistFocused[k];}); render(); "ok"' % size)
        time.sleep(0.3)
        d = ev('(function(){const s=document.querySelector(".gcov.sel .gimg"); if(!s) return "not drawn"; const b=s.getBoundingClientRect(); const pr=document.querySelector(".prism").getBoundingClientRect(); return Math.round((pr.left+pr.width/2)-(b.left+b.width/2));})()')
        print('size', size, 'prism minus cover middle:', d)
        assert d == 0
    # in groups (headings between the rows) the prism still points at the selected cover
    for group in ['year', 'artist']:
        ev('state.grid.size = 150; state.order = {sort:"album", group:%s, desc:false}; Object.keys(vlistFocused).forEach(function(k){delete vlistFocused[k];}); render(); "ok"' % json.dumps(group))
        time.sleep(0.3)
        d = ev('(function(){const s=document.querySelector(".gcov.sel .gimg"); if(!s) return "not drawn"; const b=s.getBoundingClientRect(); const pr=document.querySelector(".prism").getBoundingClientRect(); return Math.round((pr.left+pr.width/2)-(b.left+b.width/2));})()')
        print('grouped by', group, ': prism minus cover middle:', d)
        assert d == 0
    ev('state.grid.size = 150; state.order = {sort:"year", group:null, desc:false}; render(); "ok"')


def year():
    ev("state.mode = 'art'; state.grid.on = false; render(); 'ok'")
    a = ev('(function(){const a=album(state.selected); return [a.title, a.year];})()')
    click_on('.area.ed-album button.yr')
    r = ev('(function(){const sel=document.querySelector(".dcov.sel"); return {mode: state.mode, selectedDrawn: sel!==null, frontDecade: timeLast, spot: document.querySelector(".spot small").textContent};})()')
    print('year link of', a, '->', r)
    assert r['mode'] == 'time' and r['selectedDrawn'] and r['frontDecade'] == a[1] // 10 * 10


def rate():
    ev("state.mode = 'lists'; state.sort = null; render(); 'ok'")
    path = ev('document.querySelectorAll(".trow.row .rate")[2].dataset.path')
    before = ev('(function(){const at=BY_PATH[%s]; return album(at.albumId).tracks[at.idx].rating;})()' % json.dumps(path))
    results = []
    # the third star's right half, its left half, the same again (clears), the fifth star's right edge
    for label, star, half in [('3 right', 3, 0.75), ('3 left', 3, 0.25), ('3 left again', 3, 0.25), ('5 right', 5, 0.95), ('1 left', 1, 0.1)]:
        r = ev('(function(){const e=Array.from(document.querySelectorAll(".trow.row .rate")).find(function(x){return x.dataset.path===%s;}); const b=e.getBoundingClientRect(); return [b.left, b.top+b.height/2, b.width];})()' % json.dumps(path))
        x = r[0] + (star - 1 + half) * r[2] / 5
        p.move(x, r[1])
        time.sleep(0.1)
        preview = ev('Array.from(Array.from(document.querySelectorAll(".trow.row .rate")).find(function(x){return x.dataset.path===%s;}).children).map(function(i){return i.className||"-";}).join("")' % json.dumps(path))
        click(x, r[1])
        time.sleep(0.3)
        page = ev('(function(){const at=BY_PATH[%s]; return album(at.albumId).tracks[at.idx].rating;})()' % json.dumps(path))
        stored = ev('invoke("library").then(function(l){for(const a of l){for(const t of a.tracks){if(t.path===%s){return [t.rating,t.plays];}}} return "missing";})' % json.dumps(path))
        results.append((label, preview, page, stored))
        print('click', label, ': preview', preview, ', page rating', page, ', database [rating, plays]', stored)
    assert [r[2] for r in results] == [60, 50, 0, 100, 10], 'ratings ' + str([r[2] for r in results])
    print('rating before the clicks:', before)
    # the album panel: the stars appear over the track while the pointer is on it
    ev("state.mode = 'art'; state.selected = ALBUMS.filter(function (a) { return playable(a) && a.tracks.length >= 6; })[5].id; render(); 'ok'")
    t = centre('.area.ed-album .trk', 1)
    p.move(t[0], t[1])
    time.sleep(0.2)
    vis = ev('getComputedStyle(document.querySelectorAll(".area.ed-album .trk")[1].querySelector(".rate")).visibility')
    r = centre('.area.ed-album .trk .rate', 1)
    tpath = ev('document.querySelectorAll(".area.ed-album .trk .rate")[1].dataset.path')
    had = ev('(function(){const at=BY_PATH[%s]; return album(at.albumId).tracks[at.idx].rating;})()' % json.dumps(tpath))
    x = r[0] - r[2] / 2 + 3.75 * r[2] / 5
    p.move(x, r[1])
    click(x, r[1])
    time.sleep(0.3)
    got = ev('(function(){const at=BY_PATH[%s]; return album(at.albumId).tracks[at.idx].rating;})()' % json.dumps(tpath))
    print('album panel: stars visible on hover:', vis, '; rating', had, ', clicked the 4th star right half ->', got)
    assert vis == 'visible' and got == (0 if had == 80 else 80)
    print('paths rated:', path, tpath)


def ruler():
    ev("state.mode = 'art'; state.grid.on = false; state.order = {sort:'year', group:null, desc:false}; render(); 'ok'")
    flow = ev('document.querySelectorAll(".ruler button").length')
    click_on('.corner .cbtn', 0)  # cover flow -> grid
    g = ev('[state.grid.on, document.querySelectorAll(".ruler.ong button").length]')
    print('ruler marks in the cover flow', flow, '; after switching to the grid (grid on, marks):', g)
    assert g[0] and g[1] == flow
    for label in ['1975', '1990', '2010']:
        i = ev('Array.from(document.querySelectorAll(".ruler button")).findIndex(function(b){return b.title==="Jump to %s";})' % label)
        assert i >= 0, 'no mark ' + label
        click_on('.ruler button', i)
        time.sleep(0.3)
        r = ev('(function(){const a=album(state.selected); const s=document.querySelector(".gcov.sel"); const pad=document.querySelector("[data-scroll=grid]"); const first=lensList().find(function(x){return yearText(x.year)==="%s";}); return {selected:[a.title,a.year], firstOfYear: first.id===a.id, coverTopInView: s ? Math.round(s.getBoundingClientRect().top - pad.getBoundingClientRect().top) : null};})()' % label)
        print('ruler', label, '->', r)
        assert r['selected'][1] == int(label) and r['firstOfYear'] and r['coverTopInView'] is not None and 0 <= r['coverTopInView'] < 60


def order():
    ev("state.mode = 'art'; state.grid.on = false; state.order = {sort:'year', group:null, desc:false}; state.orderMenu = false; render(); 'ok'")
    lib = ev('lensList().map(function(a){return a.id;}).join(",") === visible().map(function(a){return a.id;}).join(",")')
    print('sorted by year, rising, no groups: same order as the library:', lib)
    assert lib
    click_on('.obtn')
    assert ev('state.orderMenu && document.querySelector(".omenu") !== null'), 'the dropdown opens'
    shot = 'order_menu.png'
    data = p.call('Page.captureScreenshot', format='png')['data']
    import base64
    with open(shot, 'wb') as f:
        f.write(base64.b64decode(data))
    print('screenshot of the open dropdown:', shot)
    # sort by artist: a click on the left box of the Artist row; the dropdown stays open
    click_on('.omenu .ob', 2)
    r = ev('[state.order.sort, state.orderMenu, lensList().slice(0,4).map(function(a){return a.artist;})]')
    print('sort by artist (sort, dropdown still open, first artists):', r)
    assert r[0] == 'artist' and r[1]
    ok = ev('(function(){const l=lensList(); for(let i=1;i<l.length;i++){if(collator.compare(l[i-1].artist,l[i].artist)>0) return [i,l[i-1].artist,l[i].artist];} return true;})()')
    assert ok is True, 'artists in order: ' + str(ok)
    # falling
    click_on('.omenu .of .ob', 1)
    r = ev('[state.order.desc, lensList().slice(0,3).map(function(a){return a.artist;})]')
    print('falling:', r)
    assert r[0]
    # group by year (right box of the Year row), sorted by artist within, falling
    click_on('.omenu .ob', 5)
    r = ev('(function(){const g=groupsOf(lensList()); return [state.order, g.length, g.slice(0,3).map(function(x){return x.label+" ("+x.count+")";}), lensList().slice(0,3).map(function(a){return a.year+" "+a.artist;})];})()')
    print('group by year, sort by artist, falling:', r)
    assert r[0]['group'] == 'year'
    ok = ev('(function(){const l=lensList(); for(let i=1;i<l.length;i++){const a=l[i-1],b=l[i]; const ya=yearValue(a), yb=yearValue(b); if(cmpValues(false,ya,yb,-1)>0) return ["year",i]; if(ya===yb && collator.compare(a.artist,b.artist)<0) return ["artist",i,a.artist,b.artist];} return true;})()')
    assert ok is True, 'groups and order within: ' + str(ok)
    # Esc closes the dropdown
    p.key('Escape')
    time.sleep(0.2)
    assert not ev('state.orderMenu'), 'Esc closes the dropdown'
    # the ruler of the cover flow labels the groups
    rl = ev('[document.querySelectorAll(".ruler button").length, document.querySelector(".ruler button.on").title, document.querySelectorAll(".ruler .mj").length]')
    print('cover flow ruler grouped by year (marks, mark of the record in the middle, labelled decades):', rl)
    # the grid: a heading per group in view
    ev("state.grid.on = true; render(); 'ok'")
    time.sleep(0.3)
    h = ev('Array.from(document.querySelectorAll(".ghead")).slice(0,4).map(function(x){return x.textContent;})')
    print('grid headings in view:', h)
    assert len(h) > 0
    # the arrow keys walk the lens's order
    ev("state.grid.on = false; render(); 'ok'")
    before = ev('lensList().findIndex(function(a){return a.id===state.selected;})')
    p.key('ArrowRight')
    time.sleep(0.2)
    after = ev('lensList().findIndex(function(a){return a.id===state.selected;})')
    print('ArrowRight: place in the order', before, '->', after)
    assert after == before + 1
    # date added, grouped by month
    ev("state.order = {sort:'added', group:'added', desc:true}; state.grid.on = true; render(); 'ok'")
    time.sleep(0.3)
    h = ev('[groupsOf(lensList()).map(function(x){return x.label+" ("+x.count+")";}).slice(0,5), Array.from(document.querySelectorAll(".ghead")).slice(0,2).map(function(x){return x.textContent;})]')
    print('date added, grouped by month, falling:', h)
    # an outside click closes the dropdown
    click_on('.obtn')
    click_on('#modename')
    assert not ev('state.orderMenu'), 'a click outside closes the dropdown'
    print('a click outside closes the dropdown: True')


for part in parts:
    print('==', part)
    {'popups': popups, 'captions': captions, 'year': year, 'rate': rate, 'ruler': ruler, 'order': order}[part]()
print('all checks passed:', ' '.join(parts))
