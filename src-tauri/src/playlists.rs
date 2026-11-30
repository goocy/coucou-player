//! Saved playlists: a name and its entries in order, each the path of a library file, kept in the app's database
//! (tables `playlists` and `playlist_entries`, layout 5). M3U and M3U8 files are read, never written: an import makes a
//! saved playlist of the entries that name a library file and reports the others.

use std::collections::{HashMap, HashSet};
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

#[derive(Serialize)]
pub struct Saved {
    pub id: i64,
    pub name: String,
    /// Unix seconds: when it was saved or imported
    pub saved: i64,
    pub entries: usize,
    /// entries whose file is not in the library now (moved, deleted, or in a folder taken out of the library)
    pub missing: usize,
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).expect("the clock is after 1970").as_secs() as i64
}

fn clean_name(name: &str) -> Result<String, String> {
    let n = name.trim();
    if n.is_empty() {
        return Err("a playlist needs a name".into());
    }
    Ok(n.to_string())
}

fn id_of(db: &Connection, name: &str) -> Result<Option<i64>, String> {
    db.query_row("SELECT id FROM playlists WHERE name = ?1", params![name], |r| r.get(0)).optional().map_err(|e| e.to_string())
}

/// Every saved playlist, by name.
pub fn list(db: &Connection) -> Result<Vec<Saved>, String> {
    let mut stmt = db
        .prepare(
            "SELECT p.id, p.name, p.saved, COUNT(e.path), COUNT(e.path) - COUNT(t.path)
             FROM playlists p LEFT JOIN playlist_entries e ON e.playlist = p.id
                  LEFT JOIN (SELECT t.path FROM tracks t JOIN folders f ON f.path = t.root WHERE t.error IS NULL) t ON t.path = e.path
             GROUP BY p.id ORDER BY p.name COLLATE NOCASE",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| Ok(Saved { id: r.get(0)?, name: r.get(1)?, saved: r.get(2)?, entries: r.get::<_, i64>(3)? as usize, missing: r.get::<_, i64>(4)? as usize }))
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<_, _>>().map_err(|e| e.to_string())
}

/// The paths of a saved playlist's entries, in order.
pub fn entries(db: &Connection, id: i64) -> Result<Vec<String>, String> {
    if !id_exists(db, id)? {
        return Err(format!("there is no saved playlist {id}"));
    }
    let mut stmt = db.prepare("SELECT path FROM playlist_entries WHERE playlist = ?1 ORDER BY pos").map_err(|e| e.to_string())?;
    let rows = stmt.query_map(params![id], |r| r.get::<_, String>(0)).map_err(|e| e.to_string())?;
    rows.collect::<Result<_, _>>().map_err(|e| e.to_string())
}

fn id_exists(db: &Connection, id: i64) -> Result<bool, String> {
    let n: i64 = db.query_row("SELECT COUNT(*) FROM playlists WHERE id = ?1", params![id], |r| r.get(0)).map_err(|e| e.to_string())?;
    Ok(n == 1)
}

fn write(db: &mut Connection, name: &str, paths: &[String], replace: bool) -> Result<i64, String> {
    let tx = db.transaction().map_err(|e| e.to_string())?;
    let id = match id_of(&tx, name)? {
        Some(id) if replace => {
            tx.execute("DELETE FROM playlist_entries WHERE playlist = ?1", params![id]).map_err(|e| e.to_string())?;
            tx.execute("UPDATE playlists SET saved = ?2 WHERE id = ?1", params![id, now()]).map_err(|e| e.to_string())?;
            id
        }
        Some(_) => return Err(format!("there is already a playlist named “{name}”")),
        None => {
            tx.execute("INSERT INTO playlists (name, saved) VALUES (?1, ?2)", params![name, now()]).map_err(|e| e.to_string())?;
            tx.last_insert_rowid()
        }
    };
    {
        let mut ins = tx.prepare("INSERT INTO playlist_entries (playlist, pos, path) VALUES (?1, ?2, ?3)").map_err(|e| e.to_string())?;
        for (i, p) in paths.iter().enumerate() {
            ins.execute(params![id, i as i64, p]).map_err(|e| e.to_string())?;
        }
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(id)
}

/// Saves the playlist the page shows under a name; `replace` lets it take the place of a saved one of the same name.
/// Every entry must be a library file, since the page plays only those.
pub fn save(db: &mut Connection, name: &str, paths: &[String], replace: bool) -> Result<i64, String> {
    let name = clean_name(name)?;
    if paths.is_empty() {
        return Err("the playlist is empty".into());
    }
    for p in paths {
        let n: i64 = db.query_row("SELECT COUNT(*) FROM tracks WHERE path = ?1", params![p], |r| r.get(0)).map_err(|e| e.to_string())?;
        if n != 1 {
            return Err(format!("{p} is not in the library"));
        }
    }
    write(db, &name, paths, replace)
}

pub fn rename(db: &Connection, id: i64, name: &str) -> Result<(), String> {
    let name = clean_name(name)?;
    match id_of(db, &name)? {
        Some(other) if other == id => return Ok(()),
        Some(_) => return Err(format!("there is already a playlist named “{name}”")),
        None => {}
    }
    let n = db.execute("UPDATE playlists SET name = ?2 WHERE id = ?1", params![id, name]).map_err(|e| e.to_string())?;
    if n != 1 {
        return Err(format!("there is no saved playlist {id}"));
    }
    Ok(())
}

pub fn delete(db: &Connection, id: i64) -> Result<(), String> {
    let n = db.execute("DELETE FROM playlists WHERE id = ?1", params![id]).map_err(|e| e.to_string())?;
    if n != 1 {
        return Err(format!("there is no saved playlist {id}"));
    }
    Ok(())
}

// ---------- M3U and M3U8 ----------

/// What an import found: the new playlist (none when no entry named a library file), and every entry it left out.
#[derive(Serialize)]
pub struct ImportReport {
    pub file: String,
    pub name: String,
    pub id: Option<i64>,
    /// entries in the file (lines that are neither empty nor a #comment such as #EXTM3U or #EXTINF)
    pub entries: usize,
    pub matched: usize,
    /// "reason: entry" for each entry left out, in the file's order
    pub unmatched: Vec<String>,
    /// how the file's text was read: "UTF-8" or "Windows-1252"
    pub encoding: String,
}

/// Windows-1252's characters for the bytes 0x80 to 0x9F (the rest of the byte range is Latin-1); 0 marks the five bytes
/// it leaves undefined.
const CP1252_HIGH: [u32; 32] = [
    0x20AC, 0, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039, 0x0152, 0, 0x017D, 0, 0, 0x2018, 0x2019, 0x201C, 0x201D,
    0x2022, 0x2013, 0x2014, 0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0, 0x017E, 0x0178,
];

fn cp1252(bytes: &[u8]) -> Result<String, String> {
    let mut out = String::with_capacity(bytes.len());
    for (i, &b) in bytes.iter().enumerate() {
        let c = if (0x80..0xA0).contains(&b) { CP1252_HIGH[(b - 0x80) as usize] } else { b as u32 };
        if c == 0 {
            return Err(format!("byte 0x{b:02X} at offset {i} is neither UTF-8 nor Windows-1252 text"));
        }
        out.push(char::from_u32(c).expect("a Windows-1252 character"));
    }
    Ok(out)
}

/// The text of a playlist file. An .m3u8 file is UTF-8 by definition. An .m3u file is UTF-8 when it starts with the
/// UTF-8 mark or reads as UTF-8 throughout, and otherwise Windows-1252, the Western code page in which Windows players
/// wrote .m3u files.
fn playlist_text(file: &Path, bytes: &[u8]) -> Result<(String, &'static str), String> {
    let body = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF][..]).unwrap_or(bytes);
    let ext = file.extension().map(|e| e.to_string_lossy().to_lowercase());
    match (ext.as_deref(), std::str::from_utf8(body)) {
        (_, Ok(t)) => Ok((t.to_string(), "UTF-8")),
        (Some("m3u8"), Err(e)) => Err(format!("{} is an .m3u8 file but not UTF-8 text: {e}", file.display())),
        (Some("m3u"), Err(_)) => Ok((cp1252(body).map_err(|e| format!("{}: {e}", file.display()))?, "Windows-1252")),
        (other, Err(_)) => Err(format!("{} is not an .m3u or .m3u8 file (extension {other:?})", file.display())),
    }
}

/// `p` without "." and ".." steps (worked out on the text; links are not followed).
fn lexical(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// The file an entry names: a file URL, or a path, relative ones taken from the playlist file's folder. None for a
/// stream or a web address.
fn entry_path(entry: &str, folder: &Path) -> Option<String> {
    if entry.starts_with("file://") {
        return crate::itunes::location_to_path(entry);
    }
    if entry.contains("://") {
        return None;
    }
    let p = PathBuf::from(entry.replace('/', "\\"));
    Some(lexical(&folder.join(p)).display().to_string())
}

/// Reads an .m3u or .m3u8 file and saves its entries that name a library file as a playlist named after the file.
/// An entry matches a library file by its path, or, when only the case differs, by the one library file with that path.
pub fn import_m3u(db: &mut Connection, file: &Path) -> Result<ImportReport, String> {
    let bytes = std::fs::read(file).map_err(|e| format!("read {}: {e}", file.display()))?;
    let (text, encoding) = playlist_text(file, &bytes)?;
    let name = clean_name(&file.file_stem().expect("a playlist file has a name").to_string_lossy())?;
    if id_of(db, &name)?.is_some() {
        return Err(format!("there is already a playlist named “{name}”; rename or delete it in Playlists, then import {} again", file.display()));
    }
    let folder = file.parent().expect("a playlist file has a folder");
    let mut exact: HashSet<String> = HashSet::new();
    let mut lower: HashMap<String, Vec<String>> = HashMap::new();
    {
        let mut stmt = db
            .prepare("SELECT t.path FROM tracks t JOIN folders f ON f.path = t.root WHERE t.error IS NULL")
            .map_err(|e| e.to_string())?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0)).map_err(|e| e.to_string())?;
        for row in rows {
            let p = row.map_err(|e| e.to_string())?;
            lower.entry(p.to_lowercase()).or_default().push(p.clone());
            exact.insert(p);
        }
    }
    let mut rep = ImportReport { file: file.display().to_string(), name: name.clone(), id: None, entries: 0, matched: 0, unmatched: Vec::new(), encoding: encoding.into() };
    let mut paths = Vec::new();
    for line in text.split('\n') {
        let entry = line.trim();
        if entry.is_empty() || entry.starts_with('#') {
            continue;
        }
        rep.entries += 1;
        let Some(path) = entry_path(entry, folder) else {
            rep.unmatched.push(format!("not a file: {entry}"));
            continue;
        };
        if exact.contains(&path) {
            paths.push(path);
            continue;
        }
        match lower.get(&path.to_lowercase()).map(|v| v.as_slice()) {
            Some([one]) => paths.push(one.clone()),
            Some(_) => rep.unmatched.push(format!("fits more than one library file: {path}")),
            None => rep.unmatched.push(format!("not in the library: {path}")),
        }
    }
    rep.matched = paths.len();
    if !paths.is_empty() {
        rep.id = Some(write(db, &name, &paths, false)?);
    }
    Ok(rep)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_entries_and_steps_up() {
        let folder = Path::new("C:\\Music\\Playlists");
        assert_eq!(entry_path("..\\A\\01 x.mp3", folder).unwrap(), "C:\\Music\\A\\01 x.mp3");
        assert_eq!(entry_path("../A/./01 x.mp3", folder).unwrap(), "C:\\Music\\A\\01 x.mp3");
        assert_eq!(entry_path("D:\\Other\\y.flac", folder).unwrap(), "D:\\Other\\y.flac");
        assert_eq!(entry_path("\\Root\\z.mp3", folder).unwrap(), "C:\\Root\\z.mp3");
        assert_eq!(entry_path("file:///C:/Music/A%20B.mp3", folder).unwrap(), "C:\\Music\\A B.mp3");
        assert_eq!(entry_path("http://radio.example/stream", folder), None);
    }

    #[test]
    fn encodings() {
        let (t, e) = playlist_text(Path::new("x.m3u"), b"Caf\xe9 \x80.mp3").unwrap();
        assert_eq!((t.as_str(), e), ("Café €.mp3", "Windows-1252"));
        let (t, e) = playlist_text(Path::new("x.m3u"), "\u{feff}Café.mp3".as_bytes()).unwrap();
        assert_eq!((t.as_str(), e), ("Café.mp3", "UTF-8"));
        assert!(playlist_text(Path::new("x.m3u8"), b"Caf\xe9.mp3").is_err());
        assert!(playlist_text(Path::new("x.m3u"), b"bad \x81 byte").is_err());
    }
}
