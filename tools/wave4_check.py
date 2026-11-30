"""Checks the 0.5.1 changes in the running app through its DevTools port, with real mouse and key events where a person
would use them: the vortex in the top bar's left corner (it turns while music plays, slows to a stop on pause, and draws
nothing standing still) and the settings that push the player down (open and close by the gear, the panel's close
button, Esc and a press outside; the panel's bottom edge stays where the pushed player begins; it scrolls when taller
than the space; the fullscreen browser opened from the pushed player fills the window). Prints what it saw; an assertion
stops it where a check fails. The volume is set to 0 and the player plays for a few seconds.
Usage: python wave4_check.py <port> [part ...]  (parts: vortex settings)"""
import json
import sys
import time

from cdp import Page

port = int(sys.argv[1])
parts = sys.argv[2:] if len(sys.argv) > 2 else ['vortex', 'settings']
p = Page(port)


def ev(js):
    return p.eval(js)


def rect(selector):
    r = ev('(function(){const e=document.querySelector(%s); if(!e) return null; const b=e.getBoundingClientRect(); return [b.left,b.top,b.right,b.bottom];})()' % json.dumps(selector))
    assert r is not None, 'no element ' + selector
    return r


def click(selector):
    r = rect(selector)
    p.move((r[0] + r[2]) / 2, (r[1] + r[3]) / 2)
    p.click((r[0] + r[2]) / 2, (r[1] + r[3]) / 2)
    time.sleep(0.05)


# samples taken in the page every 30 ms for a while: the JS expression `what` per sample
def sample(what, seconds):
    return ev('new Promise(function(res){const out=[]; const t0=performance.now(); const id=setInterval(function(){out.push([Math.round(performance.now()-t0), %s]); if(performance.now()-t0>%d){clearInterval(id); res(out);}}, 30);})' % (what, int(seconds * 1000)))


ev("state.volume = 0; state.muted = false; applyVolume(); $('vol').value = '0'; setPlaying(false); state.full = null; openSettings(false); render(); 'ok'")
time.sleep(3)

if 'vortex' in parts:
    v = rect('#vxc')
    m = rect('#modes .mode')
    print('vortex at', [round(x) for x in v], '; first lens starts at x', round(m[0]))
    assert v[0] < 30 and v[2] < m[0] and v[1] >= 0 and v[3] <= 54, 'the vortex stands in the top bar, left of the lenses'
    ink = ev("(function(){const c=$('vxc'); const d=c.getContext('2d').getImageData(0,0,c.width,c.height).data; let n=0; for(let i=3;i<d.length;i+=4){if(d[i]>0){n++;}} return [n, c.width*c.height, VX.img.naturalWidth, VX.img.naturalHeight];})()")
    print('vortex canvas: %d of %d pixels drawn; sheet %d x %d' % tuple(ink))
    assert ink[0] > 1000 and ink[2] == 768 and ink[3] == 672, 'a frame of the 003da sheet is drawn'
    # paused: the speed is 0 and the canvas is not drawn again
    still = sample('[VX.speed, VX.drawn]', 2)
    assert all(s[1][0] == 0 for s in still) and len(set(s[1][1] for s in still)) == 1, 'paused, the vortex stands still'
    print('paused: speed 0 and the same frame for 2 s (%d samples)' % len(still))
    # play: the speed eases up to 1, about 25 frames a second
    click('#play')
    up = sample('[VX.speed, VX.drawn, state.playing]', 3)
    assert up[-1][1][2], 'the player plays'
    speeds = [s[1][0] for s in up]
    print('playing: speed after 0.5 s %.2f, 1 s %.2f, 2 s %.2f, 3 s %.2f' % tuple(next(s[1][0] for s in up if s[0] >= t) for t in (500, 1000, 2000, 2990)))
    assert all(b >= a for a, b in zip(speeds, speeds[1:])) and speeds[-1] > 0.98, 'the speed rises smoothly to full'
    full = sample('VX.drawn', 2)
    changes = sum(1 for a, b in zip(full, full[1:]) if a[1] != b[1])
    print('at full speed: %d frame changes in %.2f s (%.1f a second)' % (changes, (full[-1][0] - full[0][0]) / 1000, changes / ((full[-1][0] - full[0][0]) / 1000)))
    assert 20 <= changes / ((full[-1][0] - full[0][0]) / 1000) <= 27, 'about 25 frames a second'
    # pause: the speed eases down to 0, then nothing is drawn
    click('#play')
    down = sample('[VX.speed, VX.drawn, VX.f]', 3.5)
    speeds = [s[1][0] for s in down]
    stop = next(s[0] for s in down if s[1][0] == 0)
    turned = 0.0
    for a, b in zip(down, down[1:]):
        turned += (b[1][2] - a[1][2]) % 51
    print('paused: speed after 0.25 s %.2f, 0.5 s %.2f, 1 s %.2f, 1.5 s %.2f; at rest after %.2f s, %.1f frames turned while slowing' % (tuple(next(s[1][0] for s in down if s[0] >= t) for t in (250, 500, 1000, 1500)) + (stop / 1000, turned)))
    assert all(b <= a for a, b in zip(speeds, speeds[1:])) and 1.5 <= stop / 1000 <= 2.8, 'the speed falls smoothly to a stop'
    steps = [a - b for a, b in zip(speeds, speeds[1:]) if a > 0.05]
    assert max(steps) < 0.12, 'no sudden drop while slowing: largest step %.3f' % max(steps)
    rest = sample('[VX.speed, VX.drawn]', 2)
    assert all(s[1][0] == 0 for s in rest) and len(set(s[1][1] for s in rest)) == 1, 'at rest the vortex is not drawn again'
    print('at rest: speed 0 and the same frame for 2 s')
    # paused while it still slows, then playing again: it picks up from where it is, without a jump
    click('#play')
    time.sleep(1.5)
    click('#play')
    time.sleep(0.4)
    mid = ev('VX.speed')
    click('#play')
    again = sample('VX.speed', 0.6)
    print('paused for 0.4 s then playing again: speed %.2f, then %.2f after 0.6 s' % (mid, again[-1][1]))
    assert 0.2 < mid < 0.9 and again[0][1] >= mid - 0.01 and again[-1][1] > mid, 'it speeds up again from where it was'
    click('#play')
    print('vortex: passed')

if 'settings' in parts:
    ev("state.mode = 'art'; state.grid.on = false; render(); 'ok'")
    time.sleep(0.3)
    H = ev('window.innerHeight')
    main0 = rect('#main')
    player0 = rect('#player')
    # open with the gear, sampling the panel, the areas and the player bar while they move
    p.move(*[(a + b) / 2 for a, b in zip(rect('#stbtn')[:2], rect('#stbtn')[2:])])
    r = rect('#stbtn')
    p.click((r[0] + r[2]) / 2, (r[1] + r[3]) / 2)
    moving = sample("(function(){const s=$('st').getBoundingClientRect(); return [s.bottom, $('main').getBoundingClientRect().top, $('player').getBoundingClientRect().top, s.height];})()", 0.9)
    gaps = [round(s[1][1] - s[1][0], 2) for s in moving]
    tops = [s[1][1] for s in moving]
    print('opening: %d samples, panel bottom to areas top %.2f to %.2f px, areas from %.1f to %.1f' % (len(moving), min(gaps), max(gaps), tops[0], tops[-1]))
    assert max(abs(g) for g in gaps) < 0.1, 'the areas begin where the panel ends'
    assert all(b >= a for a, b in zip(tops, tops[1:])) and len(set(round(t) for t in tops)) > 8, 'they slide down, not jump'
    assert len(set(round(s[1][2] - s[1][1], 1) for s in moving)) == 1, 'the player bar moves with the areas'
    h = moving[-1][1][3]
    st = rect('#st')
    main1 = rect('#main')
    player1 = rect('#player')
    print('open: panel %d px high at y %d to %d; areas moved %.1f px, player bar %.1f px; window %d px high' % (h, st[1], st[3], main1[1] - main0[1], player1[1] - player0[1], H))
    assert abs(st[1] - 54) < 0.5 and abs(main1[1] - main0[1] - h) < 0.5 and abs(player1[1] - player0[1] - h) < 0.5
    shot = p.call('Page.captureScreenshot', format='png')['data']
    import base64
    with open('wave4_settings_open.png', 'wb') as f:
        f.write(base64.b64decode(shot))
    # each way of closing slides the player back up and then hides the panel
    for how in ['gear', 'close button', 'Esc', 'press outside', 'press on the pushed player']:
        if how != 'gear':
            click('#stbtn')
            time.sleep(0.8)
            assert ev('settingsOpen') and abs(rect('#main')[1] - main1[1]) < 0.5
        if how == 'gear':
            click('#stbtn')
        elif how == 'close button':
            click('#st .sthead .x')
        elif how == 'Esc':
            p.key('Escape')
        elif how == 'press outside':
            click('#modename')
        else:
            click('#now')
        back = sample("[$('st').getBoundingClientRect().bottom, $('main').getBoundingClientRect().top, $('st').hidden]", 0.9)
        gaps = [s[1][1] - s[1][0] for s in back if not s[1][2]]
        print('closed by %s: areas back at %.1f (were %.1f), panel hidden %s, panel bottom to areas top within %.2f px while moving' % (how, back[-1][1][1], main0[1], back[-1][1][2], max(abs(g) for g in gaps)))
        assert not ev('settingsOpen') and back[-1][1][2] and abs(back[-1][1][1] - main0[1]) < 0.5 and max(abs(g) for g in gaps) < 0.1
    # a press inside keeps the panel open
    click('#stbtn')
    time.sleep(0.8)
    click('#st b')
    assert ev('settingsOpen'), 'a press inside keeps the settings open'
    print('a press inside keeps them open: True')
    # taller than the space: a window 560 px high; the panel stops at the bottom of the window and scrolls
    p.call('Emulation.setDeviceMetricsOverride', width=1000, height=560, deviceScaleFactor=0, mobile=False)
    time.sleep(0.9)
    s = ev("(function(){const s=$('st'); return [s.getBoundingClientRect().top, s.getBoundingClientRect().bottom, s.scrollHeight, s.clientHeight, window.innerHeight, $('player').getBoundingClientRect().top];})()")
    print('window 1000 x 560: panel from %d to %d, content %d px in %d px, player bar at y %d' % (s[0], s[1], s[2], s[3], s[5]))
    assert s[1] <= s[4] + 0.5 and s[2] > s[3] and s[5] >= s[4] - 1, 'the panel fills the space, the player is out of view'
    r = rect('#st')
    p.wheel((r[0] + r[2]) / 2, (r[1] + r[3]) / 2, 0, 400)
    time.sleep(0.5)
    scrolled = ev("$('st').scrollTop")
    print('the wheel over the panel scrolls it to', scrolled)
    assert scrolled > 0
    p.call('Emulation.clearDeviceMetricsOverride')
    time.sleep(0.9)
    # the fullscreen button of the pushed browser: the press closes the settings and the browser fills the window at once
    click('.area.ed-browse .corner .cbtn[title^="Fill the window"]')
    f = rect('.area.full')
    print('fullscreen from the pushed browser: settings open %s, area at %s' % (ev('settingsOpen'), [round(x) for x in f]))
    assert not ev('settingsOpen') and f[0] == 0 and f[1] == 0 and abs(f[3] - ev('window.innerHeight')) < 1
    p.key('Escape')
    time.sleep(0.8)
    print('settings: passed')

print('all checks passed:', ' '.join(parts))
