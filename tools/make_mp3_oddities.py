"""Generates MP3 files with the oddities real collections carry, for testing the decoder and the tag scan.

Usage: python make_mp3_oddities.py <output folder>

The output folder must not exist yet. Every file holds a few seconds of two tones (440 Hz left, 660 Hz right) and
the tags title, artist "Oddity Test" and album "MP3 Oddities", unless its oddity is about the tags. The base audio is
encoded with ffmpeg (LAME, shine, Media Foundation, the MP2 encoder); tags and the oddities that no encoder writes
(unsynchronisation, a second tag, junk before the first frame, APE and Lyrics3 tags, VBRI, CRC, free format, dual
channel, damaged frames) are written byte by byte here. `expect.txt` in the folder says for each file what it tests.
"""
import os
import random
import struct
import subprocess
import sys
import tempfile

SECONDS = 6


def ffmpeg(args):
    proc = subprocess.run(['ffmpeg', '-hide_banner', '-loglevel', 'error', '-y'] + args, capture_output=True)
    if proc.returncode != 0:
        raise RuntimeError('ffmpeg failed: ' + ' '.join(args) + '\n' + proc.stderr.decode('utf-8', 'replace'))


def encode(tmp, name, rate, channels, codec_args, fmt='mp3'):
    """Two tones at `rate`, encoded with `codec_args`, no tags; returns the bytes."""
    out = os.path.join(tmp, name)
    src = ['-f', 'lavfi', '-i', 'sine=frequency=440:sample_rate=%d:duration=%d' % (rate, SECONDS),
           '-f', 'lavfi', '-i', 'sine=frequency=660:sample_rate=%d:duration=%d' % (rate, SECONDS)]
    mix = ['-filter_complex', '[0:a][1:a]amerge=inputs=2[a]', '-map', '[a]', '-ac', str(channels)]
    tagless = ['-map_metadata', '-1']
    if fmt == 'mp3':
        tagless += ['-id3v2_version', '0', '-write_id3v1', '0']
    ffmpeg(src + mix + codec_args + tagless + ['-f', fmt, out])
    with open(out, 'rb') as f:
        return f.read()


def lame(tmp, name, rate=44100, channels=2, extra=None):
    return encode(tmp, name, rate, channels, ['-c:a', 'libmp3lame', '-b:a', '128k'] + (extra if extra is not None else []))


def picture(tmp, megapixels_side):
    """A JPEG of noise, so it is large and full of 0xFF bytes."""
    out = os.path.join(tmp, 'noise.jpg')
    ffmpeg(['-f', 'lavfi', '-i', 'nullsrc=s=%dx%d,geq=random(1)*255:128:128' % (megapixels_side, megapixels_side), '-frames:v', '1', '-q:v', '1', out])
    with open(out, 'rb') as f:
        return f.read()


# ---------- MPEG frames ----------
BITRATES = {  # (MPEG-1?, layer) -> kbps by index
    (True, 3): [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320],
    (True, 2): [0, 32, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384],
    (False, 3): [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160],
}
RATES = {3: [44100, 48000, 32000], 2: [22050, 24000, 16000], 0: [11025, 12000, 8000]}


def header(b, i):
    """The fields of the frame header at b[i], or None when there is no header there."""
    if i + 4 > len(b) or b[i] != 0xFF or (b[i + 1] & 0xE0) != 0xE0:
        return None
    version = (b[i + 1] >> 3) & 3
    layer = 4 - ((b[i + 1] >> 1) & 3)
    br_idx = b[i + 2] >> 4
    sr_idx = (b[i + 2] >> 2) & 3
    if version == 1 or layer == 4 or br_idx == 15 or sr_idx == 3:
        return None
    mpeg1 = version == 3
    rate = RATES[version][sr_idx]
    kbps = BITRATES[(mpeg1, layer if mpeg1 else 3)][br_idx]
    pad = (b[i + 2] >> 1) & 1
    mode = b[i + 3] >> 6
    if layer == 3:
        length = (144 if mpeg1 else 72) * kbps * 1000 // rate + pad
    else:
        length = 144 * kbps * 1000 // rate + pad
    side = (32 if mode != 3 else 17) if mpeg1 else (17 if mode != 3 else 9)
    return {'mpeg1': mpeg1, 'layer': layer, 'kbps': kbps, 'rate': rate, 'pad': pad, 'mode': mode, 'len': length, 'side': side,
            'crc': (b[i + 1] & 1) == 0, 'br_idx': br_idx}


def frames(b):
    """Offsets of the frames of a tagless stream that starts with a frame."""
    out = []
    i = 0
    while i < len(b):
        h = header(b, i)
        assert h is not None, 'no frame at %d of %d' % (i, len(b))
        assert h['len'] > 0, 'free-format frame in the input'
        out.append(i)
        i += h['len']
    assert i == len(b), 'the last frame runs past the end'
    return out


def crc16(data):
    crc = 0xFFFF
    for byte in data:
        crc ^= byte << 8
        for _ in range(8):
            crc = ((crc << 1) ^ 0x8005) if crc & 0x8000 else (crc << 1)
            crc &= 0xFFFF
    return crc


def protected(b):
    """MPEG-1 layer 3 at 48 kHz encoded without the bit reservoir, rewritten with a CRC in every frame: each frame
    moves up one bitrate step to make room, and the rest is filled with zeros (ancillary data)."""
    out = bytearray()
    for i in frames(b):
        h = header(b, i)
        assert h['mpeg1'] and h['layer'] == 3 and h['rate'] == 48000 and h['pad'] == 0, 'protected() takes MPEG-1 layer 3 at 48 kHz'
        idx = h['br_idx'] + 1
        hdr = bytearray(b[i:i + 4])
        hdr[1] &= 0xFE                       # protection bit 0: a CRC follows
        hdr[2] = (idx << 4) | (hdr[2] & 0x0F)
        side = b[i + 4:i + 4 + h['side']]
        assert side[0] == 0 and (side[1] & 0x80) == 0, 'main_data_begin is 0 without the bit reservoir'
        rest = b[i + 4 + h['side']:i + h['len']]
        new_len = 144 * BITRATES[(True, 3)][idx] * 1000 // 48000
        frame = hdr + struct.pack('>H', crc16(bytes(hdr[2:4]) + side)) + side + rest
        assert len(frame) <= new_len
        out += frame + bytes(new_len - len(frame))
    return bytes(out)


def free_format(b, length):
    """The same kind of stream turned into free format: bitrate index 0, every frame padded to `length` bytes."""
    out = bytearray()
    for i in frames(b):
        h = header(b, i)
        assert h['pad'] == 0 and h['len'] <= length
        hdr = bytearray(b[i:i + 4])
        hdr[2] &= 0x0F
        out += hdr + b[i + 4:i + h['len']] + bytes(length - h['len'])
    return bytes(out)


def dual_channel(b):
    """Stereo encoded without joint stereo is bit for bit dual channel apart from the mode bits."""
    out = bytearray(b)
    for i in frames(b):
        assert out[i + 3] >> 6 == 0, 'plain stereo'
        out[i + 3] = (out[i + 3] & 0x3F) | 0x80
    return bytes(out)


def damaged(b, rnd):
    """Overwrites the main data of three frames in the middle with noise and the header of a fourth with garbage."""
    out = bytearray(b)
    fs = frames(b)
    for k in (len(fs) // 3, len(fs) // 2, len(fs) // 2 + 1):
        i = fs[k]
        h = header(b, i)
        for j in range(i + 4 + h['side'], i + h['len']):
            out[j] = rnd.randrange(256)
    i = fs[2 * len(fs) // 3]
    out[i:i + 4] = b'\x12\x34\x56\x78'
    return bytes(out)


def bad_side_info(b, rnd):
    """Fills the side information of every tenth frame from the middle on with noise, so their Huffman data is
    read with impossible lengths: the decoder reports those packets as damaged."""
    out = bytearray(b)
    fs = frames(b)
    for k in range(len(fs) // 2, len(fs), 10):
        i = fs[k]
        h = header(b, i)
        for j in range(i + 4, i + 4 + h['side']):
            out[j] = rnd.randrange(256)
    return bytes(out)


def vbri(b):
    """A VBR stream whose first frame is LAME's Xing frame, with that frame rewritten as a Fraunhofer VBRI frame."""
    fs = frames(b)
    first = fs[0]
    h = header(b, first)
    xing_at = first + 4 + h['side']
    assert b[xing_at:xing_at + 4] in (b'Xing', b'Info'), 'the first frame is a Xing frame'
    frame = bytearray(b[first:first + h['len']])
    frame[4:] = bytes(len(frame) - 4)
    body = b'VBRI' + struct.pack('>HHHIIHHHH', 1, 0x2400, 75, len(b), len(fs) - 1, 0, 1, 2, 1)
    frame[36:36 + len(body)] = body
    return bytes(frame) + b[first + h['len']:]


# ---------- tags ----------
def synchsafe(n):
    assert n < 1 << 28
    return bytes([(n >> 21) & 0x7F, (n >> 14) & 0x7F, (n >> 7) & 0x7F, n & 0x7F])


def unsync(data):
    out = bytearray()
    for k, byte in enumerate(data):
        out.append(byte)
        if byte == 0xFF and (k + 1 == len(data) or data[k + 1] >= 0xE0 or data[k + 1] == 0x00):
            out.append(0x00)
    return bytes(out)


def text_frames(title):
    return [('TIT2', title), ('TPE1', 'Oddity Test'), ('TALB', 'MP3 Oddities'), ('TPE2', 'Oddity Test')]


def id3v2(version, title, pic=None, unsync_whole=False, unsync_frames=False, extended=False, footer=False, padding=0, size_error=0):
    """An ID3v2.2, 2.3 or 2.4 tag. Text in UTF-16 with BOM (2.2 and 2.3) or UTF-8 (2.4)."""
    body = bytearray()
    frames_ = []
    for fid, text in text_frames(title):
        payload = (b'\x03' + text.encode('utf-8')) if version == 4 else (b'\x01' + text.encode('utf-16'))
        frames_.append((fid, payload))
    if pic is not None:
        if version == 2:
            frames_.append(('PIC', b'\x00JPG\x03\x00' + pic))
        else:
            frames_.append(('APIC', b'\x00image/jpeg\x00\x03\x00' + pic))
    for fid, payload in frames_:
        if version == 2:
            names = {'TIT2': 'TT2', 'TPE1': 'TP1', 'TALB': 'TAL', 'TPE2': 'TP2', 'PIC': 'PIC'}
            body += names[fid].encode('ascii') + struct.pack('>I', len(payload))[1:] + payload
        elif version == 3:
            body += fid.encode('ascii') + struct.pack('>I', len(payload)) + b'\x00\x00' + payload
        else:
            flags = b'\x00\x00'
            if unsync_frames:
                payload = unsync(payload)
                flags = b'\x00\x02'
            body += fid.encode('ascii') + synchsafe(len(payload)) + flags + payload
    if extended:
        assert version == 4
        body = synchsafe(6) + b'\x01\x00' + body
    if unsync_whole:
        assert version in (2, 3)
        body = unsync(bytes(body))
    body += bytes(padding)
    flags = (0x80 if unsync_whole or unsync_frames else 0) | (0x40 if extended else 0) | (0x10 if footer else 0)
    size = len(body) + size_error
    tag = b'ID3' + bytes([version, 0, flags]) + synchsafe(size) + bytes(body)
    if footer:
        tag += b'3DI' + bytes([version, 0, flags]) + synchsafe(size)
    return tag


def id3v1(title):
    def field(s, n):
        raw = s.encode('latin-1')[:n]
        return raw + bytes(n - len(raw))
    return b'TAG' + field(title, 30) + field('Oddity Test', 30) + field('MP3 Oddities', 30) + b'2026' + field('', 28) + b'\x00\x01' + b'\xff'


def apev2(title, with_header=True):
    items = bytearray()
    for key, val in (('Title', title), ('Artist', 'Oddity Test'), ('Album', 'MP3 Oddities')):
        v = val.encode('utf-8')
        items += struct.pack('<II', len(v), 0) + key.encode('ascii') + b'\x00' + v
    size = len(items) + 32
    flags_footer = 0x80000000 if with_header else 0
    footer = b'APETAGEX' + struct.pack('<IIII', 2000, size, 3, flags_footer) + bytes(8)
    head = b'APETAGEX' + struct.pack('<IIII', 2000, size, 3, 0xA0000000) + bytes(8) if with_header else b''
    return head + bytes(items) + footer


def lyrics3v2(title):
    fields = b'IND0000210' + b'ETT' + ('%05d' % len(title)).encode('ascii') + title.encode('latin-1') + b'LYR00011[00:01]la la'
    body = b'LYRICSBEGIN' + fields
    return body + ('%06d' % len(body)).encode('ascii') + b'LYRICS200'


def main():
    out = sys.argv[1]
    os.makedirs(out)
    rnd = random.Random(26112026)
    files = []

    def put(name, data, what):
        with open(os.path.join(out, name), 'wb') as f:
            f.write(data)
        files.append('%s: %s' % (name, what))

    with tempfile.TemporaryDirectory() as tmp:
        cbr = lame(tmp, 'cbr.mp3')
        vbr = encode(tmp, 'vbr.mp3', 44100, 2, ['-c:a', 'libmp3lame', '-q:a', '4'])
        vbr_bare = encode(tmp, 'vbr_bare.mp3', 44100, 2, ['-c:a', 'libmp3lame', '-q:a', '4', '-write_xing', '0'])
        cbr_bare = lame(tmp, 'cbr_bare.mp3', extra=['-write_xing', '0'])
        nores48 = lame(tmp, 'nores48.mp3', rate=48000, extra=['-reservoir', '0', '-write_xing', '0'])
        nojoint = lame(tmp, 'nojoint.mp3', extra=['-joint_stereo', '0', '-write_xing', '0'])
        pic = picture(tmp, 1600)
        small = picture(tmp, 200)
        t = lambda n: id3v2(3, n, small)

        put('01 plain CBR.mp3', t('Plain CBR') + cbr, 'baseline: LAME 128 kbps CBR with an Info frame, ID3v2.3 with a small cover')
        put('02 VBR Xing.mp3', t('VBR Xing') + vbr, 'LAME VBR with a Xing frame')
        put('03 VBR VBRI.mp3', t('VBR VBRI') + vbri(vbr), 'VBR with a Fraunhofer VBRI frame instead of Xing')
        put('04 VBR no header.mp3', t('VBR no header') + vbr_bare, 'VBR without any Xing or VBRI frame')
        put('05 ID3v2.3 big cover.mp3', id3v2(3, 'ID3v2.3 big cover', pic) + cbr, 'ID3v2.3 with a cover of %d bytes' % len(pic))
        put('06 ID3v2.3 unsynchronised.mp3', id3v2(3, 'ID3v2.3 unsynchronised', pic, unsync_whole=True) + cbr, 'ID3v2.3, whole tag unsynchronised, big cover')
        put('07 ID3v2.4 unsynchronised frames.mp3', id3v2(4, 'ID3v2.4 unsynchronised frames', pic, unsync_frames=True) + cbr, 'ID3v2.4 with every frame unsynchronised, big cover')
        put('08 ID3v2.4 extended header and footer.mp3', id3v2(4, 'ID3v2.4 extended header and footer', small, extended=True, footer=True) + cbr, 'ID3v2.4 with an extended header and a footer')
        put('09 ID3v2.2.mp3', id3v2(2, 'ID3v2.2', small) + cbr, 'ID3v2.2 (three-letter frames, as old iTunes wrote)')
        put('10 two ID3v2 tags.mp3', id3v2(4, 'Two ID3v2 tags', small) + id3v2(3, 'Two ID3v2 tags (second)', small) + cbr, 'an ID3v2.4 tag followed by a second ID3v2.3 tag')
        put('11 ID3v2 size too small.mp3', id3v2(3, 'ID3v2 size too small', pic, size_error=-3000) + cbr, 'ID3v2.3 whose size field is 3000 bytes short, so cover bytes follow the tag')
        put('12 zeros before audio.mp3', t('Zeros before audio') + bytes(4096) + cbr, '4096 zero bytes between the tag and the first frame')
        junk = bytearray(rnd.randrange(256) for _ in range(4096))
        for k in range(0, 4000, 333):
            junk[k:k + 4] = b'\xff\xfb\x90\x64'
        put('13 junk with false syncs before audio.mp3', t('Junk with false syncs') + bytes(junk) + cbr, '4096 random bytes with false frame headers between the tag and the first frame')
        put('14 APEv2 at the end.mp3', t('APEv2 at the end') + cbr + apev2('APEv2 at the end') + id3v1('APEv2 at the end'), 'APEv2 tag (header and footer) then ID3v1 at the end')
        put('15 APEv2 at the start.mp3', apev2('APEv2 at the start') + cbr, 'APEv2 tag at the start of the file, no ID3v2')
        put('16 Lyrics3v2.mp3', t('Lyrics3v2') + cbr + lyrics3v2('Lyrics3v2') + id3v1('Lyrics3v2'), 'Lyrics3v2 block then ID3v1 at the end')
        put('17 ID3v1 only.mp3', cbr + id3v1('ID3v1 only'), 'only an ID3v1 tag')
        put('18 no tags.mp3', cbr, 'no tags at all')
        put('19 ID3v2.4 at the end.mp3', cbr + id3v2(4, 'ID3v2.4 at the end', small, footer=True), 'an ID3v2.4 tag with footer appended at the end, none at the start')
        put('20 ID3v2 1 MB padding.mp3', id3v2(3, 'ID3v2 1 MB padding', small, padding=1 << 20) + cbr, 'ID3v2.3 with 1 MB of padding')
        for rate, label in ((48000, 'MPEG-1 48 kHz'), (32000, 'MPEG-1 32 kHz'), (22050, 'MPEG-2 22 kHz'), (16000, 'MPEG-2 16 kHz'), (11025, 'MPEG-2.5 11 kHz'), (8000, 'MPEG-2.5 8 kHz')):
            data = encode(tmp, 'r%d.mp3' % rate, rate, 2, ['-c:a', 'libmp3lame', '-b:a', '64k' if rate < 32000 else '128k'])
            put('21 %s.mp3' % label, t(label) + data, '%s, %d Hz' % (label, rate))
        put('22 mono.mp3', t('Mono') + lame(tmp, 'mono.mp3', channels=1), 'mono')
        put('23 dual channel.mp3', t('Dual channel') + dual_channel(nojoint), 'dual-channel mode (stereo without joint stereo, mode bits set to dual channel)')
        put('24 CRC.mp3', t('CRC') + protected(nores48), 'every frame protected by a CRC-16 (MPEG-1 48 kHz)')
        put('25 free format.mp3', t('Free format') + free_format(nores48, 432), 'free format: bitrate index 0, 432-byte frames (144 kbps at 48 kHz)')
        put('26 layer II named mp3.mp3', t('Layer II') + encode(tmp, 'l2.mp3', 44100, 2, ['-c:a', 'mp2', '-b:a', '192k'], fmt='mp2'), 'MPEG-1 layer II audio in a file named .mp3')
        put('27 MP3 in WAV.mp3', encode(tmp, 'wav.wav', 44100, 2, ['-c:a', 'libmp3lame', '-b:a', '128k'], fmt='wav'), 'MP3 audio inside a RIFF WAVE file named .mp3')
        put('28 truncated.mp3', t('Truncated') + cbr[:len(cbr) - 200], 'the last frame cut off by 200 bytes')
        put('29 damaged frames.mp3', t('Damaged frames') + damaged(cbr_bare, rnd), 'three frames with noise for main data and one broken frame header in the middle')
        put('30 shine.mp3', t('Shine') + encode(tmp, 'shine.mp3', 44100, 2, ['-c:a', 'libshine', '-b:a', '128k']), 'encoded with shine (fixed point, no bit reservoir)')
        put('31 Media Foundation.mp3', t('Media Foundation') + encode(tmp, 'mf.mp3', 44100, 2, ['-c:a', 'mp3_mf', '-b:a', '128k']), "encoded with Windows' Media Foundation MP3 encoder")
        put('32 UPPER CASE.MP3', t('Upper case extension') + cbr, 'the extension in capitals')
        whole = id3v2(3, 'ID3v2 size misses the cover', pic)
        cover_at = len(id3v2(3, 'ID3v2 size misses the cover'))
        short = bytearray(whole)
        short[6:10] = synchsafe(cover_at - 10)
        put('33 ID3v2 size misses the cover.mp3', bytes(short) + cbr, 'ID3v2.3 whose size field ends before its %d-byte cover frame, which so lies as junk before the first frame' % len(pic))
        put('34 damaged side information.mp3', t('Damaged side information') + bad_side_info(cbr_bare, rnd), 'every tenth frame of the second half with noise for side information')
    with open(os.path.join(out, 'expect.txt'), 'w', encoding='utf-8') as f:
        f.write('\n'.join(files) + '\n')
    print('\n'.join(files))


if __name__ == '__main__':
    main()
