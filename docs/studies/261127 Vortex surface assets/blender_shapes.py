"""Measure the player bar Coucou modelled in test_UI_002.blend (25 Nov 2026) and write blender_shapes.js for the study.

His meshes are flat outlines in the camera's x-z plane (x right, z up), given a 2 mm shell by Solidify and rounded by
Subdivision; blendmesh.py evaluates mirror and subdivision. Measured here, in Blender units:
the case (Plane.001), the window strip (Plane), the centre plate (Polygon.001) and the hump along its top edge,
the slot near the case's bottom edge, the three buttons and the depth profile of his play button.

Until Coucou sends a heightmap of his own, these numbers are where the study's player bar comes from.

python -I blender_shapes.py <test_UI_002.blend (zstd as he saved it)> <out folder>
"""
import json
import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import blendread as B  # noqa: E402
import blendmesh as M  # noqa: E402


def evaluated(bl):
    objs = {}
    for b in bl.blocks:
        if b['code'] != 'OB':
            continue
        o = bl.get(b)
        if o['type'] != 1:
            continue
        name = o['id']['name'][2:]
        meb = [x for x in bl.blocks if x['code'] == 'ME' and x['old'] == o['data']]
        assert len(meb) == 1, name
        pos, faces, _ = M.mesh_geometry(bl, meb[0])
        m = o['modifiers']['first']
        while m:
            mb = bl.deref(b, m)
            md = bl.get(mb)
            kind = bl.struct_name(mb)
            if kind == 'MirrorModifierData':
                for ax in [i for i in range(3) if md['flag'] & (1 << (3 + i))] or [0]:
                    pos, faces = M.mirror(pos, faces, ax, md['tolerance'])
            elif kind == 'SubsurfModifierData':
                for _ in range(md['levels']):
                    pos, faces = M.catmull_clark(pos, faces)
            m = md['modifier']['next']
        R = M.euler_matrix(o['rot']) * np.array(o['size'])[None, :]
        objs[name] = (pos @ R.T + np.array(o['loc']), faces)
    return objs


def main():
    assert len(sys.argv) == 3, __doc__
    bl = M.Scoped(B.load(sys.argv[1]))
    objs = evaluated(bl)
    need = {'Plane.001', 'Plane', 'Polygon.001', 'Play Pause', 'Forward', 'Backward'}
    assert need <= set(objs), sorted(objs)

    case = objs['Plane.001'][0]
    plate = objs['Polygon.001'][0]
    window = objs['Plane'][0]

    # the slot: the case's faces cover everything in its band except a long thin hole near the bottom
    xs = np.linspace(-0.5, 0.5, 11)
    zs = np.linspace(0.0, 0.03, 301)
    pts = case[:, [0, 2]]
    hole_rows = []
    for z in zs:
        covered = 0
        for x in xs:
            near = np.hypot(pts[:, 0] - x, pts[:, 1] - z).min()
            covered += near < 0.0015
        hole_rows.append(covered == 0)
    hole = zs[np.array(hole_rows)]
    assert len(hole) > 0, 'a slot near the bottom of the case'
    slot_x = [x for x in np.linspace(-0.6, 0.6, 1201) if np.hypot(pts[:, 0] - x, pts[:, 1] - hole.mean()).min() > 0.0012]
    slot = {'zBottom': float(hole.min()), 'zTop': float(hole.max()), 'halfWidth': float(max(abs(min(slot_x)), abs(max(slot_x))))}

    # the hump: the plate's top edge above its flat level, fitted with exp(-a u^p) over its half-width
    px = np.linspace(0, 0.9 * plate[:, 0].max(), 200)
    faces = objs['Polygon.001'][1]
    ea = np.array([f[k] for f in faces for k in range(len(f))])
    eb = np.array([f[(k + 1) % len(f)] for f in faces for k in range(len(f))])
    x0, x1, z0, z1 = plate[ea, 0], plate[eb, 0], plate[ea, 2], plate[eb, 2]

    def top_at(x):
        # the highest point of any edge that crosses x
        sel = (np.minimum(x0, x1) <= x) & (np.maximum(x0, x1) >= x) & (np.abs(x1 - x0) > 1e-9)
        assert sel.any(), x
        t = (x - x0[sel]) / (x1[sel] - x0[sel])
        return (z0[sel] + t * (z1[sel] - z0[sel])).max()
    top = np.array([top_at(x) for x in px])
    flat = float(np.median(top[px > 0.15]))
    rise = top - flat
    hump_h = float(rise.max())
    half = float(px[rise > 0.01 * hump_h].max())
    u = px[px <= half] / half
    f = rise[px <= half] / hump_h
    best = None
    for a in np.linspace(2, 8, 121):
        for p in np.linspace(1.5, 5, 71):
            e = float(np.sqrt(np.mean((np.exp(-a * u ** p) - f) ** 2)))
            if best is None or e < best[0]:
                best = (e, a, p)

    # the buttons: centre, radius, and the play button's front height (toward the camera, -y) along its radius
    buttons = {}
    for name, key in (('Play Pause', 'play'), ('Forward', 'forward'), ('Backward', 'back')):
        p = objs[name][0]
        cx, cz = (p[:, 0].min() + p[:, 0].max()) / 2, (p[:, 2].min() + p[:, 2].max()) / 2
        r = np.hypot(p[:, 0] - cx, p[:, 2] - cz)
        buttons[key] = {'x': float(cx), 'z': float(cz), 'r': float(r.max())}
        if key == 'play':
            R = r.max()
            y = -p[:, 1]
            ts = np.linspace(0, 1, 21)
            prof = []
            for t in ts:
                s = 1 - t
                sel = np.abs(r / R - s) < 0.03
                prof.append(float(y[sel].max()) if sel.any() else None)
            assert all(v is not None for v in prof), prof
            # the button's centre is cut away for its icon (a step to about -2 mm inside 15 % of the radius); the study keeps the dish level there
            dish = prof[int(0.75 * 20)]
            prof = [prof[i] if ts[i] < 0.79 else dish for i in range(21)]
            prof[0] = 0.0
            peak = max(prof)
            ring = [round(v / peak, 4) for v in prof]

    shapes = {
        'source': 'test_UI_002.blend by Coucou, 2026-11-25 12:54, measured by blender_shapes.py',
        'case': {'halfWidth': float(np.abs(case[:, 0]).max()), 'zBottom': float(case[:, 2].min()), 'zTop': float(case[:, 2].max())},
        'window': {'halfWidth': float(np.abs(window[:, 0]).max()), 'zBottom': float(window[:, 2].min()), 'zTop': float(window[:, 2].max())},
        'plate': {'halfWidth': float(np.abs(plate[:, 0]).max()), 'zBottom': float(plate[:, 2].min()), 'zTop': flat},
        'hump': {'height': hump_h, 'halfWidth': half, 'a': round(best[1], 3), 'p': round(best[2], 3), 'fitError': round(best[0], 4)},
        'slot': slot,
        'play': buttons['play'], 'forward': buttons['forward'], 'back': buttons['back'],
        'ring': ring,
    }
    for k, v in shapes.items():
        print(k, v)
    js = '/* written by blender_shapes.py from Coucou\'s test_UI_002.blend; do not edit */\nconst BLENDER_SHAPES = ' + json.dumps(shapes, indent=1) + ';\n'
    with open(os.path.join(sys.argv[2], 'blender_shapes.js'), 'w', encoding='ascii') as fh:
        fh.write(js)


main()
