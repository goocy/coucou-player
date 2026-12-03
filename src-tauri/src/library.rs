//! The library: the audio files under the library folders, their tags read with lofty into SQLite, covers written
//! once to a folder with their colours, and the settings the page keeps between runs.

use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf, MAIN_SEPARATOR};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Instant, UNIX_EPOCH};

use lofty::picture::PictureType;
use lofty::prelude::*;
use rayon::prelude::*;
use rusqlite::{params, Connection};
use serde::Serialize;

pub const AUDIO_EXTENSIONS: [&str; 8] = ["mp3", "flac", "m4a", "mp4", "aac", "opus", "ogg", "wav"];
const BATCH: usize = 500;
const SCHEMA: i64 = 5;

/// Opens the database, creating it. Layouts 2 to 4 become 5 and keep their tracks: 3 added the stats table, 4 let a
/// stats row hold a rating set in the app without imported play counts (4 also had a table of first sightings, never
/// released, which 5 drops), and 5 adds each file's creation time on disk (the date added of a file no import has
/// dated), its label and catalogue number, and the saved playlists. Tracks kept from before 5 have no creation time:
/// the next scan reads their labels and dates them without reading the rest of the file again. An older layout is
/// rebuilt (its tracks are read again by a scan); a newer one, written by a later version of the app, is refused.
pub fn open_db(path: &Path) -> Result<Connection, String> {
    let db = Connection::open(path).map_err(|e| format!("open {}: {e}", path.display()))?;
    db.busy_timeout(std::time::Duration::from_secs(30)).map_err(|e| e.to_string())?;
    let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0)).map_err(|e| e.to_string())?;
    if version > SCHEMA {
        return Err(format!("{} has layout {version}, newer than this version of the app knows ({SCHEMA})", path.display()));
    }
    db.execute_batch("PRAGMA journal_mode = WAL;").map_err(|e| e.to_string())?;
    if version < 2 {
        db.execute_batch("DROP TABLE IF EXISTS tracks; DROP TABLE IF EXISTS covers;").map_err(|e| e.to_string())?;
    }
    if version == 3 {
        // layout 3 required play and skip counts in every stats row
        db.execute_batch(
            "BEGIN;
             CREATE TABLE stats4 (path TEXT PRIMARY KEY, plays INTEGER, rating INTEGER NOT NULL, last_played INTEGER, added INTEGER, skips INTEGER);
             INSERT INTO stats4 (path, plays, rating, last_played, added, skips) SELECT path, plays, rating, last_played, added, skips FROM stats;
             DROP TABLE stats;
             ALTER TABLE stats4 RENAME TO stats;
             COMMIT;",
        )
        .map_err(|e| format!("upgrade the stats table: {e}"))?;
    }
    if (2..=4).contains(&version) {
        db.execute_batch(
            "ALTER TABLE tracks ADD COLUMN created INTEGER;
             ALTER TABLE tracks ADD COLUMN label TEXT;
             ALTER TABLE tracks ADD COLUMN catalog TEXT;
             DROP TABLE IF EXISTS seen;",
        )
        .map_err(|e| format!("add the creation time and the label to the tracks: {e}"))?;
    }
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS tracks (
            path TEXT PRIMARY KEY, root TEXT NOT NULL, folder TEXT NOT NULL, mtime INTEGER NOT NULL, size INTEGER NOT NULL,
            title TEXT, artist TEXT, album_artist TEXT, album TEXT, track INTEGER, disc INTEGER, year INTEGER, genre TEXT,
            release_id TEXT, duration_ms INTEGER, sample_rate INTEGER, channels INTEGER, cover TEXT, cover_error TEXT, error TEXT,
            created INTEGER, label TEXT, catalog TEXT);
         CREATE INDEX IF NOT EXISTS tracks_root ON tracks(root);
         CREATE TABLE IF NOT EXISTS covers (name TEXT PRIMARY KEY, bg_h REAL, bg_s REAL, ac_h REAL, ac_s REAL);
         CREATE TABLE IF NOT EXISTS folders (path TEXT PRIMARY KEY);
         CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
         -- play statistics, keyed by the track's path; no foreign key, so a rescan that rewrites a track keeps them.
         -- An iTunes import writes every column; a rating set in the app writes the rating alone (plays and skips null).
         CREATE TABLE IF NOT EXISTS stats (path TEXT PRIMARY KEY, plays INTEGER, rating INTEGER NOT NULL,
            last_played INTEGER, added INTEGER, skips INTEGER);
         -- saved playlists: a name and its entries in order, each a file path; kept apart from the tracks, so a file
         -- that leaves the library and comes back keeps its place
         CREATE TABLE IF NOT EXISTS playlists (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE, saved INTEGER NOT NULL);
         CREATE TABLE IF NOT EXISTS playlist_entries (playlist INTEGER NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
            pos INTEGER NOT NULL, path TEXT NOT NULL, PRIMARY KEY (playlist, pos));",
    )
    .map_err(|e| format!("create tables: {e}"))?;
    db.execute_batch("PRAGMA foreign_keys = ON;").map_err(|e| e.to_string())?;
    if version != SCHEMA {
        db.execute_batch(&format!("PRAGMA user_version = {SCHEMA};")).map_err(|e| e.to_string())?;
    }
    Ok(db)
}

// ---------- folders and settings ----------

/// Whether `path` lies below `folder`; a drive root such as "D:\" already ends in the separator.
pub fn inside(path: &str, folder: &str) -> bool {
    if !(path.len() > folder.len() && path.starts_with(folder)) {
        return false;
    }
    folder.ends_with(MAIN_SEPARATOR) || path[folder.len()..].starts_with(MAIN_SEPARATOR)
}

pub fn inside_or_same(path: &str, folder: &str) -> bool {
    path == folder || inside(path, folder)
}

pub fn folders(db: &Connection) -> Result<Vec<String>, String> {
    let mut stmt = db.prepare("SELECT path FROM folders ORDER BY path").map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], |r| r.get::<_, String>(0)).map_err(|e| e.to_string())?;
    rows.collect::<Result<_, _>>().map_err(|e| e.to_string())
}

/// Adds a library folder. A folder inside another library folder, or one that holds another, is refused.
pub fn add_folder(db: &Connection, path: &str) -> Result<(), String> {
    for f in folders(db)? {
        if f == path || inside(path, &f) {
            return Err(format!("{path} is already in the library (inside {f})"));
        }
        if inside(&f, path) {
            return Err(format!("{path} holds the library folder {f}; remove that one first"));
        }
    }
    db.execute("INSERT INTO folders (path) VALUES (?1)", params![path]).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn remove_folder(db: &Connection, path: &str) -> Result<usize, String> {
    let n = db.execute("DELETE FROM tracks WHERE root = ?1", params![path]).map_err(|e| e.to_string())?;
    let f = db.execute("DELETE FROM folders WHERE path = ?1", params![path]).map_err(|e| e.to_string())?;
    if f != 1 {
        return Err(format!("{path} is not a library folder"));
    }
    Ok(n)
}

pub fn settings(db: &Connection) -> Result<HashMap<String, String>, String> {
    let mut stmt = db.prepare("SELECT key, value FROM settings").map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))).map_err(|e| e.to_string())?;
    rows.collect::<Result<_, _>>().map_err(|e| e.to_string())
}

pub fn set_settings(db: &mut Connection, values: &HashMap<String, String>) -> Result<(), String> {
    let tx = db.transaction().map_err(|e| e.to_string())?;
    for (k, v) in values {
        tx.execute("INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value", params![k, v])
            .map_err(|e| e.to_string())?;
    }
    tx.commit().map_err(|e| e.to_string())
}

// ---------- the scan ----------

#[derive(Default)]
struct Row {
    path: String,
    folder: String,
    mtime: i64,
    size: i64,
    created: i64,
    label: Option<String>,
    catalog: Option<String>,
    title: Option<String>,
    artist: Option<String>,
    album_artist: Option<String>,
    album: Option<String>,
    track: Option<u32>,
    disc: Option<u32>,
    year: Option<i32>,
    genre: Option<String>,
    release_id: Option<String>,
    duration_ms: Option<i64>,
    sample_rate: Option<u32>,
    channels: Option<u8>,
    cover: Option<String>,
    new_cover: Option<(String, Palette)>,
    cover_error: Option<String>,
    error: Option<String>,
}

#[derive(Serialize, Clone)]
pub struct Progress {
    pub root: String,
    pub phase: String,
    pub done: usize,
    pub total: usize,
}

#[derive(Serialize, Clone, Default)]
pub struct ScanSummary {
    pub root: String,
    pub sub: String,
    pub found: usize,
    pub read: usize,
    pub unchanged: usize,
    /// files kept from before layout 5 whose label and catalogue number were read (and their creation time taken)
    pub labels: usize,
    /// files whose creation time alone was taken or changed
    pub dated: usize,
    pub removed: usize,
    pub errors: usize,
    pub cover_errors: usize,
    /// folders that could not be read; their tracks stay in the library as they were
    pub unreadable: Vec<String>,
    pub first_errors: Vec<String>,
    /// every unreadable file and cover, for the log; the page gets only the first ten
    #[serde(skip)]
    pub all_errors: Vec<String>,
    pub seconds: f64,
    pub seconds_per_thousand: f64,
    pub cancelled: bool,
}

fn is_audio(path: &Path) -> bool {
    match path.extension().and_then(|e| e.to_str()) {
        Some(ext) => AUDIO_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()),
        None => false,
    }
}

/// The file's modification time (ms), size, and creation time on disk (Unix seconds): Windows sets the creation time when
/// the file first appears on that disk (a copy from elsewhere is created anew, a move within the disk keeps it), and the
/// library takes it as the date added of a file no iTunes or MusicBee import has dated.
fn stamp(meta: &std::fs::Metadata) -> Result<(i64, i64, i64), String> {
    let modified = meta.modified().map_err(|e| e.to_string())?;
    let mtime = modified.duration_since(UNIX_EPOCH).map_err(|e| e.to_string())?.as_millis() as i64;
    let created = meta.created().map_err(|e| format!("creation time: {e}"))?;
    let created = created.duration_since(UNIX_EPOCH).map_err(|e| format!("creation time: {e}"))?.as_secs() as i64;
    Ok((mtime, meta.len() as i64, created))
}

/// What a file kept from an earlier scan needs: nothing, its creation time alone, or its labels (layout 5 is the first to
/// read them) together with its creation time.
struct Known {
    mtime: i64,
    size: i64,
    created: Option<i64>,
    failed: bool,
}

/// Brings the library up to date for `sub`, a folder at or below the library folder `root`: reads new and changed
/// files, drops the rows of files that are gone, and leaves alone what lies in folders it could not read. Commits every
/// BATCH files, and stops between batches when `cancel` is set, so an interrupted scan keeps what it has read.
pub fn scan(db: &mut Connection, root: &str, sub: &str, covers: &Path, cancel: &AtomicBool, progress: &dyn Fn(Progress)) -> Result<ScanSummary, String> {
    assert!(inside_or_same(sub, root), "{sub} is not inside the library folder {root}");
    let started = Instant::now();
    let mut sum = ScanSummary { root: root.to_string(), sub: sub.to_string(), ..Default::default() };
    std::fs::create_dir_all(covers).map_err(|e| format!("create {}: {e}", covers.display()))?;
    progress(Progress { root: root.to_string(), phase: "looking for files".into(), done: 0, total: 0 });
    let mut files = Vec::new();
    let mut unreadable_paths: Vec<String> = Vec::new();
    // Links are not followed: following them makes walkdir open every folder to detect loops, and an unreadable
    // folder then fails without a path, which would have to protect the whole scan from removing anything.
    for entry in walkdir::WalkDir::new(sub) {
        let entry = match entry {
            Ok(e) => e,
            Err(e) => {
                // the error names the folder or file it could not read; without a path it concerns the walk's start
                let at = match e.path() {
                    Some(p) => p.display().to_string(),
                    None => sub.to_string(),
                };
                sum.unreadable.push(format!("{at}: {e}"));
                unreadable_paths.push(at);
                continue;
            }
        };
        if entry.file_type().is_file() && is_audio(entry.path()) {
            if files.len() % 1000 == 999 {
                // a stop during the walk ends the scan before anything is removed, since the list is incomplete
                if cancel.load(Ordering::Acquire) {
                    sum.cancelled = true;
                    sum.found = files.len();
                    sum.seconds = started.elapsed().as_secs_f64();
                    return Ok(sum);
                }
                progress(Progress { root: root.to_string(), phase: "looking for files".into(), done: files.len() + 1, total: 0 });
            }
            match entry.metadata().map_err(|e| e.to_string()).and_then(|m| stamp(&m)) {
                Ok((mtime, size, created)) => files.push((entry.into_path(), mtime, size, created)),
                Err(e) => {
                    sum.unreadable.push(format!("{}: {e}", entry.path().display()));
                    unreadable_paths.push(entry.path().display().to_string());
                }
            }
        }
    }
    let known: HashMap<String, Known> = {
        let mut stmt = db.prepare("SELECT path, mtime, size, created, error IS NOT NULL FROM tracks WHERE root = ?1").map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![root], |r| Ok((r.get::<_, String>(0)?, Known { mtime: r.get(1)?, size: r.get(2)?, created: r.get(3)?, failed: r.get(4)? })))
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<HashMap<_, _>, _>>().map_err(|e| e.to_string())?
            .into_iter()
            .filter(|(p, _)| sub == root || inside(p, sub))
            .collect()
    };
    sum.found = files.len();
    let found: HashSet<String> = files.iter().map(|(p, _, _, _)| p.display().to_string()).collect();
    let gone: Vec<&String> = known
        .keys()
        .filter(|p| !found.contains(*p) && !unreadable_paths.iter().any(|u| *p == u || inside(p, u)))
        .collect();
    {
        let tx = db.transaction().map_err(|e| e.to_string())?;
        for p in &gone {
            tx.execute("DELETE FROM tracks WHERE path = ?1", params![p]).map_err(|e| e.to_string())?;
        }
        tx.commit().map_err(|e| e.to_string())?;
    }
    sum.removed = gone.len();
    // new and changed files are read in full; unchanged ones kept from before layout 5 get their labels read and their
    // creation time taken; an unchanged one whose creation time changed (or an unreadable one without it) gets it alone
    let mut todo = Vec::new();
    let mut light = Vec::new();
    let mut redated = Vec::new();
    for (p, m, s, c) in files {
        match known.get(&p.display().to_string()) {
            Some(k) if k.mtime == m && k.size == s => match k.created {
                None if !k.failed => light.push((p, c)),
                Some(old) if old == c => {}
                _ => redated.push((p, c)),
            },
            _ => todo.push((p, m, s, c)),
        }
    }
    sum.unchanged = sum.found - todo.len() - light.len();
    {
        let tx = db.transaction().map_err(|e| e.to_string())?;
        for (p, c) in &redated {
            tx.execute("UPDATE tracks SET created = ?2 WHERE path = ?1", params![p.display().to_string(), c]).map_err(|e| e.to_string())?;
        }
        tx.commit().map_err(|e| e.to_string())?;
    }
    sum.dated = redated.len();
    if !light.is_empty() {
        progress(Progress { root: root.to_string(), phase: "reading labels".into(), done: 0, total: light.len() });
    }
    for (n, batch) in light.chunks(BATCH).enumerate() {
        if cancel.load(Ordering::Acquire) {
            sum.cancelled = true;
            sum.seconds = started.elapsed().as_secs_f64();
            return Ok(sum);
        }
        let read: Vec<Result<(Option<String>, Option<String>), String>> = batch.par_iter().map(|(p, _)| read_labels(p)).collect();
        let tx = db.transaction().map_err(|e| e.to_string())?;
        for ((p, c), r) in batch.iter().zip(read) {
            let path = p.display().to_string();
            match r {
                Ok((label, catalog)) => {
                    tx.execute("UPDATE tracks SET label = ?2, catalog = ?3, created = ?4 WHERE path = ?1", params![path, label, catalog, c])
                        .map_err(|e| e.to_string())?;
                }
                Err(e) => {
                    // the file read before and fails now: it is listed as unreadable, like a file the full read fails on
                    sum.errors += 1;
                    let line = format!("unreadable file {path}: {e}");
                    if sum.first_errors.len() < 10 {
                        sum.first_errors.push(line.clone());
                    }
                    sum.all_errors.push(line);
                    tx.execute("UPDATE tracks SET error = ?2, created = ?3 WHERE path = ?1", params![path, e, c]).map_err(|e| e.to_string())?;
                }
            }
        }
        tx.commit().map_err(|e| e.to_string())?;
        sum.labels += batch.len();
        progress(Progress { root: root.to_string(), phase: "reading labels".into(), done: (n * BATCH + batch.len()).min(light.len()), total: light.len() });
    }
    let known_covers: HashSet<String> = {
        let mut stmt = db.prepare("SELECT name FROM covers").map_err(|e| e.to_string())?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0)).map_err(|e| e.to_string())?;
        rows.collect::<Result<_, _>>().map_err(|e| e.to_string())?
    };
    let written: Mutex<HashSet<String>> = Mutex::new(known_covers);
    progress(Progress { root: root.to_string(), phase: "reading tags".into(), done: 0, total: todo.len() });
    for (n, batch) in todo.chunks(BATCH).enumerate() {
        if cancel.load(Ordering::Acquire) {
            sum.cancelled = true;
            break;
        }
        let rows: Vec<Row> = batch.par_iter().map(|(p, m, s, c)| read_file(p, *m, *s, *c, covers, &written)).collect();
        let tx = db.transaction().map_err(|e| e.to_string())?;
        {
            let mut ins = tx
                .prepare(
                    "INSERT OR REPLACE INTO tracks (path, root, folder, mtime, size, title, artist, album_artist, album, track, disc, year, genre,
                     release_id, duration_ms, sample_rate, channels, cover, cover_error, error, created, label, catalog)
                     VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22,?23)",
                )
                .map_err(|e| e.to_string())?;
            let mut pal = tx
                .prepare("INSERT OR REPLACE INTO covers (name, bg_h, bg_s, ac_h, ac_s) VALUES (?1,?2,?3,?4,?5)")
                .map_err(|e| e.to_string())?;
            for r in &rows {
                if let Some(e) = &r.error {
                    sum.errors += 1;
                    let line = format!("unreadable file {}: {e}", r.path);
                    if sum.first_errors.len() < 10 {
                        sum.first_errors.push(line.clone());
                    }
                    sum.all_errors.push(line);
                }
                if let Some(e) = &r.cover_error {
                    sum.cover_errors += 1;
                    let line = format!("unreadable cover in {}: {e}", r.path);
                    if sum.first_errors.len() < 10 {
                        sum.first_errors.push(line.clone());
                    }
                    sum.all_errors.push(line);
                }
                if let Some((name, p)) = &r.new_cover {
                    pal.execute(params![name, p.bg_h, p.bg_s, p.ac_h, p.ac_s]).map_err(|e| e.to_string())?;
                }
                ins.execute(params![
                    r.path, root, r.folder, r.mtime, r.size, r.title, r.artist, r.album_artist, r.album, r.track, r.disc, r.year, r.genre,
                    r.release_id, r.duration_ms, r.sample_rate, r.channels, r.cover, r.cover_error, r.error, r.created, r.label, r.catalog
                ])
                .map_err(|e| e.to_string())?;
            }
        }
        tx.commit().map_err(|e| e.to_string())?;
        sum.read += batch.len();
        progress(Progress { root: root.to_string(), phase: "reading tags".into(), done: (n * BATCH + batch.len()).min(todo.len()), total: todo.len() });
    }
    sum.seconds = started.elapsed().as_secs_f64();
    sum.seconds_per_thousand = if sum.read == 0 { 0.0 } else { sum.seconds / sum.read as f64 * 1000.0 };
    Ok(sum)
}

/// A file that cannot be read still gets its row, with the reason in `error`, so the scan names it instead of
/// silently leaving it out; the library view skips such rows and the summary counts them.
fn read_file(path: &Path, mtime: i64, size: i64, created: i64, covers: &Path, written: &Mutex<HashSet<String>>) -> Row {
    let folder = path.parent().expect("a file has a parent folder").display().to_string();
    let mut row = Row { path: path.display().to_string(), folder, mtime, size, created, ..Default::default() };
    if let Err(e) = fill_tags(&mut row, path, covers, written) {
        row.error = Some(e);
    }
    row
}

fn fill_tags(row: &mut Row, path: &Path, covers: &Path, written: &Mutex<HashSet<String>>) -> Result<(), String> {
    let tf = lofty::read_from_path(path).map_err(|e| e.to_string())?;
    let props = tf.properties();
    row.duration_ms = Some(props.duration().as_millis() as i64);
    row.sample_rate = props.sample_rate();
    row.channels = props.channels();
    let Some(tag) = tf.primary_tag().or_else(|| tf.first_tag()) else { return Ok(()) };
    let text = |s: Option<std::borrow::Cow<'_, str>>| s.map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
    row.title = text(tag.title());
    row.artist = text(tag.artist());
    row.album = text(tag.album());
    row.album_artist = tag.get_string(ItemKey::AlbumArtist).map(|s| s.trim().to_string()).filter(|v| !v.is_empty());
    row.genre = text(tag.genre());
    row.track = tag.track();
    row.disc = tag.disk();
    row.release_id = tag.get_string(ItemKey::MusicBrainzReleaseId).map(|s| s.trim().to_string()).filter(|v| !v.is_empty());
    row.year = match tag.date() {
        Some(d) => Some(d.year as i32),
        None => tag.get_string(ItemKey::Year).and_then(leading_year),
    };
    (row.label, row.catalog) = labels_of(tag);
    let pics = tag.pictures();
    let pic = pics.iter().find(|p| p.pic_type() == PictureType::CoverFront).or_else(|| pics.first());
    if let Some(p) = pic {
        // a broken picture leaves the track playable: the reason is kept in its own column and counted
        match save_cover(p.data(), p.mime_type().map(|m| m.as_str()), covers, written) {
            Ok((name, palette)) => {
                row.new_cover = palette.map(|pal| (name.clone(), pal));
                row.cover = Some(name);
            }
            Err(e) => row.cover_error = Some(e),
        }
    }
    Ok(())
}

/// The record label and the catalogue number. lofty reads the label from Vorbis LABEL or ORGANIZATION and MP4
/// ----:com.apple.iTunes:LABEL as the label, and from ID3 TPUB (where taggers such as MusicBee and Picard put the label)
/// and Vorbis PUBLISHER as the publisher; the label is the first of the two that is there. The catalogue number is
/// ID3 TXXX:CATALOGNUMBER, Vorbis CATALOGNUMBER or MP4 ----:com.apple.iTunes:CATALOGNUMBER.
fn labels_of(tag: &lofty::tag::Tag) -> (Option<String>, Option<String>) {
    let text = |k: ItemKey| tag.get_string(k).map(|s| s.trim().to_string()).filter(|v| !v.is_empty());
    let label = match text(ItemKey::Label) {
        Some(l) => Some(l),
        None => text(ItemKey::Publisher),
    };
    (label, text(ItemKey::CatalogNumber))
}

/// The labels of a file kept from before layout 5, read without its audio properties and covers.
fn read_labels(path: &Path) -> Result<(Option<String>, Option<String>), String> {
    let options = lofty::config::ParseOptions::new().read_properties(false).read_cover_art(false);
    let tf = lofty::probe::Probe::open(path).map_err(|e| e.to_string())?.options(options).read().map_err(|e| e.to_string())?;
    Ok(match tf.primary_tag().or_else(|| tf.first_tag()) {
        Some(tag) => labels_of(tag),
        None => (None, None),
    })
}

fn leading_year(s: &str) -> Option<i32> {
    let digits: String = s.trim().chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.len() == 4 { digits.parse().ok() } else { None }
}

/// Writes a cover once per distinct picture, named by a hash of its bytes, and works out its colours the first time.
/// Returns the file name, and the colours when this call was the first to see the picture.
fn save_cover(data: &[u8], mime: Option<&str>, covers: &Path, written: &Mutex<HashSet<String>>) -> Result<(String, Option<Palette>), String> {
    let ext = match mime {
        Some("image/jpeg") | Some("image/jpg") => "jpg",
        Some("image/png") => "png",
        _ if data.starts_with(&[0xFF, 0xD8]) => "jpg",
        _ if data.starts_with(&[0x89, b'P', b'N', b'G']) => "png",
        other => return Err(format!("cover picture of unknown type {other:?}")),
    };
    let mut h = DefaultHasher::new();
    data.hash(&mut h);
    let name = format!("{:016x}.{ext}", h.finish());
    // The first thread to see a picture claims its name and then works out the colours and writes the file without
    // holding the lock, so the other threads go on reading tags. Rows that reference the picture are committed together
    // with the claiming row's batch or later, so the file exists by then; a failed claim is given back.
    if !written.lock().unwrap().insert(name.clone()) {
        return Ok((name, None));
    }
    let result = palette(data).and_then(|p| {
        let target = covers.join(&name);
        if !target.exists() {
            std::fs::write(&target, data).map_err(|e| format!("write {}: {e}", target.display()))?;
        }
        Ok(p)
    });
    match result {
        Ok(p) => Ok((name, Some(p))),
        Err(e) => {
            written.lock().unwrap().remove(&name);
            Err(e)
        }
    }
}

// ---------- colours of a cover ----------

#[derive(Serialize, Clone, Copy, Debug)]
pub struct Palette {
    pub bg_h: f64,
    pub bg_s: f64,
    pub ac_h: f64,
    pub ac_s: f64,
}

fn rgb_to_hsl(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let (r, g, b) = (r / 255.0, g / 255.0, b / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    let d = max - min;
    if d == 0.0 {
        return (0.0, 0.0, l);
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    let mut h = if max == r { ((g - b) / d) % 6.0 } else if max == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
    h *= 60.0;
    if h < 0.0 {
        h += 360.0;
    }
    (h, s.min(1.0), l)
}

/// The page's samplePalette, done here once per cover: the hue covering the most area becomes the background,
/// the hue with the most vivid pixels the accent.
pub fn palette(data: &[u8]) -> Result<Palette, String> {
    let img = image::load_from_memory(data).map_err(|e| format!("cover picture: {e}"))?;
    let small = img.resize_exact(32, 32, image::imageops::FilterType::Triangle).to_rgb8();
    #[derive(Default, Clone, Copy)]
    struct Bin {
        n: f64,
        h: f64,
        s: f64,
        v: f64,
        vh: f64,
        vs: f64,
    }
    let mut bins = [Bin::default(); 24];
    for px in small.pixels() {
        let (h, s, l) = rgb_to_hsl(px[0] as f64, px[1] as f64, px[2] as f64);
        let chroma = s * (1.0 - (2.0 * l - 1.0).abs());
        if chroma < 0.03 {
            continue;
        }
        let bin = &mut bins[((h / 15.0).floor() as usize).min(23)];
        let w = chroma * chroma;
        bin.n += 1.0;
        bin.h += h;
        bin.s += s;
        bin.v += w;
        bin.vh += h * w;
        bin.vs += s * w;
    }
    let mut area = bins[0];
    let mut vivid = bins[0];
    for b in &bins[1..] {
        if b.n > area.n {
            area = *b;
        }
        if b.v > vivid.v {
            vivid = *b;
        }
    }
    if area.n == 0.0 {
        return Ok(Palette { bg_h: 0.0, bg_s: 0.0, ac_h: 0.0, ac_s: 0.0 }); // a cover without any colour
    }
    Ok(Palette { bg_h: area.h / area.n, bg_s: area.s / area.n, ac_h: vivid.vh / vivid.v, ac_s: vivid.vs / vivid.v })
}

// ---------- albums ----------

#[derive(Serialize)]
pub struct Track {
    pub path: String,
    pub title: String,
    pub track: Option<u32>,
    pub disc: Option<u32>,
    pub duration: f64,
    /// imported from an iTunes Library.xml; all five are null for a track no import has matched, except the rating,
    /// which can also be set in the app (the other four then stay null)
    pub plays: Option<i64>,
    /// 0 to 100 (20 per star), 0 unrated
    pub rating: Option<i64>,
    /// Unix seconds; also null for a matched track never played
    pub last_played: Option<i64>,
    /// Unix seconds; also null for a matched track whose XML entry has no Date Added
    pub added: Option<i64>,
    pub skips: Option<i64>,
    /// Unix seconds: when the file was created on its disk, the date added of a file no import has dated; null for a
    /// file kept from before layout 5 until the scan has taken it
    pub created: Option<i64>,
    /// the track's own artist from its artist tag, without the featured artists named in it; null without an artist tag
    pub artist: Option<String>,
    /// the featured artists named in the artist tag ("A feat. B", "A; B") or in the title ("Song (feat. B)")
    pub featured: Vec<String>,
}

/// The words that start the featured artists in an artist tag or a title, compared in lower case.
const FEAT_WORDS: [&str; 5] = ["feat.", "feat", "ft.", "ft", "featuring"];

/// The names in the text after a featuring word: "B, C & D" is three names.
fn feat_names(text: &str, out: &mut Vec<String>) {
    for part in text.split(" & ").flat_map(|p| p.split(',')) {
        let name = part.trim();
        if !name.is_empty() {
            out.push(name.to_string());
        }
    }
}

/// The featured part of `text`: the words after the first featuring word, which in a title must open a bracket
/// ("(feat. B)", "[ft. B]") and in an artist tag may stand bare ("A feat. B"); a bracketed part ends at its closing
/// bracket. Returns the text before the featuring word and the featured text, or None when there is no featuring word.
fn feat_part(text: &str, bare: bool) -> Option<(String, String)> {
    let words: Vec<&str> = text.split(' ').collect();
    for (i, w) in words.iter().enumerate() {
        let low = w.to_lowercase();
        let (word, close) = match low.chars().next() {
            Some('(') => (&low[1..], Some(')')),
            Some('[') => (&low[1..], Some(']')),
            _ => (low.as_str(), None),
        };
        if !FEAT_WORDS.contains(&word) || (close.is_none() && !bare) {
            continue;
        }
        let before = words[..i].join(" ");
        let rest = words[i + 1..].join(" ");
        let featured = match close {
            Some(c) => rest.split(c).next().expect("split yields a first part").to_string(),
            None => rest,
        };
        return Some((before.trim().to_string(), featured));
    }
    None
}

/// A track's own artist and its featured artists, from its artist tag and its title. An artist tag holding several
/// artists separated by ";" (as MusicBee writes them) counts the first as the track's artist and the others as
/// featured. A featured name is listed once, and never when it is the track's own artist.
pub fn split_featured(artist: Option<&str>, title: &str) -> (Option<String>, Vec<String>) {
    let mut names = Vec::new();
    let mut main = None;
    if let Some(a) = artist {
        let mut parts = a.split(';').map(|p| p.trim().trim_start_matches('&').trim()).filter(|p| !p.is_empty());
        if let Some(first) = parts.next() {
            match feat_part(first, true) {
                Some((before, featured)) => {
                    feat_names(&featured, &mut names);
                    if !before.is_empty() {
                        main = Some(before);
                    }
                }
                None => main = Some(first.to_string()),
            }
        }
        for p in parts {
            match feat_part(p, true) {
                Some((before, featured)) => {
                    feat_names(&before, &mut names);
                    feat_names(&featured, &mut names);
                }
                None => names.push(p.to_string()),
            }
        }
    }
    if let Some((_, featured)) = feat_part(title, false) {
        feat_names(&featured, &mut names);
    }
    let mut out: Vec<String> = Vec::new();
    for n in names {
        let low = n.to_lowercase();
        let same_as_main = main.as_ref().is_some_and(|m| m.to_lowercase() == low);
        if !same_as_main && !out.iter().any(|o| o.to_lowercase() == low) {
            out.push(n);
        }
    }
    (main, out)
}

/// Sets a track's rating (0 to 100 in steps of 10: 20 a star, 10 a half star; 0 unrated) in the stats table. The music
/// file is not touched. A track that no import has reached gets a row with the rating alone.
pub fn set_rating(db: &Connection, path: &str, rating: i64) -> Result<(), String> {
    if !(0..=100).contains(&rating) || rating % 10 != 0 {
        return Err(format!("rating {rating} for {path}: not 0 to 100 in steps of 10"));
    }
    let known: i64 = db.query_row("SELECT COUNT(*) FROM tracks WHERE path = ?1", params![path], |r| r.get(0)).map_err(|e| e.to_string())?;
    if known != 1 {
        return Err(format!("{path} is not in the library"));
    }
    db.execute(
        "INSERT INTO stats (path, plays, rating, last_played, added, skips) VALUES (?1, NULL, ?2, NULL, NULL, NULL)
         ON CONFLICT(path) DO UPDATE SET rating = excluded.rating",
        params![path, rating],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// Records one listened play of a library track in the stats table (incrementing `plays` and updating `last_played`),
/// preserving any existing rating, imported play count, added date, or skip count. Returns the updated play count.
pub fn record_play(db: &Connection, path: &str) -> Result<i64, String> {
    let known: i64 = db.query_row("SELECT COUNT(*) FROM tracks WHERE path = ?1", params![path], |r| r.get(0)).map_err(|e| e.to_string())?;
    if known != 1 {
        return Err(format!("{path} is not in the library"));
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    db.execute(
        "INSERT INTO stats (path, plays, rating, last_played, added, skips) VALUES (?1, 1, 0, ?2, NULL, NULL)
         ON CONFLICT(path) DO UPDATE SET plays = COALESCE(stats.plays, 0) + 1, last_played = excluded.last_played",
        params![path, now],
    )
    .map_err(|e| e.to_string())?;
    let plays: i64 = db.query_row("SELECT plays FROM stats WHERE path = ?1", params![path], |r| r.get(0)).map_err(|e| e.to_string())?;
    Ok(plays)
}

#[derive(Serialize)]
pub struct Album {
    pub key: String,
    pub title: String,
    pub artist: String,
    pub year: Option<i32>,
    pub genres: Vec<String>,
    pub cover: Option<String>,
    pub palette: Option<Palette>,
    /// the files carry no album tag, so the album is just their folder
    pub untagged: bool,
    pub discs: u32,
    /// the distinct record labels and catalogue numbers of its tracks, in track order
    pub labels: Vec<String>,
    pub catalogs: Vec<String>,
    pub tracks: Vec<Track>,
}

/// "CD1", "cd 2", "Disc 3", "disk_4 (bonus)": a folder that holds one disc of an album kept in its parent.
pub fn is_disc_folder(name: &str) -> bool {
    let low = name.to_lowercase();
    for prefix in ["cd", "disc", "disk"] {
        if let Some(rest) = low.strip_prefix(prefix) {
            let rest = rest.trim_start_matches([' ', '_', '-', '.']);
            return rest.chars().next().is_some_and(|c| c.is_ascii_digit());
        }
    }
    false
}

/// The folder an album lives in: the file's folder, or its parent when the folder holds one disc.
fn album_root(folder: &str) -> String {
    let p = Path::new(folder);
    match (p.file_name(), p.parent()) {
        (Some(name), Some(parent)) if is_disc_folder(&name.to_string_lossy()) => parent.display().to_string(),
        _ => folder.to_string(),
    }
}

/// Albums as the shelf shows them. An album is the files of one album root folder that share an album tag (and,
/// where the tags carry one, a release id), so a multi-disc album in CD1/CD2 folders is one album and a reissue kept
/// in its own folder stays apart from the original. Files without an album tag form one untagged album per folder.
pub fn albums(db: &Connection) -> Result<Vec<Album>, String> {
    let mut stmt = db
        .prepare(
            "SELECT t.path, t.folder, t.title, t.artist, t.album_artist, t.album, t.track, t.disc, t.year, t.genre, t.release_id,
                    t.duration_ms, t.cover, c.bg_h, c.bg_s, c.ac_h, c.ac_s, s.plays, s.rating, s.last_played, s.added, s.skips, t.created,
                    t.label, t.catalog
             FROM tracks t JOIN folders f ON f.path = t.root LEFT JOIN covers c ON c.name = t.cover LEFT JOIN stats s ON s.path = t.path
             WHERE t.error IS NULL",
        )
        .map_err(|e| e.to_string())?;
    struct Rec {
        path: String,
        folder: String,
        title: Option<String>,
        artist: Option<String>,
        album_artist: Option<String>,
        album: Option<String>,
        track: Option<u32>,
        disc: Option<u32>,
        year: Option<i32>,
        genre: Option<String>,
        release_id: Option<String>,
        duration_ms: Option<i64>,
        cover: Option<String>,
        palette: Option<Palette>,
        plays: Option<i64>,
        rating: Option<i64>,
        last_played: Option<i64>,
        added: Option<i64>,
        skips: Option<i64>,
        created: Option<i64>,
        label: Option<String>,
        catalog: Option<String>,
    }
    let rows = stmt
        .query_map([], |r| {
            let bg_h: Option<f64> = r.get(13)?;
            Ok(Rec {
                path: r.get(0)?,
                folder: r.get(1)?,
                title: r.get(2)?,
                artist: r.get(3)?,
                album_artist: r.get(4)?,
                album: r.get(5)?,
                track: r.get(6)?,
                disc: r.get(7)?,
                year: r.get(8)?,
                genre: r.get(9)?,
                release_id: r.get(10)?,
                duration_ms: r.get(11)?,
                cover: r.get(12)?,
                palette: match bg_h {
                    Some(h) => Some(Palette { bg_h: h, bg_s: r.get(14)?, ac_h: r.get(15)?, ac_s: r.get(16)? }),
                    None => None,
                },
                plays: r.get(17)?,
                rating: r.get(18)?,
                last_played: r.get(19)?,
                added: r.get(20)?,
                skips: r.get(21)?,
                created: r.get(22)?,
                label: r.get(23)?,
                catalog: r.get(24)?,
            })
        })
        .map_err(|e| e.to_string())?;
    struct Acc {
        album: Album,
        album_artist: Option<String>,
        artists: Vec<String>,
    }
    let mut map: BTreeMap<String, Acc> = BTreeMap::new();
    for row in rows {
        let r = row.map_err(|e| e.to_string())?;
        let (key, title, untagged) = match &r.album {
            Some(a) => (format!("tag\u{1}{}\u{1}{a}\u{1}{}", album_root(&r.folder), r.release_id.clone().unwrap_or_default()), a.clone(), false),
            None => (format!("folder\u{1}{}", r.folder), folder_name(&r.folder), true),
        };
        let acc = map.entry(key.clone()).or_insert_with(|| Acc {
            album: Album {
                key,
                title,
                artist: String::new(),
                year: None,
                genres: Vec::new(),
                cover: None,
                palette: None,
                untagged,
                discs: 1,
                labels: Vec::new(),
                catalogs: Vec::new(),
                tracks: Vec::new(),
            },
            album_artist: None,
            artists: Vec::new(),
        });
        let a = &mut acc.album;
        if a.year.is_none() {
            a.year = r.year;
        }
        if a.cover.is_none() && r.cover.is_some() {
            a.cover = r.cover.clone();
            a.palette = r.palette;
        }
        if let Some(g) = r.genre {
            if !a.genres.contains(&g) {
                a.genres.push(g);
            }
        }
        if let Some(d) = r.disc {
            a.discs = a.discs.max(d);
        }
        if let Some(l) = r.label {
            if !a.labels.contains(&l) {
                a.labels.push(l);
            }
        }
        if let Some(c) = r.catalog {
            if !a.catalogs.contains(&c) {
                a.catalogs.push(c);
            }
        }
        if acc.album_artist.is_none() {
            acc.album_artist = r.album_artist.clone();
        }
        if let Some(ar) = &r.artist {
            if !acc.artists.contains(ar) {
                acc.artists.push(ar.clone());
            }
        }
        let shown_title = match r.title {
            Some(t) => t,
            None => PathBuf::from(&r.path).file_stem().expect("an audio file has a name").to_string_lossy().to_string(),
        };
        let ms = r.duration_ms.expect("a file read without error has a duration");
        let (track_artist, featured) = split_featured(r.artist.as_deref(), &shown_title);
        a.tracks.push(Track {
            path: r.path,
            title: shown_title,
            track: r.track,
            disc: r.disc,
            duration: ms as f64 / 1000.0,
            plays: r.plays,
            rating: r.rating,
            last_played: r.last_played,
            added: r.added,
            skips: r.skips,
            created: r.created,
            artist: track_artist,
            featured,
        });
    }
    let mut out = Vec::with_capacity(map.len());
    for (_, acc) in map {
        let mut a = acc.album;
        a.artist = match (&acc.album_artist, acc.artists.len()) {
            (Some(aa), _) => aa.clone(),
            (None, 0) => if a.untagged { "Untagged files".to_string() } else { "Unknown artist".to_string() },
            (None, 1) => acc.artists[0].clone(),
            (None, _) => "Various".to_string(),
        };
        a.tracks.sort_by(|x, y| (x.disc, x.track, &x.path).cmp(&(y.disc, y.track, &y.path)));
        out.push(a);
    }
    // albums without a year stand after the dated ones
    out.sort_by(|x, y| (x.year.is_none(), x.year, &x.artist, &x.title).cmp(&(y.year.is_none(), y.year, &y.artist, &y.title)));
    Ok(out)
}

fn folder_name(folder: &str) -> String {
    Path::new(folder).file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| folder.to_string())
}

#[cfg(test)]
mod tests {
    use super::split_featured;

    fn split(artist: Option<&str>, title: &str) -> (Option<String>, Vec<String>) {
        split_featured(artist, title)
    }
    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    /// Common featured-artist tag forms.
    #[test]
    fn featured_artists() {
        assert_eq!(split(Some("Gotye feat. Kimbra"), "Somebody That I Used to Know"), (Some("Gotye".into()), s(&["Kimbra"])));
        assert_eq!(split(Some("Ampz ft Justine Blazer"), "Promised Land"), (Some("Ampz".into()), s(&["Justine Blazer"])));
        assert_eq!(split(Some("Brennan Heart Ft Shanokee"), "Home"), (Some("Brennan Heart".into()), s(&["Shanokee"])));
        assert_eq!(split(Some("Galactixx Feat Weldon"), "Feel Like Home"), (Some("Galactixx".into()), s(&["Weldon"])));
        assert_eq!(split(Some("Kansas featuring The London Symphony Orchestra"), "Dust in the Wind"), (Some("Kansas".into()), s(&["The London Symphony Orchestra"])));
        assert_eq!(
            split(Some("Headhunterz & Sound Rush ft. Eurielle & Ryan Louder"), "Follow Me"),
            (Some("Headhunterz & Sound Rush".into()), s(&["Eurielle", "Ryan Louder"]))
        );
        assert_eq!(
            split(Some("K‐391 feat. Alan Walker, Julie Bergan & SeungRi"), "Ignite"),
            (Some("K‐391".into()), s(&["Alan Walker", "Julie Bergan", "SeungRi"]))
        );
        assert_eq!(
            split(Some("Alan Walker; Sasha Alex Sloan"), "Hero (Feat. Sasha Alex Sloan) [Vip Mix]"),
            (Some("Alan Walker".into()), s(&["Sasha Alex Sloan"]))
        );
        assert_eq!(
            split(Some("Clean Bandit; Sean Paul; Anne-Marie"), "Rockabye (feat. Sean Paul & Anne-Marie)"),
            (Some("Clean Bandit".into()), s(&["Sean Paul", "Anne-Marie"]))
        );
        assert_eq!(split(Some("Alyon ft. Ruffian; & ytbryt"), "Move On (Pro Mix)"), (Some("Alyon".into()), s(&["Ruffian", "ytbryt"])));
        assert_eq!(split(Some("DJ Danjo"), "Duende (Signum remix) (feat. Rob Styles)"), (Some("DJ Danjo".into()), s(&["Rob Styles"])));
        // a bare featuring word in a title is part of the title; a band name with "and" stays one artist
        assert_eq!(split(Some("Al Storm and Rob Iyf"), "Ft Taya"), (Some("Al Storm and Rob Iyf".into()), s(&[])));
        assert_eq!(split(None, "Track 01"), (None, s(&[])));
        assert_eq!(split(Some("feat. X"), "Y"), (None, s(&["X"])));
        // the track's own artist named again as featured is left out
        assert_eq!(split(Some("Nightwish"), "Song (feat. nightwish)"), (Some("Nightwish".into()), s(&[])));
    }

    #[test]
    fn record_play_counts_and_preserves_rating() {
        let db = rusqlite::Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE tracks (
                path TEXT PRIMARY KEY, root TEXT NOT NULL, folder TEXT NOT NULL, mtime INTEGER NOT NULL, size INTEGER NOT NULL,
                title TEXT, artist TEXT, album_artist TEXT, album TEXT, track INTEGER, disc INTEGER, year INTEGER, genre TEXT,
                release_id TEXT, duration_ms INTEGER, sample_rate INTEGER, channels INTEGER, cover TEXT, cover_error TEXT, error TEXT,
                created INTEGER, label TEXT, catalog TEXT
             );
             CREATE TABLE stats (
                path TEXT PRIMARY KEY, plays INTEGER, rating INTEGER NOT NULL,
                last_played INTEGER, added INTEGER, skips INTEGER
             );
             INSERT INTO tracks (path, root, folder, mtime, size) VALUES ('C:/music/a.flac', 'C:/music', 'C:/music', 0, 100);
             INSERT INTO tracks (path, root, folder, mtime, size) VALUES ('C:/music/b.flac', 'C:/music', 'C:/music', 0, 100);",
        )
        .unwrap();

        assert_eq!(super::record_play(&db, "C:/music/a.flac").unwrap(), 1);
        let (plays, last_played): (i64, Option<i64>) = db
            .query_row("SELECT plays, last_played FROM stats WHERE path = 'C:/music/a.flac'", [], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap();
        assert_eq!(plays, 1);
        assert!(last_played.is_some());

        super::set_rating(&db, "C:/music/a.flac", 80).unwrap();
        assert_eq!(super::record_play(&db, "C:/music/a.flac").unwrap(), 2);
        let (plays2, rating2): (i64, i64) = db
            .query_row("SELECT plays, rating FROM stats WHERE path = 'C:/music/a.flac'", [], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap();
        assert_eq!(plays2, 2);
        assert_eq!(rating2, 80);

        // Track rated before ever being played (plays = NULL) increments cleanly to 1 while keeping its rating.
        super::set_rating(&db, "C:/music/b.flac", 60).unwrap();
        assert_eq!(super::record_play(&db, "C:/music/b.flac").unwrap(), 1);
        let (plays_b, rating_b): (i64, i64) = db
            .query_row("SELECT plays, rating FROM stats WHERE path = 'C:/music/b.flac'", [], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap();
        assert_eq!(plays_b, 1);
        assert_eq!(rating_b, 60);

        assert!(super::record_play(&db, "C:/music/missing.flac").is_err());
    }
}
