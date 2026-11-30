"""Generates test audio for the player with ffmpeg.

Usage: python make_test_audio.py <output folder> <scan albums>

Writes three folders under the output folder, which must not exist yet:
  showcase/   one album per format (MP3, FLAC, M4A/AAC, Opus, WAV), three tagged tracks each, covers embedded
              where the format takes one, plus the album "Gapless Test": two FLAC files cut at a sample from
              one continuous tone, so any gap at the change of track is audible as a click.
  scanset/    <scan albums> albums of ten tracks in a mix of formats (mostly MP3), for timing the tag scan.
  reference/  the uncut tone the two gapless files were cut from, to check decoded continuity against.
"""
import base64
import os
import struct
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor

RATE = 44100
GAPLESS_CUT = 220500  # sample index where track 2 starts: 5.0 s at 44.1 kHz


def run(args):
    proc = subprocess.run(['ffmpeg', '-hide_banner', '-loglevel', 'error', '-y'] + args, capture_output=True, text=True)
    if proc.returncode != 0:
        raise RuntimeError('ffmpeg failed: ' + ' '.join(args) + '\n' + proc.stderr)


def tone_expr(freq):
    # a tone with a little movement, so the spectrum display has something to show
    return ('0.30*sin(2*PI*{f}*t)*(0.65+0.35*sin(2*PI*1.5*t))+0.12*sin(2*PI*{f2}*t)+0.06*sin(2*PI*{f3}*t)'
            .format(f=freq, f2=freq * 2.5, f3=freq * 4))


def make_cover(path, seed, size):
    colours = ['0xd4a017', '0x3fae4a', '0x2f6fd0', '0xc0288f', '0xe05a2a', '0x6a3fd0', '0x1f9e9e', '0xb0b0b0']
    c0 = colours[seed % len(colours)]
    c1 = colours[(seed * 3 + 1) % len(colours)]
    run(['-f', 'lavfi', '-i', 'gradients=s={s}x{s}:c0={a}:c1={b}:seed={n}:type=radial'.format(s=size, a=c0, b=c1, n=seed),
         '-frames:v', '1', '-q:v', '4', path])


def picture_block(jpeg_path):
    """The FLAC PICTURE block that Ogg Opus files carry base64-encoded in METADATA_BLOCK_PICTURE."""
    with open(jpeg_path, 'rb') as f:
        data = f.read()
    mime = b'image/jpeg'
    desc = b'Cover (front)'
    block = struct.pack('>I', 3) + struct.pack('>I', len(mime)) + mime + struct.pack('>I', len(desc)) + desc
    block += struct.pack('>IIII', 0, 0, 0, 0) + struct.pack('>I', len(data)) + data
    return base64.b64encode(block).decode('ascii')


def tag_args(tags):
    out = []
    for key, value in tags.items():
        out += ['-metadata', '{}={}'.format(key, value)]
    return out


def encode(source_args, fmt, cover, tags, dest, audio_filter=None):
    """source_args: ffmpeg input arguments for the audio. cover: a jpeg path or None. audio_filter: an -af chain or None."""
    if fmt == 'mp3':
        args = source_args + (['-i', cover, '-map', '0:a', '-map', '1:v', '-c:v', 'copy', '-disposition:v', 'attached_pic',
                               '-metadata:s:v', 'comment=Cover (front)'] if cover else []) + ['-c:a', 'libmp3lame', '-b:a', '192k', '-id3v2_version', '3']
    elif fmt == 'flac':
        args = source_args + (['-i', cover, '-map', '0:a', '-map', '1:v', '-c:v', 'copy', '-disposition:v', 'attached_pic',
                               '-metadata:s:v', 'comment=Cover (front)'] if cover else []) + ['-c:a', 'flac']
    elif fmt == 'm4a':
        args = source_args + (['-i', cover, '-map', '0:a', '-map', '1:v', '-c:v', 'copy', '-disposition:v', 'attached_pic'] if cover else []) + ['-c:a', 'aac', '-b:a', '192k']
    elif fmt == 'opus':
        args = source_args + ['-c:a', 'libopus', '-b:a', '128k'] + (['-metadata', 'METADATA_BLOCK_PICTURE=' + picture_block(cover)] if cover else [])
    elif fmt == 'wav':
        args = source_args + ['-c:a', 'pcm_s16le']
    else:
        raise ValueError('format ' + fmt)
    run(args + (['-af', audio_filter] if audio_filter else []) + tag_args(tags) + [dest])


def tone_input(freq, seconds):
    return ['-f', 'lavfi', '-i', 'aevalsrc={}:s={}:d={}:c=stereo'.format(tone_expr(freq), RATE, seconds)]


def main():
    assert len(sys.argv) == 3, __doc__
    root = sys.argv[1]
    scan_albums = int(sys.argv[2])
    assert not os.path.exists(root), 'output folder exists already: ' + root
    showcase = os.path.join(root, 'showcase')
    scanset = os.path.join(root, 'scanset')
    reference = os.path.join(root, 'reference')
    covers = os.path.join(root, 'covers-src')
    for d in (showcase, scanset, reference, covers):
        os.makedirs(d)

    jobs = []
    cover_paths = []
    for i in range(20):
        p = os.path.join(covers, 'cover{:02d}.jpg'.format(i))
        make_cover(p, i, 300)
        cover_paths.append(p)

    # one album per format
    formats = [('mp3', 'MP3', 1994, 'Hip Hop'), ('flac', 'FLAC', 1979, 'Post-Punk'), ('m4a', 'M4A AAC', 2008, 'Electronic'),
               ('opus', 'Opus', 2019, 'Ambient'), ('wav', 'WAV', 1971, 'Soul')]
    for n, (fmt, label, year, genre) in enumerate(formats):
        folder = os.path.join(showcase, label + ' Album')
        os.makedirs(folder)
        for t in range(3):
            tags = {'title': '{} Tone {}'.format(label, t + 1), 'artist': 'Test Signals ' + label, 'album_artist': 'Test Signals ' + label,
                    'album': label + ' Album', 'track': '{}/3'.format(t + 1), 'date': str(year), 'genre': genre}
            dest = os.path.join(folder, '{:02d} {} Tone {}.{}'.format(t + 1, label, t + 1, fmt))
            jobs.append((tone_input(220 * (n + 1) + 55 * t, 8), fmt, cover_paths[n], tags, dest))

    # gapless: one continuous pure tone, cut at a sample into two FLAC files
    ref = os.path.join(reference, 'gapless-source.wav')
    run(['-f', 'lavfi', '-i', 'aevalsrc=0.4*sin(2*PI*441*t):s={}:d=10:c=stereo'.format(RATE), '-c:a', 'pcm_s16le', ref])
    gap_folder = os.path.join(showcase, 'Gapless Test')
    os.makedirs(gap_folder)
    for t, trim in enumerate(['atrim=end_sample={}'.format(GAPLESS_CUT), 'atrim=start_sample={},asetpts=PTS-STARTPTS'.format(GAPLESS_CUT)]):
        tags = {'title': 'Continuous Tone, part {}'.format(t + 1), 'artist': 'Test Signals', 'album_artist': 'Test Signals',
                'album': 'Gapless Test', 'track': '{}/2'.format(t + 1), 'date': '2026', 'genre': 'Test'}
        jobs.append((['-i', ref], 'flac', cover_paths[7], tags, os.path.join(gap_folder, '{:02d} Continuous Tone part {}.flac'.format(t + 1, t + 1)), trim))

    with ThreadPoolExecutor(16) as pool:
        list(pool.map(lambda j: encode(*j), jobs))

    # scan set: templates per (format, cover), then each file is a stream copy of a template with its own tags
    templates = os.path.join(root, 'templates')
    os.makedirs(templates)
    mix = ['mp3'] * 12 + ['flac'] * 3 + ['m4a'] * 3 + ['opus'] * 1 + ['wav'] * 1
    tjobs = []
    for fmt in sorted(set(mix)):
        for c in range(len(cover_paths)):
            tjobs.append((tone_input(110 + 20 * c, 6), fmt, cover_paths[c], {}, os.path.join(templates, '{}-{:02d}.{}'.format(fmt, c, fmt))))
    with ThreadPoolExecutor(16) as pool:
        list(pool.map(lambda j: encode(*j), tjobs))

    copies = []
    for a in range(scan_albums):
        fmt = mix[a % len(mix)]
        c = a % len(cover_paths)
        folder = os.path.join(scanset, 'Artist {:03d}'.format(a // 3), 'Album {:04d}'.format(a))
        os.makedirs(folder)
        for t in range(10):
            tags = {'title': 'Track {} of album {}'.format(t + 1, a), 'artist': 'Artist {:03d}'.format(a // 3), 'album_artist': 'Artist {:03d}'.format(a // 3),
                    'album': 'Album {:04d}'.format(a), 'track': '{}/10'.format(t + 1), 'date': str(1960 + a % 66), 'genre': ['Rock', 'Jazz', 'Hip Hop', 'Electronic', 'Folk'][a % 5]}
            dest = os.path.join(folder, '{:02d} Track {}.{}'.format(t + 1, t + 1, fmt))
            if fmt == 'opus':
                # ffmpeg reads an Ogg cover as a picture stream it cannot write back by stream copy, so Opus files are encoded each time
                copies.append(lambda c=c, tags=tags, dest=dest: encode(tone_input(110 + 20 * c, 6), 'opus', cover_paths[c], tags, dest))
                continue
            src = os.path.join(templates, '{}-{:02d}.{}'.format(fmt, c, fmt))
            copies.append(['-i', src, '-map', '0', '-c', 'copy'] + (['-disposition:v', 'attached_pic'] if fmt in ('mp3', 'flac', 'm4a') else []) + tag_args(tags)
                          + [dest])
    with ThreadPoolExecutor(16) as pool:
        list(pool.map(lambda job: job() if callable(job) else run(job), copies))
    print('showcase files:', sum(len(f) for _, _, f in os.walk(showcase)))
    print('scanset files:', sum(len(f) for _, _, f in os.walk(scanset)))


if __name__ == '__main__':
    main()
