"""Reverse-engineer Coucou's Vortex matcap shader PSD into a procedural shader.

His PSD paints a sphere: a matcap, colour as a function of the surface normal. It is eight colour
fills stacked with normal blending, each through a soft mask. Here every mask is read as a function
of the sphere's normal and fitted with a product of one or two soft caps,

    cap(n) = smoothstep(0, 1, (dot(n, d) - a) / w + 0.5)      (w < 0 turns the cap inside out)

so the shader can evaluate his stack for any normal the UI has, and turn the light-made layers
(highlights and rims) toward wherever a light is.

Normals use image axes: x right, y down, z toward the viewer.

Writes matcap.js (the fitted layers) and fit_check.png (his sphere, the fitted sphere, the difference).

python fit_matcap.py <psd> <out folder>
"""
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image
from psd_tools import PSDImage
from scipy.optimize import least_squares

N = 192  # samples across the sphere for fitting

# bottom to top; 'light' marks the layers a light makes (they turn with each light in the page)
LAYERS = [
    ('violet base', 'Color Fill 1 copy 4', [], False),
    ('magenta crescent', 'Color Fill 1 copy 6', [], False),
    ('red-orange pool', 'Color Fill 1 copy 3', [], True),
    ('wine bands', 'Color Fill 1 copy 8', [], False),
    ('orange highlight', 'Color Fill 1 copy 10', [], True),
    ('pink highlight', 'Color Fill 1 copy 9', [], True),
    ('orange rim', 'Color Fill 1', ['Group 1 copy'], True),
    ('pink rim', 'Color Fill 1 copy 7', ['Group 1'], True),
]


def layer(psd, name):
    found = [l for l in psd.descendants() if l.name == name]
    assert len(found) == 1, name
    return found[0]


def mask_of(l, w, h):
    m = l.mask
    if m is None or m.disabled:
        return np.ones((h, w))
    full = Image.new('L', (w, h), m.background_color)
    full.paste(m.topil(), m.bbox[:2])
    return np.asarray(full, dtype=np.float64) / 255.0


def colour(l):
    d = l.data
    return np.array([float(d[b'Rd  ']), float(d[b'Grn ']), float(d[b'Bl  '])]) / 255.0


def smooth(x):
    x = np.clip(x, 0.0, 1.0)
    return x * x * (3 - 2 * x)


def caps(params, n):
    out = np.ones(n.shape[0])
    for k in range(len(params) // 5):
        dx, dy, dz, a, w = params[k * 5:k * 5 + 5]
        d = np.array([dx, dy, dz])
        d = d / np.linalg.norm(d)
        out = out * smooth((n @ d - a) / w + 0.5)
    return out


def fit(mask, n):
    best = None
    rng = np.random.default_rng(7)
    wgt = mask / max(mask.sum(), 1e-9)
    d_in = (n * wgt[:, None]).sum(0)
    for k in (1, 2, 3):
        if best is not None and best[1] < 0.03:
            break
        for trial in range(14):
            p0 = []
            for j in range(k):
                d0 = d_in if (j == 0 and trial == 0) else rng.normal(size=3)
                d0 = d0 / max(np.linalg.norm(d0), 1e-9)
                inv = j > 0 and rng.random() < 0.6
                p0 += [d0[0], d0[1], d0[2], float(rng.uniform(0.0, 0.8)), -0.4 if inv else 0.4]
            r = least_squares(lambda p: caps(p, n) - mask, p0, method='trf', max_nfev=3000)
            err = float(np.sqrt(np.mean(r.fun ** 2)))
            # every extra cap has to earn its place
            score = err * (1.0 + 0.2 * (k - 1))
            if best is None or score < best[0]:
                best = (score, err, list(r.x))
    return best[1], best[2]


def srgb_to_linear(c):
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def oklab(rgb):
    lin = srgb_to_linear(rgb)
    m1 = np.array([[0.4122214708, 0.5363325363, 0.0514459929], [0.2119034982, 0.6806995451, 0.1073969566], [0.0883024619, 0.2817188376, 0.6299787005]])
    m2 = np.array([[0.2104542553, 0.7936177850, -0.0040720468], [1.9779984951, -2.4285922050, 0.4505937099], [0.0259040371, 0.7827717662, -0.8086757660]])
    return np.cbrt(lin @ m1.T) @ m2.T


def main():
    assert len(sys.argv) == 3, __doc__
    psd = PSDImage.open(sys.argv[1])
    out = Path(sys.argv[2])
    assert out.is_dir(), out
    W, H = psd.width, psd.height

    disk = mask_of(layer(psd, 'Group 5'), W, H)
    ys, xs = np.nonzero(disk > 0.5)
    cx, cy = (xs.min() + xs.max() + 1) / 2, (ys.min() + ys.max() + 1) / 2
    rad = (xs.max() - xs.min() + 1) / 2
    print('sphere centre', cx, cy, 'radius', rad)

    # sample grid over the sphere
    g = (np.arange(N) + 0.5) / N * 2 - 1
    gx, gy = np.meshgrid(g, g)
    r2 = gx ** 2 + gy ** 2
    inside = r2 < 0.985
    n = np.stack([gx[inside], gy[inside], np.sqrt(1 - r2[inside])], axis=1)
    px = np.clip((cx + gx * rad).astype(int), 0, W - 1)
    py = np.clip((cy + gy * rad).astype(int), 0, H - 1)

    result = []
    truth = np.zeros((inside.sum(), 3))
    model = np.zeros((inside.sum(), 3))
    for i, (label, name, groups, light) in enumerate(LAYERS):
        l = layer(psd, name)
        assert l.kind == 'solidcolorfill' and l.is_visible(), name
        m = mask_of(l, W, H)
        for gname in groups:
            m = m * mask_of(layer(psd, gname), W, H)
        ms = m[py, px][inside]
        col = colour(l)
        if i == 0:
            assert ms.min() > 0.999, 'the base fill covers the whole sphere'
            err, params = 0.0, []
            fitted = np.ones_like(ms)
            truth[:] = col
            model[:] = col
        else:
            err, params = fit(ms, n)
            fitted = caps(params, n)
            truth = truth * (1 - ms[:, None]) + col * ms[:, None]
            model = model * (1 - fitted[:, None]) + col * fitted[:, None]
        caps_out = []
        for k in range(len(params) // 5):
            d = np.array(params[k * 5:k * 5 + 3])
            d = d / np.linalg.norm(d)
            caps_out.append([round(float(v), 5) for v in list(d) + params[k * 5 + 3:k * 5 + 5]])
        result.append({'label': label, 'layer': name, 'colour': [round(float(c), 5) for c in col], 'light': light, 'caps': caps_out})
        print('%-18s caps %d  mask rms error %.3f' % (label, len(caps_out), err))

    # how close the fitted stack is to his painting, in OKLab (a just-noticeable difference is about 0.02)
    de = np.linalg.norm(oklab(truth) - oklab(model), axis=1)
    print('fitted sphere vs his: OKLab difference mean %.4f, 95th percentile %.4f' % (de.mean(), np.percentile(de, 95)))

    # his key light: the orange highlight's direction is the half vector; reflect the view about it
    hl = [r for r in result if r['label'] == 'orange highlight'][0]['caps'][0]
    h = np.array(hl[:3])
    v = np.array([0.0, 0.0, 1.0])
    key = 2 * (h @ v) * h - v
    print('key light direction', key.round(3))

    mean_lab = oklab(truth).mean(axis=0)
    js = ['/* written by fit_matcap.py from "Vortex shader A.psd"; do not edit */',
          'const VORTEX_MATCAP = ' + json.dumps({'layers': result, 'key': [round(float(c), 5) for c in key],
                                                  'halfVector': [round(float(c), 5) for c in h],
                                                  'meanLab': [round(float(c), 5) for c in mean_lab],
                                                  'fit': {'meanOklab': round(float(de.mean()), 4), 'p95Oklab': round(float(np.percentile(de, 95)), 4)}}, indent=1) + ';']
    (out / 'matcap.js').write_text('\n'.join(js) + '\n', encoding='ascii')

    def img(vals):
        a = np.zeros((N, N, 3))
        a[inside] = vals
        return Image.fromarray(np.clip(a * 255 + 0.5, 0, 255).astype(np.uint8)).resize((384, 384), Image.LANCZOS)
    diff = np.clip(de[:, None] * 5, 0, 1) * np.ones(3)
    sheet = Image.new('RGB', (384 * 3 + 20, 384), (30, 30, 30))
    for i, im in enumerate((img(truth), img(model), img(diff))):
        sheet.paste(im, (i * 394, 0))
    sheet.save(out / 'fit_check.png')


main()
