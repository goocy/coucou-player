"""Checks the 0.4.1 fixes in the running app through its DevTools port, with real mouse and key events: B03 (switching
the grid's captions keeps the selected album where it stood) and M04 (the browser's right-click menu, "Go to what's
playing", in every lens). Prints what it saw; an assertion stops it where a check fails. The volume is set to 0 and
nothing is played: the playing album is set as the playlist's current entry without starting it.
Usage: python bugfix_check.py <port> [part ...]  (parts: captions goplaying)"""
import json
import sys
import time

from cdp import Page

port = int(sys.argv[1])
parts = sys.argv[2:] if len(sys.argv) > 2 else ['captions', 'goplaying']
p = Page(port)


def ev(js):
    return p.eval(js)


def rect(selector):
    r = ev('(function(){const e=document.querySelector(%s); if(!e) return null; const b=e.getBoundingClientRect(); return [b.left,b.top,b.width,b.height];})()' % json.dumps(selector))
    assert r is not None, 'no element ' + selector
    return r


def click(x, y):
    p.click(x, y)
    time.sleep(0.35)


def right_click(x, y):
    p.move(x, y)
    for t in ('mousePressed', 'mouseReleased'):
        p.call('Input.dispatchMouseEvent', type=t, x=x, y=y, button='right', clickCount=1)
    time.sleep(0.35)


ev("state.volume = 0; state.muted = false; applyVolume(); $('vol').value = '0'; setPlaying(false); state.full = null; state.filter = null; $('q').value = ''; applySearch(); render(); 'ok'")

if 'captions' in parts:
    ev("state.mode = 'art'; state.grid.on = true; state.grid.captions = false; state.grid.size = 150; render(); 'ok'")
    time.sleep(0.5)
    SEL_OFF = "(function(){const sc=document.querySelector('[data-scroll=\"grid\"]'); const e=document.querySelector('.gcov.sel'); if(!e) return null; return Math.round(e.getBoundingClientRect().top-sc.getBoundingClientRect().top);})()"
    for frac in (0.3, 0.6, 0.85):
        ev("document.querySelector('[data-scroll=\"grid\"]').scrollTop = 1500 + %d; 'ok'" % int(frac * 1000))
        time.sleep(0.5)
        sc = rect('[data-scroll="grid"]')
        # the cover nearest to that height of the grid's view, clicked for real
        target = ev("(function(){const sc=document.querySelector('[data-scroll=\"grid\"]').getBoundingClientRect(); const want=sc.top+%f*sc.height; const cs=Array.from(document.querySelectorAll('.gcov')).filter(function(e){const b=e.getBoundingClientRect(); return b.top>=sc.top && b.bottom<=sc.bottom;}); cs.sort(function(a,b){return Math.abs(a.getBoundingClientRect().top-want)-Math.abs(b.getBoundingClientRect().top-want);}); const b=cs[0].getBoundingClientRect(); return [b.left+b.width/2,b.top+b.height/2,cs[0].title];})()" % frac)
        click(target[0], target[1])
        before = ev(SEL_OFF)
        b = rect('[data-a="captionsToggle"]')
        click(b[0] + b[2] / 2, b[1] + b[3] / 2)
        on = ev(SEL_OFF)
        caps = ev('state.grid.captions')
        b = rect('[data-a="captionsToggle"]')
        click(b[0] + b[2] / 2, b[1] + b[3] / 2)
        off = ev(SEL_OFF)
        print('captions, selection at %.2f of the view (%s): offset %s, with captions (%s) %s, without again %s' % (frac, target[2], before, caps, on, off))
        assert caps is True and before is not None and on == before and off == before, 'the selected album moved'
    print('captions: passed')

if 'goplaying' in parts:
    # the playing album: one far from the selection, its third track current, nothing played
    x = ev("(function(){const list=ALBUMS.filter(function(a){return playable(a) && a.tracks.length>=3;}); const a=list[Math.floor(list.length*0.7)]; state.queue=albumQueue(a); state.qi=2; setPlaying(false); render(); return [a.id,a.title,a.artist,a.genres];})()")
    other = ev("(function(){const list=ALBUMS.filter(function(a){return playable(a) && a.artist !== %s;}); return list[3].id;})()" % json.dumps(x[2]))
    print('playing (not started):', x)
    IN_VIEW = """(function(sel){const el=document.querySelector(sel); if(el===null) return 'not drawn'; const b=el.getBoundingClientRect();
      for (let q=el.parentElement; q!==null && q!==document.body; q=q.parentElement) { const cs=getComputedStyle(q); if (cs.overflowY==='visible' && cs.overflowX==='visible') continue;
        const r=q.getBoundingClientRect(); if (b.bottom<=r.top+1 || b.top>=r.bottom-1 || b.right<=r.left+1 || b.left>=r.right-1) return 'hidden'; }
      return 'in view';})(%s)"""
    setups = [
        ('art, cover flow', "state.mode='art'; state.grid.on=false;"),
        ('art, grid', "state.mode='art'; state.grid.on=true;"),
        ('time', "state.mode='time';"),
        ('groups', "state.mode='groups';"),
        ('people, everyone', "state.mode='people'; state.focus=null;"),
        ('people, another person', "state.mode='people'; ACTIONS.focus({name: album(%s).artist});" % json.dumps(other)),
        ('lists', "state.mode='lists'; state.sort=null;"),
        ('grid, a search hides it', "state.mode='art'; state.grid.on=true; $('q').value=album(%s).title; applySearch();" % json.dumps(other)),
        ('grid, a genre filter hides it', "state.mode='art'; state.grid.on=true; state.filter={kind:'genre', value: allGenres().map(function(g){return g.name;}).find(function(g){return !album(%s).genres.includes(g);})};" % json.dumps(x[0])),
    ]
    for name, js in setups:
        ev("$('q').value=''; applySearch(); state.filter=null; state.focus=null; state.selected=%s; state.picked=null; %s render(); 'ok'" % (json.dumps(other), js))
        time.sleep(0.6)
        # scroll the lens and the album panel away from where the playing album would be
        ev("document.querySelectorAll('.ed-browse [data-scroll]').forEach(function(e){ if (e.dataset.scroll !== 'body') { e.scrollTop = 0; e.scrollLeft = 0; } }); 'ok'")
        time.sleep(0.4)
        body = rect('.ed-browse .body')
        right_click(body[0] + 70, body[1] + 70)
        shown = ev("!$('ctx').hidden")
        m = rect('#ctx button')
        click(m[0] + m[2] / 2, m[1] + m[3] / 2)
        time.sleep(0.6)
        st = ev("JSON.stringify({mode: state.mode, grid: state.grid.on, focus: state.focus, selected: state.selected, picked: state.picked, search: $('q').value, filter: state.filter, menuHidden: $('ctx').hidden})")
        st = json.loads(st)
        sel = {'art': '.ed-browse .gcov.sel' if st['grid'] else '.ed-browse .cov.sel', 'time': '.ed-browse .dcov.sel', 'people': '.ed-browse .fitem.sel', 'lists': '.ed-browse .trow.on'}[st['mode']]
        lens = ev(IN_VIEW % json.dumps(sel))
        song = ev(IN_VIEW % json.dumps('.ed-album .trk.pk'))
        print('%-30s menu %s, then %s; lens %s%s; selected %s, picked %s; lens view: %s; album panel song: %s; search %r, filter %s' % (
            name, 'shown' if shown else 'NOT SHOWN', 'closed' if st['menuHidden'] else 'OPEN', st['mode'], ' grid' if st['mode'] == 'art' and st['grid'] else '',
            'playing' if st['selected'] == x[0] else st['selected'], st['picked'], lens, song, st['search'], st['filter']))
        assert shown and st['menuHidden'] and st['selected'] == x[0] and st['picked'] == x[0] + '/2' and lens == 'in view' and song == 'in view', name
    # Esc and a click elsewhere close the menu
    body = rect('.ed-browse .body')
    right_click(body[0] + 70, body[1] + 70)
    assert ev("!$('ctx').hidden")
    p.key('Escape')
    time.sleep(0.3)
    assert ev("$('ctx').hidden"), 'Esc closes the menu'
    right_click(body[0] + 70, body[1] + 70)
    click(body[0] + body[2] - 20, body[1] + body[3] - 20)
    assert ev("$('ctx').hidden"), 'a click elsewhere closes the menu'
    print('goplaying: passed (Esc and a click elsewhere close the menu)')
