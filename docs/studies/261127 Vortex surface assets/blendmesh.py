"""Read the meshes of Coucou's test_UI_002.blend (Blender 5.2) and evaluate them as he set them up:
mirror, then Catmull-Clark subdivision; solidify is skipped (a 2 mm shell does not change the front's height).

python -I blendmesh.py <file.blend.zst> <out.npz>
Writes, per object, the evaluated vertices in world space and the quads.
"""
import struct
import sys

import numpy as np

import blendread as B


class Scoped(B.Blend):
    """Blender 5 writes the same pointer values under different datablocks; resolve them within the datablock's own blocks."""
    def __init__(self, raw):
        super().__init__(raw)
        self.owner = []
        cur = -1
        for i, b in enumerate(self.blocks):
            if b['code'] != 'DATA':
                cur = i
            self.owner.append(cur)

    def deref(self, from_block, addr):
        o = self.owner[self.blocks.index(from_block)]
        found = [b for i, b in enumerate(self.blocks) if b['old'] == addr and (self.owner[i] == o or i == o)]
        assert len(found) == 1, ('pointer', addr, len(found))
        return found[0]

    def cstring(self, b):
        return self.raw[b['pos']:b['pos'] + b['len']].split(b'\0')[0].decode('utf-8')


def attributes(bl, mesh_block):
    me = bl.get(mesh_block)
    st = me['attribute_storage']
    ab = bl.deref(mesh_block, st['dna_attributes'])
    out = {}
    for i in range(st['dna_attributes_num']):
        a = bl.get(ab, i)
        name = bl.cstring(bl.deref(mesh_block, a['name']))
        if a['storage_type'] != b'\x00':
            # a single value for the whole domain (selection flags and the like); the geometry is always stored as arrays
            assert name not in ('position', '.corner_vert'), name
            out[name] = None
            continue
        arr_struct = bl.deref(mesh_block, a['data'])
        arr = bl.read(bl.struct_of_type['AttributeArray'], arr_struct['pos'])
        data = bl.deref(mesh_block, arr['data'])
        out[name] = (a['data_type'], arr['size'], bl.raw[data['pos']:data['pos'] + data['len']])
    return me, out


def mesh_geometry(bl, mesh_block):
    me, attrs = attributes(bl, mesh_block)
    _, n, raw = attrs['position']
    pos = np.frombuffer(raw, dtype='<f4', count=n * 3).reshape(n, 3).astype(np.float64)
    _, nc, raw = attrs['.corner_vert']
    corner_vert = np.frombuffer(raw, dtype='<i4', count=nc)
    offs_block = bl.deref(mesh_block, me['poly_offset_indices'])
    offs = np.frombuffer(bl.raw[offs_block['pos']:offs_block['pos'] + offs_block['len']], dtype='<i4', count=me['totpoly'] + 1)
    faces = [list(corner_vert[offs[i]:offs[i + 1]]) for i in range(me['totpoly'])]
    return pos, faces, sorted(attrs.keys())


def mirror(pos, faces, axis, tol):
    """Mirror across the object's local axis. As Blender's Mirror modifier does with merging on, a vertex whose mirror
    image lies within the modifier's tolerance is merged with it, on the plane."""
    n = len(pos)
    on_plane = np.abs(2 * pos[:, axis]) < tol
    pos = pos.copy()
    pos[on_plane, axis] = 0.0
    m = pos.copy()
    m[:, axis] = -m[:, axis]
    idx = np.where(on_plane, np.arange(n), np.arange(n) + n)
    allpos = np.vstack([pos, m])
    newfaces = faces + [[int(idx[v]) for v in reversed(f)] for f in faces]
    used = sorted(set(v for f in newfaces for v in f))
    remap = {v: i for i, v in enumerate(used)}
    return allpos[used], [[remap[v] for v in f] for f in newfaces]


def catmull_clark(pos, faces):
    nv = len(pos)
    face_pts = np.array([pos[f].mean(axis=0) for f in faces])
    edge_faces = {}
    for fi, f in enumerate(faces):
        for k in range(len(f)):
            e = tuple(sorted((f[k], f[(k + 1) % len(f)])))
            edge_faces.setdefault(e, []).append(fi)
    edges = list(edge_faces.keys())
    eidx = {e: i for i, e in enumerate(edges)}
    edge_pts = np.zeros((len(edges), 3))
    boundary_edge = np.zeros(len(edges), dtype=bool)
    for i, e in enumerate(edges):
        fs = edge_faces[e]
        mid = (pos[e[0]] + pos[e[1]]) / 2
        if len(fs) == 2:
            edge_pts[i] = (pos[e[0]] + pos[e[1]] + face_pts[fs[0]] + face_pts[fs[1]]) / 4
        else:
            edge_pts[i] = mid
            boundary_edge[i] = True
    v_faces = [[] for _ in range(nv)]
    for fi, f in enumerate(faces):
        for v in f:
            v_faces[v].append(fi)
    v_edges = [[] for _ in range(nv)]
    for i, e in enumerate(edges):
        v_edges[e[0]].append(i)
        v_edges[e[1]].append(i)
    new_v = np.zeros_like(pos)
    for v in range(nv):
        be = [i for i in v_edges[v] if boundary_edge[i]]
        if be:
            # boundary rule: keep the boundary a cubic curve
            nb = [edges[i][0] if edges[i][1] == v else edges[i][1] for i in be]
            if len(nb) == 2:
                new_v[v] = 0.75 * pos[v] + 0.125 * (pos[nb[0]] + pos[nb[1]])
            else:
                new_v[v] = pos[v]
            continue
        n = len(v_faces[v])
        F = face_pts[v_faces[v]].mean(axis=0)
        R = np.mean([(pos[edges[i][0]] + pos[edges[i][1]]) / 2 for i in v_edges[v]], axis=0)
        new_v[v] = (F + 2 * R + (n - 3) * pos[v]) / n
    allpos = np.vstack([new_v, edge_pts, face_pts])
    E0 = nv
    F0 = nv + len(edges)
    quads = []
    for fi, f in enumerate(faces):
        k = len(f)
        for j in range(k):
            a = f[j]
            e_next = eidx[tuple(sorted((f[j], f[(j + 1) % k])))]
            e_prev = eidx[tuple(sorted((f[(j - 1) % k], f[j])))]
            quads.append([a, E0 + e_next, F0 + fi, E0 + e_prev])
    return allpos, quads


def euler_matrix(rot):
    x, y, z = rot
    cx, sx, cy, sy, cz, sz = np.cos(x), np.sin(x), np.cos(y), np.sin(y), np.cos(z), np.sin(z)
    Rx = np.array([[1, 0, 0], [0, cx, -sx], [0, sx, cx]])
    Ry = np.array([[cy, 0, sy], [0, 1, 0], [-sy, 0, cy]])
    Rz = np.array([[cz, -sz, 0], [sz, cz, 0], [0, 0, 1]])
    return Rz @ Ry @ Rx  # Blender's default XYZ euler


def main():
    bl = Scoped(B.load(sys.argv[1]))
    result = {}
    for b in bl.blocks:
        if b['code'] != 'OB':
            continue
        o = bl.get(b)
        if o['type'] != 1:
            continue
        name = o['id']['name'][2:]
        meb = [x for x in bl.blocks if x['code'] == 'ME' and x['old'] == o['data']]
        assert len(meb) == 1, name
        pos, faces, attr_names = mesh_geometry(bl, meb[0])
        mods = []
        m = o['modifiers']['first']
        while m:
            mb = bl.deref(b, m)
            md = bl.get(mb)
            mods.append((bl.struct_name(mb), md))
            m = md['modifier']['next']
        for kind, md in mods:
            if kind == 'MirrorModifierData':
                axes = [i for i in range(3) if md['flag'] & (1 << (3 + i))] or [0]
                for ax in axes:
                    pos, faces = mirror(pos, faces, ax, md['tolerance'])
            elif kind == 'SubsurfModifierData':
                for _ in range(md['levels']):
                    pos, faces = catmull_clark(pos, faces)
        M = euler_matrix(o['rot']) * np.array(o['size'])[None, :]
        world = pos @ M.T + np.array(o['loc'])
        print(name, 'verts', len(world), 'faces', len(faces), 'mods', [k for k, _ in mods], 'bounds', world.min(0).round(4), world.max(0).round(4), 'attrs', attr_names)
        result[name + '|pos'] = world
        result[name + '|faces'] = np.array([f if len(f) == 4 else f[:3] + f[2:3] for f in faces])
    np.savez(sys.argv[2], **result)


if __name__ == '__main__':
    main()
