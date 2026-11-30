"""Writes an iTunes Library.xml for a library already scanned into a Coucou database, to test the iTunes import.

Usage: python make_itunes_xml.py <library.db> <out.xml>

Reads only the database (never the music folders), and refuses to write the XML on the drive of a library folder. Each library
track gets one XML track, chosen by a fixed random seed:
  path      the right Location, percent-encoded as iTunes writes it (some with file:/// instead of file://localhost/,
            some with the letters' case changed, which Windows ignores)
  moved     a Location in a folder that does not exist, with the track's own tags, to be matched by tags
  lost      a Location that does not exist and tags no library track has
  cloud     no Location at all
and two internet radio streams (http Locations) are added. Every track gets random play and skip counts, a rating,
dates added and last played. The outcome the import should report is printed, worked out from the database.
"""
import datetime
import os
import plistlib
import random
import sqlite3
import sys
import urllib.parse

SAFE = "/:!$&'()*+,;=@"


def file_url(path, style):
    url_path = urllib.parse.quote(path.replace('\\', '/'), safe=SAFE)
    return ('file:///' if style else 'file://localhost/') + url_path


def norm(s):
    return s.strip().lower() if s is not None and s.strip() else None


def key(artist, album, title, track):
    k = (norm(artist), norm(album), norm(title), track)
    return None if None in k else k


def when(rng, start_year):
    start = datetime.datetime(start_year, 1, 1)
    return start + datetime.timedelta(seconds=rng.randrange(int((datetime.datetime(2026, 11, 1) - start).total_seconds())))


def main():
    assert len(sys.argv) == 3, __doc__
    db_path, out = sys.argv[1], os.path.abspath(sys.argv[2])
    db = sqlite3.connect('file:' + urllib.parse.quote(os.path.abspath(db_path).replace('\\', '/')) + '?mode=ro', uri=True)
    folders = [r[0] for r in db.execute('SELECT path FROM folders')]
    assert folders, 'the database has no library folder'
    for f in folders:
        assert os.path.normcase(os.path.splitdrive(out)[0]) != os.path.normcase(os.path.splitdrive(f)[0]), 'refusing to write on the drive of the library folder ' + f
    rows = db.execute('SELECT t.path, t.artist, t.album, t.title, t.track FROM tracks t JOIN folders f ON f.path = t.root ORDER BY t.path').fetchall()
    assert rows, 'the database has no tracks'
    rng = random.Random(261125)
    kinds = rng.choices(['path', 'moved', 'lost', 'cloud'], [84, 8, 4, 4], k=len(rows))
    # the import matches by tags only among the library tracks no XML track matched by path
    keys = {}
    for r, kind in zip(rows, kinds):
        k = key(*r[1:])
        if k is not None and kind != 'path':
            keys[k] = keys.get(k, 0) + 1

    tracks = {}
    made = {'path': 0, 'moved': 0, 'lost': 0, 'cloud': 0, 'stream': 0}
    expect = {'matched by path': 0, 'matched by tags': 0, 'no match': 0, 'ambiguous': 0, 'missing fields': 0, 'no Location': 0, 'not a file': 0}
    for n, ((path, artist, album, title, track), kind) in enumerate(zip(rows, kinds)):
        made[kind] += 1
        plays = rng.choice([0, 0, 1, 2, 3, 5, 8, 13, 21, 40, 75, 150])
        t = {'Track ID': n + 1, 'Name': title if title is not None else os.path.splitext(os.path.basename(path))[0], 'Kind': 'MPEG audio file',
             'Date Added': when(rng, 2008)}
        if artist is not None:
            t['Artist'] = artist
        if album is not None:
            t['Album'] = album
        if track is not None:
            t['Track Number'] = track
        if plays:
            t['Play Count'] = plays
            t['Play Date UTC'] = when(rng, 2015)
        skips = rng.choice([0, 0, 0, 1, 2, 6])
        if skips:
            t['Skip Count'] = skips
        rating = rng.choice([None, None, 20, 40, 60, 80, 100])
        if rating is not None:
            t['Rating'] = rating
            if rng.random() < 0.1:
                t['Rating Computed'] = True
        if kind == 'path':
            p = path
            if rng.random() < 0.05:
                p = p[0].lower() + ''.join(c.upper() if c.isascii() else c for c in p[1:])
            t['Location'] = file_url(p, rng.random() < 0.3)
            expect['matched by path'] += 1
        elif kind == 'moved':
            t['Location'] = file_url('D:\\Old Müsic\\Ärchiv ' + str(n) + '\\' + os.path.basename(path), rng.random() < 0.3)
            k = key(artist, album, t['Name'], track)
            if k is None:
                expect['missing fields'] += 1
            elif k not in keys:
                expect['no match'] += 1  # untitled in the library: the XML's Name is the file name, which no tag holds
            elif keys[k] > 1:
                expect['ambiguous'] += 1
            else:
                expect['matched by tags'] += 1
        elif kind == 'lost':
            t['Location'] = file_url('E:\\Verschwunden\\Café ' + str(n) + '\\lost song.mp3', False)
            t['Name'] = 'Lost song ' + str(n)
            t['Artist'] = 'Nobody ' + str(n)
            t['Album'] = 'Nowhere'
            t['Track Number'] = 1
            expect['no match'] += 1
        else:
            expect['no Location'] += 1
        tracks[str(n + 1)] = t
    for i, url in enumerate(['http://radio.example.com/stream.mp3', 'https://radio.example.com/jazz']):
        tid = len(rows) + 1 + i
        tracks[str(tid)] = {'Track ID': tid, 'Name': 'Radio ' + str(i), 'Kind': 'Internet audio stream', 'Location': url, 'Date Added': when(rng, 2010)}
        made['stream'] += 1
        expect['not a file'] += 1
    lib = {'Major Version': 1, 'Minor Version': 1, 'Application Version': '12.13.2.3', 'Show Content Ratings': True,
           'Music Folder': file_url(folders[0] + '\\', False), 'Library Persistent ID': 'C0C0C0C0C0C0C0C0', 'Tracks': tracks,
           'Playlists': [{'Name': 'Library', 'Master': True, 'Playlist ID': 1, 'Playlist Items': [{'Track ID': int(k)} for k in tracks]}]}
    with open(out, 'wb') as f:
        plistlib.dump(lib, f, sort_keys=False)
    print('wrote {} tracks to {}'.format(len(tracks), out))
    print('made: ' + ', '.join('{} {}'.format(k, v) for k, v in made.items()))
    print('expected: ' + ', '.join('{} {}'.format(k, v) for k, v in expect.items()))


if __name__ == '__main__':
    main()
