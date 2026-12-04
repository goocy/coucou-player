//! Import of play counts, ratings and dates from an iTunes Library.xml (an Apple property list; MusicBee exports the
//! same format). Each track of the XML is matched to a library track, first by the file its Location names, then by
//! artist, album, title and track number; the values of the matched tracks go into the `stats` table, keyed by the
//! library track's path. The music files are only ever read by the scan; the import reads nothing but the XML.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

const FIRST_UNMATCHED: usize = 10;

#[derive(Deserialize)]
struct Library {
    #[serde(rename = "Tracks")]
    tracks: BTreeMap<String, Entry>,
}

#[derive(Deserialize)]
struct Entry {
    #[serde(rename = "Location")]
    location: Option<String>,
    #[serde(rename = "Name")]
    name: Option<String>,
    #[serde(rename = "Artist")]
    artist: Option<String>,
    #[serde(rename = "Album")]
    album: Option<String>,
    #[serde(rename = "Track Number", default, deserialize_with = "lenient_int")]
    track_number: Option<i64>,
    #[serde(rename = "Play Count", default, deserialize_with = "lenient_int")]
    play_count: Option<i64>,
    #[serde(rename = "Play Date UTC", default, deserialize_with = "lenient_date")]
    play_date_utc: Option<plist::Date>,
    #[serde(rename = "Rating", default, deserialize_with = "lenient_int")]
    rating: Option<i64>,
    #[serde(rename = "Rating Computed")]
    rating_computed: Option<bool>,
    #[serde(rename = "Date Added", default, deserialize_with = "lenient_date")]
    date_added: Option<plist::Date>,
    #[serde(rename = "Skip Count", default, deserialize_with = "lenient_int")]
    skip_count: Option<i64>,
}

/// A date field that may hold text: a date `fix_numbers` turned into a <string> counts as no date.
fn lenient_date<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<plist::Date>, D::Error> {
    Ok(match Option::<plist::Value>::deserialize(d)? {
        Some(plist::Value::Date(date)) => Some(date),
        _ => None,
    })
}

/// A number field that may hold text: MusicBee copies its tags into the XML as they are, so a vinyl track number
/// ("A1") or a catalogue number in the BPM field ("SMA 496286-2") arrives as text (turned into a <string> by
/// `fix_numbers`). Text that is a plain whole number counts as that number; any other text as no value.
fn lenient_int<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<i64>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum IntOrText {
        Int(i64),
        Text(String),
    }
    Ok(match Option::<IntOrText>::deserialize(d)? {
        Some(IntOrText::Int(n)) => Some(n),
        Some(IntOrText::Text(s)) => s.trim().parse::<i64>().ok(),
        None => None,
    })
}

/// MusicBee writes tag text inside <integer> and <real> elements (seen: "SMA 496286-2" as BPM, "B1" as track number,
/// "11; RA" as track count), which no plist reader accepts: the whole file then failed to load. Every such element
/// becomes a <string> with the same text, so the file reads and only that one field loses its number. The same goes
/// for a <date> before 1900: MusicBee writes "0001-01-01T00:00:00Z" for an unknown date, which Windows' clock cannot
/// hold (it starts in 1601), so reading it crashed.
fn fix_numbers(xml: &str) -> std::borrow::Cow<'_, str> {
    fn valid(tag: &str, text: &str) -> bool {
        let t = text.trim();
        match tag {
            "integer" => {
                let digits = t.strip_prefix('-').unwrap_or(t);
                !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
            }
            "date" => t.get(..4).and_then(|y| y.parse::<u32>().ok()).is_some_and(|y| (1900..=9999).contains(&y)),
            _ => t.parse::<f64>().is_ok(),
        }
    }
    let mut out: Option<String> = None;
    let mut done = 0; // bytes of `xml` already copied into `out`
    let mut i = 0;
    while let Some(lt) = xml[i..].find('<').map(|p| p + i) {
        i = lt + 1;
        let tag = if xml[lt..].starts_with("<integer>") {
            "integer"
        } else if xml[lt..].starts_with("<real>") {
            "real"
        } else if xml[lt..].starts_with("<date>") {
            "date"
        } else {
            continue;
        };
        let open = tag.len() + 2;
        let close = format!("</{tag}>");
        let Some(end) = xml[lt + open..].find(&close).map(|p| p + lt + open) else { break };
        let text = &xml[lt + open..end];
        if !text.contains('<') && !valid(tag, text) {
            let o = out.get_or_insert_with(|| String::with_capacity(xml.len() + 1024));
            o.push_str(&xml[done..lt]);
            o.push_str("<string>");
            // MusicBee does not escape the text in these elements either ("C&S 012" as BPM): a lone & becomes &amp;
            for (k, part) in text.split('&').enumerate() {
                if k > 0 {
                    let entity = part.find(';').is_some_and(|semi| {
                        let name = &part[..semi];
                        matches!(name, "amp" | "lt" | "gt" | "quot" | "apos")
                            || name.strip_prefix("#x").is_some_and(|h| !h.is_empty() && h.bytes().all(|b| b.is_ascii_hexdigit()))
                            || name.strip_prefix('#').is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))
                    });
                    o.push_str(if entity { "&" } else { "&amp;" });
                }
                o.push_str(part);
            }
            o.push_str("</string>");
            done = end + close.len();
        }
        i = end + close.len();
    }
    match out {
        Some(mut o) => {
            o.push_str(&xml[done..]);
            std::borrow::Cow::Owned(o)
        }
        None => std::borrow::Cow::Borrowed(xml),
    }
}

#[derive(Serialize, Clone, Default, Debug, PartialEq)]
pub struct ImportReport {
    /// every track dict in the XML; the counts below add up to it
    pub xml_tracks: usize,
    pub matched_path: usize,
    pub matched_tags: usize,
    /// tracks without a Location (in iTunes: tracks kept only in the cloud)
    pub no_location: usize,
    /// a Location that is not a file URL (a stream) or cannot be decoded
    pub not_a_file: usize,
    /// the file is not in the library and no library track has the same artist, album, title and track number
    pub unmatched_no_match: usize,
    /// the tags fit more than one library track, or several XML tracks fit the same library track
    pub unmatched_ambiguous: usize,
    /// the file is not in the library and the XML lacks the artist, album, title or track number to match by tags
    pub unmatched_missing_fields: usize,
    /// the library track it fits already got its values from another XML track with that very file
    pub unmatched_duplicate: usize,
    /// "reason: location or name" for the first unmatched tracks
    pub first_unmatched: Vec<String>,
    pub seconds: f64,
}

impl ImportReport {
    /// The lines for the app's log: the summary, then the first unmatched tracks.
    pub fn log_lines(&self) -> Vec<String> {
        let mut lines = vec![format!(
            "iTunes import: {} tracks in the XML; matched {} by path and {} by tags; not matched: {} without a match, {} ambiguous, {} missing fields, {} duplicates; {} without Location, {} not a file; {:.2} s",
            self.xml_tracks, self.matched_path, self.matched_tags, self.unmatched_no_match, self.unmatched_ambiguous, self.unmatched_missing_fields,
            self.unmatched_duplicate, self.no_location, self.not_a_file, self.seconds
        )];
        for u in &self.first_unmatched {
            lines.push(format!("iTunes import, not matched: {u}"));
        }
        lines
    }
}

/// Decodes %XX escapes; None for a malformed escape or bytes that are not UTF-8.
fn percent_decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let hex = s.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// A file URL as a Windows path: "file://localhost/C:/Music/A%20B.mp3" and "file:///C:/..." give "C:\Music\A B.mp3",
/// "file://server/share/x" gives "\\server\share\x". None for anything that is not a file URL or does not decode.
pub fn location_to_path(location: &str) -> Option<String> {
    let rest = location.strip_prefix("file://")?;
    let slash = rest.find('/')?;
    let (host, path) = (&rest[..slash], &rest[slash..]);
    let decoded = percent_decode(path)?;
    let b = decoded.as_bytes();
    if host.is_empty() || host.eq_ignore_ascii_case("localhost") {
        if b.len() >= 3 && b[1].is_ascii_alphabetic() && b[2] == b':' {
            Some(decoded[1..].replace('/', "\\"))
        } else {
            // a path without a drive, as a Mac writes it; it names no file here, so only the tags can match it
            Some(decoded.replace('/', "\\"))
        }
    } else {
        Some(format!("\\\\{}{}", percent_decode(host)?, decoded.replace('/', "\\")))
    }
}

fn norm(s: &Option<String>) -> Option<String> {
    s.as_ref().map(|v| v.trim().to_lowercase()).filter(|v| !v.is_empty())
}

type TagKey = (String, String, String, i64);

fn tag_key(artist: &Option<String>, album: &Option<String>, title: &Option<String>, track: Option<i64>) -> Option<TagKey> {
    Some((norm(artist)?, norm(album)?, norm(title)?, track?))
}

fn unix_secs(d: plist::Date) -> i64 {
    let t: SystemTime = d.into();
    match t.duration_since(UNIX_EPOCH) {
        Ok(after) => after.as_secs() as i64,
        Err(e) => -(e.duration().as_secs() as i64),
    }
}

struct Stats {
    plays: i64,
    rating: i64,
    last_played: Option<i64>,
    added: Option<i64>,
    skips: i64,
}

/// iTunes and MusicBee leave out a count or rating that is zero, so an absent Play Count, Skip Count or Rating is 0.
/// A rating marked "Rating Computed" is the album's rating shown on the track, not the track's own, so it is 0 too.
fn stats_of(id: &str, e: &Entry) -> Result<Stats, String> {
    let plays = e.play_count.unwrap_or(0);
    let skips = e.skip_count.unwrap_or(0);
    let rating = if e.rating_computed == Some(true) { 0 } else { e.rating.unwrap_or(0) };
    if plays < 0 || skips < 0 || !(0..=100).contains(&rating) {
        return Err(format!("track {id} in the XML has play count {plays}, skip count {skips}, rating {rating}"));
    }
    Ok(Stats { plays, rating, last_played: e.play_date_utc.map(unix_secs), added: e.date_added.map(unix_secs), skips })
}

/// Reads the XML and imports it into the database. Matched tracks get the XML's values in place of any imported
/// before, and its rating in place of one set in the app; library tracks the XML does not match keep theirs.
pub fn import(db: &mut Connection, xml: &Path) -> Result<ImportReport, String> {
    let started = Instant::now();
    let bytes = std::fs::read(xml).map_err(|e| format!("read {}: {e}", xml.display()))?;
    let text = String::from_utf8_lossy(&bytes);
    let lib: Library = plist::from_bytes(fix_numbers(&text).as_bytes()).map_err(|e| format!("read {}: {e}", xml.display()))?;
    let mut rep = ImportReport { xml_tracks: lib.tracks.len(), ..Default::default() };

    let mut paths: Vec<String> = Vec::new();
    let mut exact: HashMap<String, usize> = HashMap::new();
    let mut lower: HashMap<String, Vec<usize>> = HashMap::new();
    let mut by_tags: HashMap<TagKey, Vec<usize>> = HashMap::new();
    {
        let mut stmt = db
            .prepare("SELECT t.path, t.artist, t.album, t.title, t.track FROM tracks t JOIN folders f ON f.path = t.root")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, Option<String>>(2)?, r.get::<_, Option<String>>(3)?, r.get::<_, Option<i64>>(4)?))
            })
            .map_err(|e| e.to_string())?;
        for row in rows {
            let (path, artist, album, title, track) = row.map_err(|e| e.to_string())?;
            let i = paths.len();
            exact.insert(path.clone(), i);
            lower.entry(path.to_lowercase()).or_default().push(i);
            if let Some(k) = tag_key(&artist, &album, &title, track) {
                by_tags.entry(k).or_default().push(i);
            }
            paths.push(path);
        }
    }

    fn unmatched(rep: &mut ImportReport, reason: &str, what: &str) {
        if rep.first_unmatched.len() < FIRST_UNMATCHED {
            rep.first_unmatched.push(format!("{reason}: {what}"));
        }
    }
    let mut by_path: HashMap<usize, (&str, &Entry)> = HashMap::new();
    let mut pending: Vec<(&str, &Entry, String)> = Vec::new();
    for (id, e) in &lib.tracks {
        let Some(loc) = &e.location else {
            rep.no_location += 1;
            continue;
        };
        let Some(path) = location_to_path(loc) else {
            rep.not_a_file += 1;
            unmatched(&mut rep, "not a file", loc);
            continue;
        };
        let target = match exact.get(&path) {
            Some(i) => Some(*i),
            None => match lower.get(&path.to_lowercase()).map(|v| v.as_slice()) {
                Some([i]) => Some(*i),
                _ => None,
            },
        };
        match target {
            Some(i) if by_path.contains_key(&i) => {
                rep.unmatched_duplicate += 1;
                unmatched(&mut rep, "duplicate", &path);
            }
            Some(i) => {
                by_path.insert(i, (id.as_str(), e));
            }
            None => pending.push((id.as_str(), e, path)),
        }
    }
    rep.matched_path = by_path.len();

    let mut by_tag: HashMap<usize, Vec<(&str, &Entry, String)>> = HashMap::new();
    for (id, e, path) in pending {
        let Some(key) = tag_key(&e.artist, &e.album, &e.name, e.track_number) else {
            rep.unmatched_missing_fields += 1;
            unmatched(&mut rep, "missing fields", &path);
            continue;
        };
        let Some(all) = by_tags.get(&key) else {
            rep.unmatched_no_match += 1;
            unmatched(&mut rep, "no match", &path);
            continue;
        };
        let free: Vec<usize> = all.iter().copied().filter(|i| !by_path.contains_key(i)).collect();
        match free.as_slice() {
            [] => {
                rep.unmatched_duplicate += 1;
                unmatched(&mut rep, "duplicate", &path);
            }
            [i] => by_tag.entry(*i).or_default().push((id, e, path)),
            _ => {
                rep.unmatched_ambiguous += 1;
                unmatched(&mut rep, "ambiguous", &path);
            }
        }
    }
    let mut matched: Vec<(usize, &str, &Entry)> = by_path.iter().map(|(i, (id, e))| (*i, *id, *e)).collect();
    let mut targets: Vec<usize> = by_tag.keys().copied().collect();
    targets.sort();
    for i in targets {
        let claims = &by_tag[&i];
        if let [(id, e, _)] = claims.as_slice() {
            matched.push((i, id, e));
            rep.matched_tags += 1;
        } else {
            for (_, _, path) in claims {
                rep.unmatched_ambiguous += 1;
                unmatched(&mut rep, "ambiguous", path);
            }
        }
    }
    let distinct: HashSet<usize> = matched.iter().map(|(i, _, _)| *i).collect();
    assert_eq!(distinct.len(), matched.len(), "a library track was matched twice");

    let tx = db.transaction().map_err(|e| e.to_string())?;
    {
        let mut ins = tx
            .prepare("INSERT OR REPLACE INTO stats (path, plays, rating, last_played, added, skips) VALUES (?1,?2,?3,?4,?5,?6)")
            .map_err(|e| e.to_string())?;
        for (i, id, e) in &matched {
            let s = stats_of(id, e)?;
            ins.execute(params![paths[*i], s.plays, s.rating, s.last_played, s.added, s.skips]).map_err(|e| e.to_string())?;
        }
    }
    tx.commit().map_err(|e| e.to_string())?;

    let counted = rep.matched_path + rep.matched_tags + rep.no_location + rep.not_a_file + rep.unmatched_no_match + rep.unmatched_ambiguous
        + rep.unmatched_missing_fields + rep.unmatched_duplicate;
    assert_eq!(counted, rep.xml_tracks, "the import's counts do not add up to the tracks in the XML");
    rep.seconds = started.elapsed().as_secs_f64();
    Ok(rep)
}

#[cfg(test)]
mod tests {
    use super::{fix_numbers, location_to_path, Library};

    #[test]
    fn musicbee_text_in_number_fields() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict><key>Tracks</key><dict>
<key>26</key><dict>
<key>Track Number</key><integer>B1</integer>
<key>Disc Count</key><integer>C&S 012 &amp; &#38;</integer>
<key>BPM</key><integer>SMA 496286-2</integer>
<key>Volume Adjustment</key><integer>-171; -170</integer>
<key>Play Count</key><integer>7</integer>
<key>Date Added</key><date>0001-01-01T00:00:00Z</date>
<key>Play Date UTC</key><date>2026-09-17T11:16:14Z</date>
<key>Location</key><string>file://localhost/D:/a.mp3</string>
</dict>
<key>27</key><dict><key>Track Number</key><integer>01</integer><key>Play Count</key><integer>-2</integer></dict>
</dict></dict></plist>"#;
        let fixed = fix_numbers(xml);
        assert!(fixed.contains("<string>SMA 496286-2</string>") && fixed.contains("<integer>-2</integer>"));
        let lib: Library = plist::from_bytes(fixed.as_bytes()).expect("the fixed XML reads");
        assert_eq!(lib.tracks["26"].track_number, None);
        assert_eq!(lib.tracks["26"].play_count, Some(7));
        assert!(lib.tracks["26"].date_added.is_none() && lib.tracks["26"].play_date_utc.is_some());
        assert_eq!(lib.tracks["27"].track_number, Some(1));
        assert!(matches!(fix_numbers("<integer>3</integer>"), std::borrow::Cow::Borrowed(_)));
    }

    /// Reads a real library file: `$env:ITUNES_XML = '...'; cargo test real_library_file -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn real_library_file() {
        let path = std::env::var("ITUNES_XML").expect("ITUNES_XML names the file");
        let bytes = std::fs::read(&path).unwrap();
        let text = String::from_utf8_lossy(&bytes);
        let lib: Library = plist::from_bytes(fix_numbers(&text).as_bytes()).expect("the file reads");
        let played = lib.tracks.values().filter(|e| e.play_count.unwrap_or(0) > 0).count();
        let plays: i64 = lib.tracks.values().filter_map(|e| e.play_count).sum();
        println!("{} tracks, {played} with a play count, {plays} plays in all", lib.tracks.len());
        assert!(played > 0);
    }

    #[test]
    fn file_urls() {
        assert_eq!(location_to_path("file://localhost/C:/Music/A%20B/01%20Caf%C3%A9.mp3").as_deref(), Some("C:\\Music\\A B\\01 Café.mp3"));
        assert_eq!(location_to_path("file:///D:/Music/x%25y.flac").as_deref(), Some("D:\\Music\\x%y.flac"));
        assert_eq!(location_to_path("file://nas/music/%E3%81%82.mp3").as_deref(), Some("\\\\nas\\music\\あ.mp3"));
        assert_eq!(location_to_path("file:///Users/me/Music/a.mp3").as_deref(), Some("\\Users\\me\\Music\\a.mp3"));
        assert_eq!(location_to_path("http://example.com/stream"), None);
        assert_eq!(location_to_path("file:///C:/bad%2"), None);
        assert_eq!(location_to_path("file:///C:/bad%FF.mp3"), None);
    }
}
