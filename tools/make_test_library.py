"""Generates a test library of a given number of tracks shaped like a real collection, for step 2's measurements.

Usage: python make_test_library.py <output folder> <tracks>

The output folder must not exist. Short (3 s) tone files, mostly MP3 with FLAC, M4A/AAC, Opus and WAV, covers embedded.
Kinds of album, in a fixed rotation (the counts are printed at the end and written to manifest.txt):
  album        10 tracks, album artist set, in <Artist>/<Year> - <Album>/
  multidisc    2 discs of 8 tracks in <Album>/CD1 and <Album>/CD2 with disc numbers; every other one has no album artist
  reissue      the same artist and title twice, in two folders, with different years (original and remaster)
  compilation  10 tracks, no album artist, a different track artist on every track
  untagged     8 files without any tags or cover, named "Track NN"
  single       one file alone in its folder, tagged
"""
import os
import sys
from concurrent.futures import ThreadPoolExecutor

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from make_test_audio import encode, make_cover, run, tag_args, tone_input  # noqa: E402

MIX = ['mp3'] * 12 + ['flac'] * 3 + ['m4a'] * 3 + ['opus'] * 1 + ['wav'] * 1
GENRES = ['Rock', 'Jazz', 'Hip Hop', 'Electronic', 'Folk', 'Soul', 'Ambient', 'Classical', 'Funk', 'Punk']
ROTATION = ['album'] * 8 + ['single'] * 10 + ['multidisc', 'reissue', 'compilation', 'untagged']


def main():
    assert len(sys.argv) == 3, __doc__
    root, target = sys.argv[1], int(sys.argv[2])
    assert not os.path.exists(root), 'output folder exists already: ' + root
    lib = os.path.join(root, 'library')
    work = os.path.join(root, 'work')
    os.makedirs(lib)
    os.makedirs(work)
    covers = []
    for i in range(20):
        p = os.path.join(work, 'cover{:02d}.jpg'.format(i))
        make_cover(p, i, 300)
        covers.append(p)
    templates = {}
    tjobs = []
    for fmt in sorted(set(MIX)):
        for c in range(len(covers)):
            dest = os.path.join(work, '{}-{:02d}.{}'.format(fmt, c, fmt))
            templates[(fmt, c)] = dest
            if fmt != 'opus':
                tjobs.append((tone_input(110 + 20 * c, 3), fmt, covers[c], {}, dest))
    with ThreadPoolExecutor(16) as pool:
        list(pool.map(lambda j: encode(*j), tjobs))

    jobs = []
    counts = {}
    n = 0
    tracks = 0

    def add(folder, name, fmt, c, tags):
        """tags None: a file without any tags or cover."""
        os.makedirs(folder, exist_ok=True)
        dest = os.path.join(folder, name + '.' + fmt)
        if tags is None:
            if fmt == 'opus':
                jobs.append(lambda: encode(tone_input(110 + 20 * c, 3), 'opus', None, {}, dest))
            else:
                jobs.append(['-i', templates[(fmt, c)], '-map', '0:a', '-c', 'copy', '-map_metadata', '-1', dest])
        elif fmt == 'opus':
            jobs.append(lambda: encode(tone_input(110 + 20 * c, 3), 'opus', covers[c], tags, dest))
        else:
            jobs.append(['-i', templates[(fmt, c)], '-map', '0', '-c', 'copy'] + (['-disposition:v', 'attached_pic'] if fmt in ('mp3', 'flac', 'm4a') else [])
                        + tag_args(tags) + [dest])

    while tracks < target:
        kind = ROTATION[n % len(ROTATION)]
        fmt = MIX[n % len(MIX)]
        c = n % len(covers)
        artist = 'Artist {:04d}'.format(n // 7)
        year = 1955 + n % 71
        genre = GENRES[n % len(GENRES)]
        title = 'Album {:05d}'.format(n)
        base = os.path.join(lib, artist)
        if kind == 'album':
            for t in range(10):
                add(os.path.join(base, '{} - {}'.format(year, title)), '{:02d} Song {}'.format(t + 1, t + 1), fmt, c,
                    {'title': 'Song {} of {}'.format(t + 1, title), 'artist': artist, 'album_artist': artist, 'album': title, 'track': '{}/10'.format(t + 1), 'date': str(year), 'genre': genre})
            tracks += 10
        elif kind == 'single':
            add(os.path.join(base, 'Single {:05d}'.format(n)), '01 ' + title, fmt, c,
                {'title': 'Single ' + title, 'artist': artist, 'album': 'Single ' + title, 'track': '1', 'date': str(year), 'genre': genre})
            tracks += 1
        elif kind == 'multidisc':
            with_aa = (n // len(ROTATION)) % 2 == 0
            for disc in (1, 2):
                for t in range(8):
                    tags = {'title': 'Disc {} Song {}'.format(disc, t + 1), 'artist': artist, 'album': title, 'track': '{}/8'.format(t + 1), 'disc': '{}/2'.format(disc), 'date': str(year), 'genre': genre}
                    if with_aa:
                        tags['album_artist'] = artist
                    add(os.path.join(base, title, 'CD{}'.format(disc)), '{:02d} Disc {} Song {}'.format(t + 1, disc, t + 1), fmt, c, tags)
            tracks += 16
        elif kind == 'reissue':
            for y, label in ((year, ''), (year + 30, ' (Remaster)')):
                for t in range(10):
                    add(os.path.join(base, '{} - {}{}'.format(y, title, label)), '{:02d} Song {}'.format(t + 1, t + 1), fmt, (c + (1 if label else 0)) % len(covers),
                        {'title': 'Song {} of {}'.format(t + 1, title), 'artist': artist, 'album_artist': artist, 'album': title, 'track': '{}/10'.format(t + 1), 'date': str(y), 'genre': genre})
            tracks += 20
        elif kind == 'compilation':
            for t in range(10):
                add(os.path.join(lib, 'Compilations', title), '{:02d} Song {}'.format(t + 1, t + 1), fmt, c,
                    {'title': 'Song {}'.format(t + 1), 'artist': 'Artist {:04d}'.format((n * 13 + t * 7) % 5000), 'album': 'Hits ' + title, 'track': '{}/10'.format(t + 1), 'date': str(year), 'genre': genre})
            tracks += 10
        elif kind == 'untagged':
            for t in range(8):
                add(os.path.join(lib, 'Unsorted', 'Folder {:05d}'.format(n)), 'Track {:02d}'.format(t + 1), fmt, c, None)
            tracks += 8
        counts[kind] = counts.get(kind, 0) + 1
        n += 1

    with ThreadPoolExecutor(16) as pool:
        list(pool.map(lambda job: job() if callable(job) else run(job), jobs))
    files = sum(len(f) for _, _, f in os.walk(lib))
    with open(os.path.join(root, 'manifest.txt'), 'w', encoding='utf-8') as f:
        f.write('tracks {}\nfiles {}\n'.format(tracks, files))
        for k in sorted(counts):
            f.write('{} {}\n'.format(k, counts[k]))
    print(open(os.path.join(root, 'manifest.txt'), encoding='utf-8').read())


if __name__ == '__main__':
    main()
