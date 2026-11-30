"""Renders the unmodified prototype in two engines through CDP and compares them view by view.

Usage: python compare_render.py <out folder> <name>=<port> <name>=<port>
Both pages must already show prototype.html. Each gets a 1440x900 viewport at scale 1, then goes through the same steps;
every step is screenshotted in both and the pixels compared. Also reports CSS feature support and the colours taken
from the artwork, which must agree for the interface to look the same.
"""
import base64
import io
import json
import os
import sys
import time

from PIL import Image, ImageChops

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from cdp import Page  # noqa: E402

STEPS = [
    ('art', "state.mode='art'; render();", None),
    ('art-right3', None, ('ArrowRight', 3)),
    ('time', "state.mode='time'; render();", None),
    ('time-up2', None, ('ArrowUp', 2)),
    ('groups', "state.mode='groups'; render();", None),
    ('people', "state.mode='people'; render();", None),
    ('lists', "state.mode='lists'; render();", None),
    ('focus', "ACTIONS.focus({name: 'Odile Varga'}); render();", None),
    ('art-scope-settings', "state.focus=null; state.mode='art'; state.scope=true; render(); renderPlayerStatic(); openSettings(true);", None),
]

FEATURES = ("JSON.stringify({cq: CSS.supports('container-type: size'), cqh: CSS.supports('width: 1cqh'), colorMix: CSS.supports('color: color-mix(in srgb, red, blue)'),"
            " preserve3d: CSS.supports('transform-style: preserve-3d'), ua: navigator.userAgent,"
            " palettes: ALBUMS.slice(0, 4).map(a => [a.title, Math.round(a.palette.bg.h), Math.round(a.palette.accent.h)]),"
            " bar: getComputedStyle(document.documentElement).getPropertyValue('--bar')})")


def shot(p):
    return Image.open(io.BytesIO(base64.b64decode(p.call('Page.captureScreenshot', format='png')['data']))).convert('RGB')


def main():
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    pages = []
    for arg in sys.argv[2:]:
        name, port = arg.split('=')
        p = Page(int(port))
        p.call('Emulation.setDeviceMetricsOverride', width=1440, height=900, deviceScaleFactor=1, mobile=False)
        p.eval("location.reload()")
        pages.append((name, p))
    time.sleep(1)
    for name, _ in pages:
        pass
    pages = [(name, Page(int(arg.split('=')[1]))) for (name, _), arg in zip(pages, sys.argv[2:])]
    for name, p in pages:
        p.call('Emulation.setDeviceMetricsOverride', width=1440, height=900, deviceScaleFactor=1, mobile=False)
        p.eval("document.fonts.ready.then(() => true)")
        time.sleep(1.5)
        print(name, 'features:', p.eval(FEATURES))
    results = []
    for step, js, key in STEPS:
        imgs = []
        for name, p in pages:
            if js:
                p.eval(js)
            if key:
                for _ in range(key[1]):
                    p.key(key[0])
                    time.sleep(0.2)
        time.sleep(1.6)  # glides and decade travel finish
        for name, p in pages:
            img = shot(p)
            img.save(os.path.join(out, '{}-{}.png'.format(step, name)))
            imgs.append(img)
        a, b = imgs
        assert a.size == b.size, 'sizes differ: {} {}'.format(a.size, b.size)
        diff = ImageChops.difference(a, b)
        gray = diff.convert('L')
        hist = gray.histogram()
        total = a.size[0] * a.size[1]
        over8 = sum(hist[9:]) / total * 100
        over32 = sum(hist[33:]) / total * 100
        bbox = gray.point(lambda v: 255 if v > 32 else 0).getbbox()
        gray.point(lambda v: min(255, v * 4)).save(os.path.join(out, '{}-diff.png'.format(step)))
        results.append({'step': step, 'pixels_off_by_more_than_8': round(over8, 3), 'pixels_off_by_more_than_32': round(over32, 3), 'where_over_32': bbox})
        print(json.dumps(results[-1]))
    with open(os.path.join(out, 'results.json'), 'w', encoding='utf-8') as f:
        json.dump(results, f, indent=1)


if __name__ == '__main__':
    main()
