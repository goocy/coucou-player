//! The app's log file, `coucou-player.log` in the app's data folder, for sending when something goes wrong.
//! It records the start of the app with its version, what went wrong and with which file, and the counts and time of
//! each scan; nothing else about the collection. Past 1 MB the file is renamed to `coucou-player.old.log` (replacing
//! an older one) and a new one begun. Until `open` has run (the command-line probe never runs it) lines go to stderr.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

const LIMIT: u64 = 1024 * 1024;

struct Log {
    path: PathBuf,
    file: File,
}

static LOG: OnceLock<Mutex<Log>> = OnceLock::new();

pub fn open(dir: &Path) -> Result<PathBuf, String> {
    let path = dir.join("coucou-player.log");
    let file = OpenOptions::new().create(true).append(true).open(&path).map_err(|e| format!("open {}: {e}", path.display()))?;
    LOG.set(Mutex::new(Log { path: path.clone(), file })).map_err(|_| "the log is open already".to_string())?;
    Ok(path)
}

/// UTC time as YYYY-MM-DD hh:mm:ss, worked out here to need no date library.
fn now() -> String {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).expect("the clock is after 1970").as_secs() as i64;
    let (days, rem) = (secs.div_euclid(86400), secs.rem_euclid(86400));
    // civil-from-days (Howard Hinnant's algorithm)
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}", rem / 3600, rem % 3600 / 60, rem % 60)
}

pub fn write(line: &str) {
    let text = format!("{} UTC  {}\n", now(), line);
    let Some(log) = LOG.get() else {
        eprint!("{text}");
        return;
    };
    let mut l = log.lock().unwrap();
    let size = l.file.metadata().map(|m| m.len()).expect("the log file can be read");
    if size > LIMIT {
        let old = l.path.with_file_name("coucou-player.old.log");
        std::fs::rename(&l.path, &old).expect("rename the full log");
        l.file = OpenOptions::new().create(true).append(true).open(&l.path).expect("begin a new log");
    }
    l.file.write_all(text.as_bytes()).expect("write to the log");
}
