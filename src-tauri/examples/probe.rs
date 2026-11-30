//! Measurements for step 1, run from the command line without the window.
//!   probe decode <file>...                     decode each file in full; prints rate, channels, frames, time
//!   probe gapless <source.wav> <a> <b>          decode a then b back to back and compare with the uncut source
//!   probe scan <folder> <db file> <covers dir>  scan a folder into a fresh database and time it
//!   probe play <volume> <file>...               play the files as one queue through the native player
//!   probe itunes <db file> <Library.xml>        import an iTunes Library.xml into the database; prints the report
//!   probe m3u <db file> <playlist file>...      import .m3u or .m3u8 files into the database's saved playlists
//!   probe labels <db file>                      how many albums and tracks carry a label, a catalogue number, a creation time
//!   probe discogs <api base> <token file> <path> [image url]...
//!                                               GET an API path and images the way the app does (the token is read
//!                                               from the file and never printed); prints status, rate limit, sizes
//!   probe discogs-burst <api base> <token file> <n> <limit> <window s>
//!                                               n requests through a client allowed <limit> per window: when each left

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use coucou_player_lib::decode::Source;
use coucou_player_lib::{discogs, itunes, library, playlists};
use coucou_player_lib::player::{Cmd, Entry, Player};

fn decode_all(path: &Path) -> Result<(Source, Vec<f32>), String> {
    let mut src = Source::open(path)?;
    let mut all = Vec::new();
    let mut block = Vec::new();
    while src.next_block(&mut block)? {
        all.extend_from_slice(&block);
    }
    Ok((src, all))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    assert!(!args.is_empty(), "usage: probe decode|gapless|scan|play|itunes ...");
    match args[0].as_str() {
        "decode" => {
            for f in &args[1..] {
                let t = Instant::now();
                match decode_all(Path::new(f)) {
                    Ok((src, all)) => println!(
                        "OK    {} | {} Hz, {} ch, {} frames = {:.3} s, decoded in {:.1} ms",
                        f,
                        src.rate,
                        src.channels,
                        all.len() / src.channels,
                        (all.len() / src.channels) as f64 / src.rate as f64,
                        t.elapsed().as_secs_f64() * 1000.0
                    ),
                    Err(e) => println!("FAIL  {f} | {e}"),
                }
            }
        }
        "gapless" => {
            let (rs, reference) = decode_all(Path::new(&args[1])).unwrap();
            let (sa, a) = decode_all(Path::new(&args[2])).unwrap();
            let (sb, b) = decode_all(Path::new(&args[3])).unwrap();
            assert!(rs.rate == sa.rate && sa.rate == sb.rate && rs.channels == sa.channels && sa.channels == sb.channels, "formats differ");
            let ch = rs.channels;
            let joined: Vec<f32> = a.iter().chain(b.iter()).copied().collect();
            println!("source {} frames; part a {} frames; part b {} frames; a+b {} frames", reference.len() / ch, a.len() / ch, b.len() / ch, joined.len() / ch);
            let n = reference.len().min(joined.len());
            let mut max_diff = 0f32;
            let mut first_bad = None;
            for i in 0..n {
                let d = (reference[i] - joined[i]).abs();
                if d > max_diff {
                    max_diff = d;
                }
                if d > 1e-6 && first_bad.is_none() {
                    first_bad = Some(i / ch);
                }
            }
            println!("largest difference from the source over {} frames: {max_diff}", n / ch);
            match first_bad {
                None => println!("RESULT: a+b is sample-identical to the source; the cut at frame {} leaves no gap and no overlap", a.len() / ch),
                Some(f) => println!("RESULT: a+b departs from the source at frame {f} (cut at frame {})", a.len() / ch),
            }
            assert_eq!(reference.len(), joined.len(), "the two parts are not as long as the source");
        }
        "scan" => {
            let mut db = library::open_db(Path::new(&args[2])).unwrap();
            let root = PathBuf::from(&args[1]).display().to_string();
            if !library::folders(&db).unwrap().contains(&root) {
                library::add_folder(&db, &root).unwrap();
            }
            let cancel = std::sync::atomic::AtomicBool::new(false);
            let s = library::scan(&mut db, &root, &root, Path::new(&args[3]), &cancel, &|_| {}).unwrap();
            println!(
                "found {} files, read {}, unchanged {}, removed {}, unreadable files {}, unreadable covers {}, unreadable folders {} in {:.2} s = {:.2} s per 1000 files read",
                s.found, s.read, s.unchanged, s.removed, s.errors, s.cover_errors, s.unreadable.len(), s.seconds, s.seconds_per_thousand
            );
            for e in s.first_errors.iter().chain(s.unreadable.iter()) {
                println!("  {e}");
            }
            let t = Instant::now();
            let albums = library::albums(&db).unwrap();
            let json = serde_json::to_string(&albums).unwrap();
            println!(
                "{} albums ({} untagged, {} with more than one disc, {} with a cover colour) built in {:.1} ms; {:.1} MB as JSON",
                albums.len(),
                albums.iter().filter(|a| a.untagged).count(),
                albums.iter().filter(|a| a.discs > 1).count(),
                albums.iter().filter(|a| a.palette.is_some()).count(),
                t.elapsed().as_secs_f64() * 1000.0,
                json.len() as f64 / 1e6
            );
        }
        "itunes" => {
            let mut db = library::open_db(Path::new(&args[1])).unwrap();
            let rep = itunes::import(&mut db, Path::new(&args[2])).unwrap();
            for line in rep.log_lines() {
                println!("{line}");
            }
            let t = Instant::now();
            let albums = library::albums(&db).unwrap();
            let tracks: Vec<&library::Track> = albums.iter().flat_map(|a| a.tracks.iter()).collect();
            println!(
                "albums() built in {:.1} ms: {} tracks, {} with imported stats ({} played, {} rated, {} with last played, {} with date added)",
                t.elapsed().as_secs_f64() * 1000.0,
                tracks.len(),
                tracks.iter().filter(|t| t.plays.is_some()).count(),
                tracks.iter().filter(|t| t.plays.is_some_and(|p| p > 0)).count(),
                tracks.iter().filter(|t| t.rating.is_some_and(|r| r > 0)).count(),
                tracks.iter().filter(|t| t.last_played.is_some()).count(),
                tracks.iter().filter(|t| t.added.is_some()).count()
            );
            let sample = tracks.iter().find(|t| t.last_played.is_some()).expect("a track with imported stats");
            println!("sample: {}", serde_json::to_string(sample).unwrap());
        }
        "m3u" => {
            let mut db = library::open_db(Path::new(&args[1])).unwrap();
            for f in &args[2..] {
                match playlists::import_m3u(&mut db, Path::new(f)) {
                    Ok(r) => {
                        println!("{}: {} entries, {} found, {} not ({}), playlist {:?} “{}”", r.file, r.entries, r.matched, r.unmatched.len(), r.encoding, r.id, r.name);
                        for u in &r.unmatched {
                            println!("  {u}");
                        }
                    }
                    Err(e) => println!("{f}: FAILED {e}"),
                }
            }
            for p in playlists::list(&db).unwrap() {
                println!("saved: {} “{}” {} entries, {} missing", p.id, p.name, p.entries, p.missing);
            }
        }
        "labels" => {
            let db = library::open_db(Path::new(&args[1])).unwrap();
            let albums = library::albums(&db).unwrap();
            let tracks: Vec<&library::Track> = albums.iter().flat_map(|a| a.tracks.iter()).collect();
            println!(
                "{} albums: {} with a label ({} with more than one), {} with a catalogue number; {} tracks, {} with a creation time",
                albums.len(),
                albums.iter().filter(|a| !a.labels.is_empty()).count(),
                albums.iter().filter(|a| a.labels.len() > 1).count(),
                albums.iter().filter(|a| !a.catalogs.is_empty()).count(),
                tracks.len(),
                tracks.iter().filter(|t| t.created.is_some()).count()
            );
            let mut labels: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
            for a in &albums {
                for l in &a.labels {
                    *labels.entry(l.as_str()).or_default() += 1;
                }
            }
            let mut top: Vec<(&str, usize)> = labels.into_iter().collect();
            top.sort_by(|x, y| y.1.cmp(&x.1));
            println!("{} distinct labels; the most frequent: {:?}", top.len(), &top[..top.len().min(12)]);
            // the date added by month of creation, for the albums without an import
            let mut months: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
            for a in &albums {
                let first = a.tracks.iter().filter_map(|t| t.created).min();
                let key = match first {
                    Some(s) => {
                        let days = s.div_euclid(86_400);
                        // civil date from days since 1970-01-01 (Howard Hinnant's algorithm)
                        let z = days + 719_468;
                        let era = z.div_euclid(146_097);
                        let doe = z - era * 146_097;
                        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
                        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
                        let mp = (5 * doy + 2) / 153;
                        let m = if mp < 10 { mp + 3 } else { mp - 9 };
                        let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
                        format!("{y}-{m:02}")
                    }
                    None => "none".to_string(),
                };
                *months.entry(key).or_default() += 1;
            }
            println!("albums by month of their first file's creation: {months:?}");
        }
        "discogs" => {
            let token = std::fs::read_to_string(&args[2]).unwrap();
            let token = token.trim_start_matches('\u{feff}').trim();
            let client = discogs::Client::new(&args[1]);
            println!("User-Agent: {}", discogs::user_agent());
            let t = Instant::now();
            match client.get(&args[3], token) {
                Ok(r) => println!("{} -> {} in {:.0} ms, rate limit remaining {:?}, {} bytes: {}", args[3], r.status, t.elapsed().as_secs_f64() * 1000.0, r.remaining, r.body.len(), r.body.chars().take(160).collect::<String>()),
                Err(e) => println!("{} -> FAILED {e}", args[3]),
            }
            for url in &args[4..] {
                let t = Instant::now();
                match client.image(url) {
                    Ok((bytes, mime)) => println!("image -> {mime}, {} bytes in {:.0} ms", bytes.len(), t.elapsed().as_secs_f64() * 1000.0),
                    Err(e) => println!("image -> FAILED {e}"),
                }
            }
        }
        "discogs-burst" => {
            // n requests through a client allowed `limit` per `window` seconds: prints when each left
            let token = std::fs::read_to_string(&args[2]).unwrap();
            let token = token.trim_start_matches('\u{feff}').trim();
            let n: usize = args[3].parse().unwrap();
            let limit: usize = args[4].parse().unwrap();
            let window = Duration::from_secs_f64(args[5].parse().unwrap());
            let client = discogs::Client::with_limit(&args[1], limit, window);
            let t = Instant::now();
            for i in 0..n {
                let r = client.get("/releases/1", token).unwrap();
                println!("request {} answered {} at {:.2} s", i + 1, r.status, t.elapsed().as_secs_f64());
            }
        }
        "play" => {
            let volume: f32 = args[1].parse().unwrap();
            let entries: Vec<Entry> = args[2..].iter().enumerate().map(|(i, p)| Entry { id: 100 + i as u64, path: PathBuf::from(p).display().to_string() }).collect();
            let player = Player::start().unwrap();
            println!("output: {} Hz, {} channels", player.shared.out_rate, player.shared.out_channels);
            player.send(Cmd::Volume(volume));
            player.send(Cmd::Play { entries, index: 0, secs: 0.0, gen: 1 });
            let started = Instant::now();
            let mut last_entry = None;
            loop {
                std::thread::sleep(Duration::from_millis(10));
                let s = player.status();
                if let Some(e) = &s.error {
                    panic!("player error: {e}");
                }
                if s.entry != last_entry {
                    println!("{:8.3} s  now playing entry {:?} at {:.3} s, underruns so far {}", started.elapsed().as_secs_f64(), s.entry, s.pos, s.underruns);
                    last_entry = s.entry;
                }
                if s.ended {
                    println!("{:8.3} s  queue ended; underruns while playing: {}", started.elapsed().as_secs_f64(), s.underruns);
                    break;
                }
                assert!(started.elapsed() < Duration::from_secs(120), "playback did not end");
            }
        }
        other => panic!("unknown probe command {other}"),
    }
}
