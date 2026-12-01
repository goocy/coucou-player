"""Minimal reader for a Blender 5.x .blend file (header 'BLENDER17-01', 64-bit little endian, large block headers).

Reads the file's own description of its structs (SDNA) and gives each block's structs as dicts.
python -I blendread.py <file.blend.zst> -> prints objects, meshes and modifiers
"""
import struct
import sys

import zstandard


def load(path):
    with open(path, 'rb') as f:
        raw = zstandard.ZstdDecompressor().stream_reader(f, read_across_frames=True).read()
    assert raw[:7] == b'BLENDER', raw[:12]
    assert raw[7:9] == b'17' and raw[9:12] == b'-01', raw[:17]
    return raw


class Blend:
    def __init__(self, raw):
        self.raw = raw
        self.blocks = []
        pos = 17
        while True:
            code, sdna, old, length, nr = struct.unpack_from('<4siQqq', raw, pos)
            pos += 32
            code = code.rstrip(b'\0').decode('ascii')
            self.blocks.append({'code': code, 'sdna': sdna, 'old': old, 'len': length, 'nr': nr, 'pos': pos})
            if code == 'ENDB':
                break
            pos += length
        self.by_addr = {b['old']: b for b in self.blocks}
        self.parse_sdna([b for b in self.blocks if b['code'] == 'DNA1'][0])

    def parse_sdna(self, b):
        # alignment inside the SDNA counts from the block's start, which itself is not aligned in the file
        r = self.raw[b['pos']:b['pos'] + b['len']]
        p = 0
        assert r[p:p + 8] == b'SDNANAME', r[p:p + 8]
        p += 8

        def strings(p, n):
            out = []
            for _ in range(n):
                e = r.index(b'\0', p)
                out.append(r[p:e].decode('latin-1'))
                p = e + 1
            return out, (p + 3) & ~3
        n, = struct.unpack_from('<i', r, p)
        self.names, p = strings(p + 4, n)
        assert r[p:p + 4] == b'TYPE'
        n, = struct.unpack_from('<i', r, p + 4)
        self.types, p = strings(p + 8, n)
        assert r[p:p + 4] == b'TLEN'
        self.tlen = list(struct.unpack_from('<%dh' % n, r, p + 4))
        p = (p + 4 + 2 * n + 3) & ~3
        assert r[p:p + 4] == b'STRC', r[p:p + 4]
        n, = struct.unpack_from('<i', r, p + 4)
        p += 8
        self.structs = []
        self.struct_of_type = {}
        for i in range(n):
            t, nf = struct.unpack_from('<hh', r, p)
            p += 4
            fields = []
            for _ in range(nf):
                ft, fn = struct.unpack_from('<hh', r, p)
                p += 4
                fields.append((self.types[ft], self.names[fn]))
            self.structs.append((self.types[t], fields))
            self.struct_of_type[self.types[t]] = i

    def field_size(self, tname, fname):
        if fname.startswith('*') or fname.startswith('(*'):
            base = 8
        else:
            base = self.tlen[self.types.index(tname)]
        count = 1
        rest = fname
        while '[' in rest:
            a = rest.index('[')
            b = rest.index(']', a)
            count *= int(rest[a + 1:b])
            rest = rest[b + 1:]
        return base, count

    def read(self, sidx, pos):
        """One struct at byte position pos, as a dict of field name (without * or [..]) -> value."""
        tname, fields = self.structs[sidx]
        out = {}
        p = pos
        for ft, fn in fields:
            base, count = self.field_size(ft, fn)
            key = fn
            for ch in '*()':
                key = key.replace(ch, '')
            if '[' in key:
                key = key[:key.index('[')]
            size = base * count
            if fn.startswith('*') or fn.startswith('(*'):
                vals = struct.unpack_from('<%dQ' % count, self.raw, p)
            elif ft in ('char', 'uchar', 'int8_t', 'uint8_t'):
                vals = self.raw[p:p + size]
                if ft == 'char' and count > 1:
                    vals = vals.split(b'\0')[0].decode('latin-1')
            elif ft in ('short', 'ushort', 'int16_t', 'uint16_t'):
                vals = struct.unpack_from('<%d%s' % (count, 'h' if ft in ('short', 'int16_t') else 'H'), self.raw, p)
            elif ft in ('int', 'int32_t', 'uint', 'uint32_t'):
                vals = struct.unpack_from('<%d%s' % (count, 'i' if ft in ('int', 'int32_t') else 'I'), self.raw, p)
            elif ft == 'float':
                vals = struct.unpack_from('<%df' % count, self.raw, p)
            elif ft == 'double':
                vals = struct.unpack_from('<%dd' % count, self.raw, p)
            elif ft in ('int64_t', 'uint64_t'):
                vals = struct.unpack_from('<%dq' % count, self.raw, p)
            elif ft in self.struct_of_type and count == 1:
                vals = self.read(self.struct_of_type[ft], p)
            else:
                vals = ('<' + ft + '>', size)
            if isinstance(vals, tuple) and len(vals) == 1 and not (isinstance(vals[0], str) and vals[0].startswith('<')):
                vals = vals[0]
            out[key] = vals
            p += size
        return out

    def struct_name(self, block):
        return self.structs[block['sdna']][0]

    def get(self, block, i=0):
        return self.read(block['sdna'], block['pos'] + i * self.tlen[self.types.index(self.struct_name(block))])


if __name__ == '__main__':
    bl = Blend(load(sys.argv[1]))
    counts = {}
    for b in bl.blocks:
        counts[b['code']] = counts.get(b['code'], 0) + 1
    print('blocks', counts)
    for b in bl.blocks:
        if b['code'] == 'OB':
            o = bl.get(b)
            mods = []
            m = o['modifiers']['first']
            while m:
                mb = bl.by_addr[m]
                md = bl.get(mb)
                mods.append((bl.struct_name(mb), md['modifier']['name'] if 'modifier' in md else '?'))
                m = md['modifier']['next'] if 'modifier' in md else 0
            data = bl.by_addr.get(o['data'])
            print('OB', o['id']['name'], 'type', o['type'], 'data', bl.struct_name(data) if data else None, 'loc', [round(v, 3) for v in o['loc']], 'rot', [round(v, 3) for v in o['rot']], 'scale', [round(v, 3) for v in o['scale']], 'parent', o['parent'] != 0, 'mods', mods)
        if b['code'] == 'ME':
            me = bl.get(b)
            print('ME', me['id']['name'], 'verts', me['verts_num'], 'faces', me['faces_num'], 'corners', me['corners_num'])
