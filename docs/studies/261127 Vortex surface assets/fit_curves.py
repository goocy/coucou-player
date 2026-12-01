"""Fit Bezier curves to the polygon model Coucou sent on 2026-11-27 (test_UI_002.blend).

Every mesh is subdivided with Catmull-Clark and its boundary set to 'smooth all', so the outline Blender draws
from a cage's boundary loop is the uniform cubic B-spline over those cage vertices. Each B-spline span turns into one
cubic Bezier without loss ('exact'). For editing, the exact curve is refitted with fewer segments within a tolerance
(Schneider's algorithm, Graphics Gems 1990); a mirrored object is fitted on its right half only and mirrored back,
so it stays exactly symmetric. Each button's depth is fitted as a lathe profile (front height against radius).

Units are Blender units (metres): x right, z up, depth toward the camera (Blender's -y).

python -I fit_curves.py <test_UI_002.blend> <out folder>
Writes fitted_curves.json, fitted_curves.js (the same as a script for the study) and fit_preview_*.png.
"""
import json
import os
import sys

import numpy as np
from PIL import Image, ImageDraw
from scipy.spatial import cKDTree

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import blendread as B  # noqa: E402
import blendmesh as M  # noqa: E402

TOL = 0.0002      # outline: 0.2 mm, about a third of a screen pixel at the study's scale
TOL_PROF = 0.00008  # depth profiles: 0.08 mm, few enough handles to edit by hand
ROLES = {'Plane.001': 'case', 'Polygon.001': 'plate', 'Plane': 'window', 'Play Pause': 'play', 'Forward': 'forward', 'Backward': 'back'}


# ---------- Bezier helpers ----------
def bez(b, t):
    t = np.asarray(t, dtype=float)[:, None]
    m = 1 - t
    return m ** 3 * b[0] + 3 * m * m * t * b[1] + 3 * m * t * t * b[2] + t ** 3 * b[3]


def bez1(b, t):
    t = np.asarray(t, dtype=float)[:, None]
    m = 1 - t
    return 3 * m * m * (b[1] - b[0]) + 6 * m * t * (b[2] - b[1]) + 3 * t * t * (b[3] - b[2])


def bez2(b, t):
    t = np.asarray(t, dtype=float)[:, None]
    return 6 * (1 - t) * (b[2] - 2 * b[1] + b[0]) + 6 * t * (b[3] - 2 * b[2] + b[1])


def bspline_loop_to_bezier(P):
    n = len(P)
    segs = []
    for i in range(n):
        p0, p1, p2, p3 = P[i - 1], P[i], P[(i + 1) % n], P[(i + 2) % n]
        segs.append(np.array([(p0 + 4 * p1 + p2) / 6, (2 * p1 + p2) / 3, (p1 + 2 * p2) / 3, (p1 + 4 * p2 + p3) / 6]))
    return segs


def sample(segs, per=200):
    t = np.linspace(0, 1, per, endpoint=False)
    return np.vstack([bez(s, t) for s in segs])


# ---------- Schneider's fit ----------
def chord_params(p):
    d = np.r_[0, np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))]
    return d / d[-1]


def generate(p, u, t1, t2):
    p0, p3 = p[0], p[-1]
    b0 = (1 - u) ** 3
    b1 = 3 * u * (1 - u) ** 2
    b2 = 3 * u * u * (1 - u)
    b3 = u ** 3
    A1 = b1[:, None] * t1
    A2 = b2[:, None] * t2
    C = np.array([[np.sum(A1 * A1), np.sum(A1 * A2)], [np.sum(A1 * A2), np.sum(A2 * A2)]])
    tmp = p - (b0 + b1)[:, None] * p0 - (b2 + b3)[:, None] * p3
    X = np.array([np.sum(A1 * tmp), np.sum(A2 * tmp)])
    det = C[0, 0] * C[1, 1] - C[0, 1] * C[1, 0]
    seg = np.linalg.norm(p3 - p0)
    al = ar = 0.0
    if abs(det) > 1e-18:
        al = (X[0] * C[1, 1] - X[1] * C[0, 1]) / det
        ar = (C[0, 0] * X[1] - C[1, 0] * X[0]) / det
    if al < 1e-6 * seg or ar < 1e-6 * seg:
        al = ar = seg / 3
    return np.array([p0, p0 + t1 * al, p3 + t2 * ar, p3])


def max_err(p, b, u):
    d = np.linalg.norm(bez(b, u) - p, axis=1)
    i = int(np.argmax(d))
    return d[i], i


def reparam(p, b, u):
    q = bez(b, u) - p
    q1 = bez1(b, u)
    q2 = bez2(b, u)
    num = np.sum(q * q1, axis=1)
    den = np.sum(q1 * q1, axis=1) + np.sum(q * q2, axis=1)
    step = np.zeros_like(num)
    ok = np.abs(den) > 1e-18
    step[ok] = num[ok] / den[ok]
    return np.clip(u - step, 0, 1)


def fit(p, t1, t2, tol, out):
    if len(p) == 2:
        d = np.linalg.norm(p[1] - p[0]) / 3
        out.append(np.array([p[0], p[0] + t1 * d, p[1] + t2 * d, p[1]]))
        return
    u = chord_params(p)
    b = generate(p, u, t1, t2)
    e, split = max_err(p, b, u)
    if e < tol:
        out.append(b)
        return
    if e < tol * 8:
        for _ in range(30):
            u = reparam(p, b, u)
            b = generate(p, u, t1, t2)
            e, split = max_err(p, b, u)
            if e < tol:
                out.append(b)
                return
    split = min(max(split, 1), len(p) - 2)
    tc = p[split - 1] - p[split + 1]
    tc = tc / np.linalg.norm(tc)
    fit(p[:split + 1], t1, tc, tol, out)
    fit(p[split:], -tc, t2, tol, out)


def unit(v):
    return v / np.linalg.norm(v)


def fit_open(pts, tol):
    out = []
    fit(pts, unit(pts[1] - pts[0]), unit(pts[-2] - pts[-1]), tol, out)
    return out


def fit_closed(pts, tol):
    """A closed smooth curve: start where it is furthest right and keep the tangent continuous there."""
    i = int(np.argmax(pts[:, 0]))
    p = np.vstack([pts[i:], pts[:i], pts[i:i + 1]])
    t = unit(p[1] - p[-2])
    out = []
    fit(p, t, -t, tol, out)
    return out


def fit_mirrored(pts, tol):
    """A loop symmetric about x = 0: fit the right half (its tangents are horizontal on the axis) and mirror it."""
    n = len(pts)
    cross = [k for k in range(n) if (pts[k, 0] >= 0) != (pts[(k + 1) % n, 0] >= 0)]
    assert len(cross) == 2, ('a mirrored loop crosses x = 0 twice', len(cross))

    def at_axis(k):
        a, b = pts[k], pts[(k + 1) % n]
        s = a[0] / (a[0] - b[0])
        return a + s * (b - a)
    k0, k1 = cross
    right = [at_axis(k0)] + [pts[(k0 + 1 + j) % n] for j in range((k1 - k0) % n)] + [at_axis(k1)]
    right = np.array(right)
    if right[1:-1, 0].mean() < 0:
        right = np.vstack([at_axis(k1)] + [pts[(k1 + 1 + j) % n] for j in range((k0 - k1) % n)] + [at_axis(k0)])
    assert right[1:-1, 0].min() > -1e-9, 'right half on the right'
    t1 = np.array([1.0, 0.0]) * np.sign(right[1, 0] - right[0, 0])
    t2 = np.array([1.0, 0.0]) * np.sign(right[-2, 0] - right[-1, 0])
    half = []
    fit(right, t1, t2, tol, half)
    for s in half:
        s[0, 0] = 0.0 if abs(s[0, 0]) < 1e-9 else s[0, 0]
    mirrored = [np.array([[-q[0], q[1]] for q in s[::-1]]) for s in half[::-1]]
    return half + mirrored


def fine(segs, step=0.00005):
    """Points along the curves no more than 0.05 mm apart."""
    pts = []
    for s in segs:
        n = max(8, int(np.ceil(np.linalg.norm(np.diff(s, axis=0), axis=1).sum() / step)))
        pts.append(bez(s, np.linspace(0, 1, n, endpoint=False)))
    return np.vstack(pts)


def dist_to(samples, segs):
    """The largest distance from the samples to the curves (measured against a 0.05 mm sampling, so to within 0.025 mm)."""
    return float(cKDTree(fine(segs)).query(samples)[0].max())


def resample(poly, step, closed):
    """The polyline at even arc-length spacing, for the fit's chord-length parameters to mean something."""
    p = np.vstack([poly, poly[:1]]) if closed else poly
    d = np.r_[0, np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))]
    n = max(8, int(np.ceil(d[-1] / step)))
    s = np.linspace(0, d[-1], n, endpoint=not closed)
    return np.column_stack([np.interp(s, d, p[:, 0]), np.interp(s, d, p[:, 1])])


# ---------- the model ----------
def boundary_loops(faces, p2):
    count = {}
    for f in faces:
        for k in range(len(f)):
            e = (min(f[k], f[(k + 1) % len(f)]), max(f[k], f[(k + 1) % len(f)]))
            count[e] = count.get(e, 0) + 1
    nb = {}
    for (a, b), c in count.items():
        assert c <= 2, ('edge shared by', c, 'faces')
        if c == 1:
            nb.setdefault(a, []).append(b)
            nb.setdefault(b, []).append(a)
    unused = {(min(a, b), max(a, b)) for a in nb for b in nb[a]}
    loops = []
    while unused:
        a, b = min(unused)
        unused.discard((a, b))
        loop = [a]
        start = a
        while b != start:
            loop.append(b)
            cands = [c for c in nb[b] if (min(b, c), max(b, c)) in unused]
            assert cands, ('open boundary at', b)
            d_in = p2[b] - p2[a]

            def turn(c):
                d = p2[c] - p2[b]
                return np.arctan2(d_in[0] * d[1] - d_in[1] * d[0], d_in @ d)
            c = max(cands, key=turn)
            unused.discard((min(b, c), max(b, c)))
            a, b = b, c
        loops.append(loop)
    return loops


def area(p):
    return 0.5 * float(np.sum(p[:, 0] * np.roll(p[:, 1], -1) - np.roll(p[:, 0], -1) * p[:, 1]))


def load(path):
    bl = M.Scoped(B.load(path))
    objs = {}
    for b in bl.blocks:
        if b['code'] != 'OB':
            continue
        o = bl.get(b)
        name = o['id']['name'][2:]
        if o['type'] != 1 or name not in ROLES:
            continue
        meb = [x for x in bl.blocks if x['code'] == 'ME' and x['old'] == o['data']]
        assert len(meb) == 1, name
        pos, faces, _ = M.mesh_geometry(bl, meb[0])
        mirrored = False
        subsurf = 0
        m = o['modifiers']['first']
        while m:
            mb = bl.deref(b, m)
            md = bl.get(mb)
            kind = bl.struct_name(mb)
            if kind == 'MirrorModifierData':
                axes = [i for i in range(3) if md['flag'] & (1 << (3 + i))] or [0]
                assert axes == [0], (name, 'mirrors only in x', axes)
                pos, faces = M.mirror(pos, faces, 0, md['tolerance'])
                mirrored = True
            if kind == 'SubsurfModifierData':
                assert md['boundary_smooth'] == 0, (name, 'boundary smooth "all"')
                subsurf = md['levels']
            m = md['modifier']['next']
        R = M.euler_matrix(o['rot']) * np.array(o['size'])[None, :]
        world = pos @ R.T + np.array(o['loc'])
        objs[ROLES[name]] = {'name': name, 'cage': world, 'faces': faces, 'mirrored': mirrored, 'subsurf': subsurf}
    assert set(objs) == set(ROLES.values()), sorted(objs)
    return objs


def edge_profiles(obj):
    """The plate's depth as edge profiles, depth against the distance inward from an edge: the upper half of its outline
    rolls back (fitted apart on the plain parts, |x| > 90 mm, and on the hump, |x| < 30 mm; between them the two blend),
    and its hole curves down into the cup. Each subdivided vertex counts for the nearer edge. The edge is nearly vertical
    in its first millimetres, so each fit is checked by the distance from every vertex's (distance, depth) to the
    profile curve, not by a difference in depth."""
    pos, faces = obj['cage'], obj['faces']
    for _ in range(obj['subsurf']):
        pos, faces = M.catmull_clark(pos, faces)
    p2 = pos[:, [0, 2]]
    h = -pos[:, 1]
    outline = fine(obj['loops'][0]['fitted'])
    mid = (outline[:, 1].min() + outline[:, 1].max()) / 2
    top = outline[outline[:, 1] > mid]
    hole = fine(obj['loops'][1]['fitted'])
    d_top = cKDTree(top).query(p2)[0]
    d_hole = cKDTree(hole).query(p2)[0]
    ax = np.abs(p2[:, 0])
    ends = outline[:, 0].max() - 0.04          # the plate's two ends roll at their sides too; keep them out
    hole_c = (hole.min(0) + hole.max(0)) / 2   # above the hole the top edge's roll reaches in; the cup is read below it
    result = {}
    for key, d, mine in (('topRoll', d_top, (d_top <= d_hole) & (ax > 0.09) & (ax < ends)),
                         ('topRollHump', d_top, (d_top <= d_hole) & (ax < 0.03)),
                         ('holeCup', d_hole, (d_hole < d_top) & (p2[:, 1] < hole_c[1]))):
        dd, hh = d[mine], h[mine]
        reach = float(dd[hh < -0.00002].max())     # beyond this the surface is flat
        # the profile falls steadily from the edge to flat, so order the samples along it (distance and depth together,
        # each over its range) and take medians in bins of that: a steep wall and a flat tail both keep their points
        inside = dd <= reach
        lo = float(hh[inside].min())
        s = dd[inside] / reach + (hh[inside] - lo) / (0.0 - lo)
        order = np.argsort(s)
        pts = []
        for chunk in np.array_split(order, 30):
            pts.append([float(np.median(dd[inside][chunk])), float(np.median(hh[inside][chunk]))])
        # where the samples reach flat ground the profile ends at depth 0; over the hump they stop earlier (nearer vertices count for the hole), and the profile ends where they do
        if pts[-1][1] > -0.00005:
            pts.append([reach, 0.0])
        pts = np.array(pts)
        # the hump has only a few hundred vertices and its medians wiggle; a looser fit keeps the wiggles out of its normals
        segs = fit_open(pts, TOL_PROF * (2 if key == 'topRollHump' else 1))
        near = dd <= reach
        off = cKDTree(fine(segs, 0.00001)).query(np.column_stack([dd[near], hh[near]]))[0]
        result[key] = {'reach': reach, 'depth': float(hh.min()), 'samples': pts.tolist(), 'fitted': [s.tolist() for s in segs],
                       'rmsError': float(np.sqrt(np.mean(off ** 2))), 'p95Error': float(np.percentile(off, 95)), 'vertices': int(near.sum())}
        print('plate    %-11s reach %.1f mm, depth %.2f mm, %d segments; %d vertices off the profile by rms %.3f mm, 95%% within %.3f mm' % (
            key, reach * 1000, hh.min() * 1000, len(segs), near.sum(), result[key]['rmsError'] * 1000, result[key]['p95Error'] * 1000))
    return result


def lathe_profile(obj):
    """Front height (toward the camera) against the radius, from the subdivided surface without its 2 mm shell."""
    pos, faces = obj['cage'], obj['faces']
    for _ in range(obj['subsurf']):
        pos, faces = M.catmull_clark(pos, faces)
    loop = obj['loops'][0]['cage']
    c = (loop.min(0) + loop.max(0)) / 2
    r = np.hypot(pos[:, 0] - c[0], pos[:, 2] - c[1])
    R = float(r.max())
    h = -pos[:, 1]
    edges = np.linspace(0, R, 61)
    pts = []
    for i in range(60):
        sel = (r >= edges[i]) & (r < edges[i + 1])
        if sel.any():
            pts.append([float(r[sel].mean()), float(h[sel].max())])
    pts = np.array(pts)
    # the centre is cut away for the icon (a step of about 2 mm inside a fifth of the radius); the lathe profile stops before it
    keep = pts[:, 0] >= 0.22 * R
    prof = pts[keep]
    segs = fit_open(prof, TOL_PROF)
    err = dist_to(prof, segs)
    return {'centre': [float(c[0]), float(c[1])], 'radius': R, 'iconRadius': 0.22 * R, 'samples': prof.tolist(),
            'fitted': [s.tolist() for s in segs], 'maxError': err}


def main():
    assert len(sys.argv) == 3, __doc__
    objs = load(sys.argv[1])
    out_dir = sys.argv[2]
    report = {'source': os.path.basename(sys.argv[1]) + ' by Coucou, sent 2026-11-27 10:56', 'units': 'Blender units (m); x right, z up; depth toward the camera',
              'tolerance': {'outline': TOL, 'profile': TOL_PROF}, 'shapes': {}}
    for role, obj in objs.items():
        p2 = obj['cage'][:, [0, 2]]
        loops = boundary_loops(obj['faces'], p2)
        items = []
        for lp in loops:
            P = p2[lp]
            if area(P) < 0:
                P = P[::-1]
            # without subdivision the outline is the cage polygon itself: straight segments
            exact = bspline_loop_to_bezier(P) if obj['subsurf'] > 0 else [np.array([P[i], P[i] + (P[(i + 1) % len(P)] - P[i]) / 3, P[i] + 2 * (P[(i + 1) % len(P)] - P[i]) / 3, P[(i + 1) % len(P)]]) for i in range(len(P))]
            dense = resample(sample(exact, 200), 0.0005, closed=True)
            items.append({'cage': P, 'exact': exact, 'dense': dense, 'area': abs(area(P)), 'straight': obj['subsurf'] == 0})
        items.sort(key=lambda it: -it['area'])
        obj['loops'] = items
        shapes = []
        for k, it in enumerate(items):
            role_k = 'outline' if k == 0 else 'hole'
            symmetric = obj['mirrored'] and it['dense'][:, 0].min() < -1e-6 and it['dense'][:, 0].max() > 1e-6
            if it['straight']:
                fitted = it['exact']
            else:
                fitted = fit_mirrored(it['dense'], TOL) if symmetric else fit_closed(it['dense'], TOL)
            err = dist_to(it['dense'], fitted)
            it['fitted'] = fitted
            shapes.append({'role': role_k, 'cageVertices': len(it['cage']), 'exactSegments': len(it['exact']), 'fittedSegments': len(fitted),
                           'maxError': err, 'symmetric': bool(symmetric),
                           'exact': [s.tolist() for s in it['exact']], 'fitted': [s.tolist() for s in fitted]})
            print('%-8s %-7s cage %3d -> exact %3d segments -> fitted %2d segments, max error %.3f mm%s' % (
                role, role_k, len(it['cage']), len(it['exact']), len(fitted), err * 1000, ', mirrored half' if symmetric else ''))
        entry = {'object': obj['name'], 'loops': shapes}
        if role == 'plate':
            entry['edges'] = edge_profiles(obj)
        if role in ('play', 'forward', 'back'):
            entry['lathe'] = lathe_profile(obj)
            print('%-8s lathe   radius %.2f mm, %d segments, max error %.3f mm' % (role, entry['lathe']['radius'] * 1000, len(entry['lathe']['fitted']), entry['lathe']['maxError'] * 1000))
        report['shapes'][role] = entry
    with open(os.path.join(out_dir, 'fitted_curves.json'), 'w', encoding='ascii') as f:
        json.dump(report, f, indent=1)
    with open(os.path.join(out_dir, 'fitted_curves.js'), 'w', encoding='ascii') as f:
        f.write('/* written by fit_curves.py from Coucou\'s test_UI_002.blend; do not edit */\nconst FITTED_CURVES = ' + json.dumps(report) + ';\n')
    preview(objs, report, out_dir)


def preview(objs, report, out_dir):
    S = 1500.0
    W, H = int(1.26 * S), int(0.12 * S)
    img = Image.new('RGB', (W, H), (24, 22, 30))
    d = ImageDraw.Draw(img)

    def px(p):
        return (W / 2 + p[0] * S, H - 12 - p[1] * S)
    colours = {'case': (130, 190, 150), 'plate': (210, 140, 220), 'window': (110, 140, 230), 'play': (250, 160, 90), 'forward': (250, 110, 110), 'back': (90, 220, 220)}
    for role in ('window', 'case', 'plate', 'play', 'forward', 'back'):
        for it in objs[role]['loops']:
            d.line([px(q) for q in sample(it['fitted'], 40)] + [px(it['fitted'][0][0])], fill=colours[role], width=2)
    img.save(os.path.join(out_dir, 'fit_preview_bar.png'))

    # the hump and the buttons up close: cage (grey), exact curve (thin white), fitted curve with its control points and handles
    Z = 9000.0
    cx, cz = 0.0, 0.045
    W2, H2 = 1300, 620
    img = Image.new('RGB', (W2, H2), (24, 22, 30))
    d = ImageDraw.Draw(img)

    def px2(p):
        return (W2 / 2 + (p[0] - cx) * Z, H2 / 2 - (p[1] - cz) * Z)
    for role in ('case', 'plate', 'play', 'forward', 'back'):
        for it in objs[role]['loops']:
            cage = [px2(q) for q in it['cage']]
            d.line(cage + [cage[0]], fill=(80, 80, 90), width=1)
            d.line([px2(q) for q in sample(it['exact'], 30)], fill=(235, 235, 235), width=1)
            for s in it['fitted']:
                d.line([px2(q) for q in bez(s, np.linspace(0, 1, 40))], fill=colours[role], width=2)
                a, b1, b2, b3 = [px2(q) for q in s]
                d.line([a, b1], fill=(255, 230, 120), width=1)
                d.line([b3, b2], fill=(255, 230, 120), width=1)
                d.ellipse([a[0] - 3, a[1] - 3, a[0] + 3, a[1] + 3], fill=(255, 255, 255))
    img.save(os.path.join(out_dir, 'fit_preview_hump.png'))

    # depth profiles at true scale (1 mm = 30 px both ways): samples (dots), fitted curves, control points and handles
    profiles = [('play: lathe, radius ->', report['shapes']['play']['lathe'], colours['play']),
                ('forward and back: lathe, radius ->', report['shapes']['forward']['lathe'], colours['forward']),
                ('plate top edge, plain parts: inward from the edge ->', report['shapes']['plate']['edges']['topRoll'], colours['plate']),
                ('plate top edge over the hump: inward from the edge ->', report['shapes']['plate']['edges']['topRollHump'], colours['plate']),
                ('plate around the play hole: outward from the hole ->', report['shapes']['plate']['edges']['holeCup'], colours['plate'])]
    k_mm = 30000.0
    img = Image.new('RGB', (840, 120 * len(profiles) + 20), (24, 22, 30))
    d = ImageDraw.Draw(img)
    for k, (label, pr, col) in enumerate(profiles):
        ox, oy = 30, 60 + k * 120

        def px3(p):
            return (ox + p[0] * k_mm, oy - p[1] * k_mm)
        d.line([(ox, oy), (ox + 780, oy)], fill=(60, 60, 70))
        for q in pr['samples']:
            x, y = px3(q)
            d.ellipse([x - 2, y - 2, x + 2, y + 2], fill=(190, 190, 190))
        for s in pr['fitted']:
            s = np.array(s)
            d.line([px3(q) for q in bez(s, np.linspace(0, 1, 30))], fill=col, width=2)
            a, b1, b2, b3 = [px3(q) for q in s]
            d.line([a, b1], fill=(255, 230, 120), width=1)
            d.line([b3, b2], fill=(255, 230, 120), width=1)
            d.ellipse([a[0] - 3, a[1] - 3, a[0] + 3, a[1] + 3], fill=(255, 255, 255))
        d.text((ox, oy - 52), label + '  (%d segments; 1 mm = 30 px)' % len(pr['fitted']), fill=(210, 210, 210))
    img.save(os.path.join(out_dir, 'fit_preview_profiles.png'))


main()
