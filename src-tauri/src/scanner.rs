//! Scans run in the background, one at a time, with their own database connection. Every library folder is scanned
//! at start (only new and changed files are read, so this is quick once the library is built, and it catches what
//! changed while the app was closed or a scan was stopped). Folders are watched for changes, and a folder that has been
//! quiet for a moment after a change is scanned again.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use serde::Serialize;

use crate::library::{self, inside_or_same, Progress, ScanSummary};

const QUIET: Duration = Duration::from_secs(2);

#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    pub root: String,
    pub sub: String,
    /// the stop generation the job was queued in; a stop drops the jobs of earlier generations
    pub gen: u64,
}

#[derive(Serialize, Clone, Default)]
pub struct ScanState {
    pub running: Option<Progress>,
    pub queued: usize,
    pub last: Option<ScanSummary>,
}

/// What the scanner tells the page: progress, and that a scan ended.
pub trait Notify: Send + Sync + 'static {
    fn progress(&self, p: &Progress);
    fn finished(&self, s: &ScanSummary);
}

pub struct Scanner {
    tx: Mutex<Sender<Job>>,
    /// stops the running scan; cleared when the next scan starts
    stop: Arc<AtomicBool>,
    /// counts the stops; jobs queued before the latest stop are dropped
    gen: Arc<AtomicU64>,
    pub state: Arc<Mutex<ScanState>>,
    watcher: Mutex<RecommendedWatcher>,
}

impl Scanner {
    pub fn start(db_path: PathBuf, covers: PathBuf, notify: Arc<dyn Notify>) -> Result<Scanner, String> {
        let (tx, rx) = channel::<Job>();
        let stop = Arc::new(AtomicBool::new(false));
        let gen = Arc::new(AtomicU64::new(0));
        let state = Arc::new(Mutex::new(ScanState::default()));
        let mut db = library::open_db(&db_path)?;
        let roots = library::folders(&db)?;

        // changes reported by the system are collected per folder and scanned once the folder has been quiet
        let dirty: Arc<Mutex<HashMap<PathBuf, Instant>>> = Arc::new(Mutex::new(HashMap::new()));
        let d2 = dirty.clone();
        let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| match res {
            Ok(ev) => {
                if matches!(ev.kind, EventKind::Access(_)) {
                    return;
                }
                let mut d = d2.lock().unwrap();
                for p in ev.paths {
                    let dir = p.parent().map(Path::to_path_buf).unwrap_or(p);
                    d.insert(dir, Instant::now());
                }
            }
            Err(e) => crate::applog::write(&format!("folder watch error: {e}")),
        })
        .map_err(|e| format!("folder watcher: {e}"))?;
        for r in &roots {
            watcher.watch(Path::new(r), RecursiveMode::Recursive).map_err(|e| format!("watch {r}: {e}"))?;
        }
        let tx_watch = tx.clone();
        let gen_watch = gen.clone();
        let db_path_watch = db_path.clone();
        std::thread::Builder::new()
            .name("watch-debounce".into())
            .spawn(move || loop {
                std::thread::sleep(Duration::from_millis(500));
                let ready: Vec<PathBuf> = {
                    let mut d = dirty.lock().unwrap();
                    let now = Instant::now();
                    let ready: Vec<PathBuf> = d.iter().filter(|(_, t)| now.duration_since(**t) >= QUIET).map(|(p, _)| p.clone()).collect();
                    for p in &ready {
                        d.remove(p);
                    }
                    ready
                };
                if ready.is_empty() {
                    continue;
                }
                let roots = match library::open_db(&db_path_watch).and_then(|db| library::folders(&db)) {
                    Ok(r) => r,
                    Err(e) => {
                        crate::applog::write(&format!("watch: reading the library folders: {e}"));
                        continue;
                    }
                };
                for p in ready {
                    let mut sub = p.display().to_string();
                    let Some(root) = roots.iter().find(|r| inside_or_same(&sub, r)) else { continue };
                    // a deleted folder is scanned from its nearest remaining ancestor inside the library folder
                    while !Path::new(&sub).is_dir() && sub != *root {
                        sub = Path::new(&sub).parent().expect("inside a root, so it has a parent").display().to_string();
                    }
                    if tx_watch.send(Job { root: root.clone(), sub, gen: gen_watch.load(Ordering::Acquire) }).is_err() {
                        return;
                    }
                }
            })
            .map_err(|e| e.to_string())?;

        let stop2 = stop.clone();
        let gen2 = gen.clone();
        let state2 = state.clone();
        let covers2 = covers.clone();
        std::thread::Builder::new()
            .name("scanner".into())
            .spawn(move || {
                let mut queue: Vec<Job> = Vec::new();
                loop {
                    if queue.is_empty() {
                        match rx.recv() {
                            Ok(j) => queue.push(j),
                            Err(_) => return,
                        }
                    }
                    // gather what else has come in, dropping jobs another queued job already covers
                    loop {
                        match rx.recv_timeout(Duration::from_millis(50)) {
                            Ok(j) => queue.push(j),
                            Err(RecvTimeoutError::Timeout) => break,
                            Err(RecvTimeoutError::Disconnected) => return,
                        }
                    }
                    let current = gen2.load(Ordering::Acquire);
                    queue.retain(|j| j.gen >= current);
                    if queue.is_empty() {
                        state2.lock().unwrap().queued = 0;
                        continue;
                    }
                    let mut merged: Vec<Job> = Vec::new();
                    for j in queue.drain(..) {
                        if merged.iter().any(|m| m.root == j.root && inside_or_same(&j.sub, &m.sub)) {
                            continue;
                        }
                        merged.retain(|m| !(m.root == j.root && inside_or_same(&m.sub, &j.sub)));
                        merged.push(j);
                    }
                    let job = merged.remove(0);
                    queue = merged;
                    state2.lock().unwrap().queued = queue.len();
                    let n2 = notify.clone();
                    let st = state2.clone();
                    stop2.store(false, Ordering::Release);
                    if job.gen < gen2.load(Ordering::Acquire) {
                        continue; // stopped between taking the job and starting it
                    }
                    let result = library::scan(&mut db, &job.root, &job.sub, &covers2, &stop2, &move |p| {
                        st.lock().unwrap().running = Some(p.clone());
                        n2.progress(&p);
                    });
                    let summary = match result {
                        Ok(s) => s,
                        Err(e) => ScanSummary { root: job.root.clone(), sub: job.sub.clone(), first_errors: vec![e], cancelled: true, ..Default::default() },
                    };
                    // a stop ends the running scan and drops the ones queued before it; the next start scans everything again
                    let current = gen2.load(Ordering::Acquire);
                    queue.retain(|j| j.gen >= current);
                    // a folder taken out of the library while its scan ran leaves no rows behind
                    match library::folders(&db) {
                        Ok(f) if !f.contains(&job.root) => {
                            if let Err(e) = db.execute("DELETE FROM tracks WHERE root = ?1", rusqlite::params![job.root]) {
                                crate::applog::write(&format!("clearing a removed folder's tracks: {e}"));
                            }
                        }
                        Ok(_) => {}
                        Err(e) => crate::applog::write(&format!("reading the library folders: {e}")),
                    }
                    {
                        let mut s = state2.lock().unwrap();
                        s.running = None;
                        s.last = Some(summary.clone());
                        s.queued = queue.len();
                    }
                    // the log gets the counts and the time, and every problem with its path; nothing else of the collection
                    crate::applog::write(&format!(
                        "scan of {}{}: {} audio files found, {} read, {} labels read, {} dated, {} gone, {} unreadable, {} with unreadable covers, {} unreadable folders, {:.1} s{}",
                        summary.root,
                        if summary.sub == summary.root { String::new() } else { format!(" (changes in {})", summary.sub) },
                        summary.found, summary.read, summary.labels, summary.dated, summary.removed, summary.errors, summary.cover_errors, summary.unreadable.len(), summary.seconds,
                        if summary.cancelled { ", stopped" } else { "" }
                    ));
                    for e in summary.all_errors.iter().chain(summary.unreadable.iter()) {
                        crate::applog::write(&format!("  {e}"));
                    }
                    if summary.all_errors.is_empty() {
                        for e in &summary.first_errors {
                            crate::applog::write(&format!("  {e}")); // a scan that failed as a whole carries its reason here
                        }
                    }
                    notify.finished(&summary);
                }
            })
            .map_err(|e| e.to_string())?;

        let scanner = Scanner { tx: Mutex::new(tx), stop, gen, state, watcher: Mutex::new(watcher) };
        for r in &roots {
            scanner.scan_folder(r);
        }
        Ok(scanner)
    }

    /// Scans a whole library folder (only new and changed files are read).
    pub fn scan_folder(&self, root: &str) {
        let gen = self.gen.load(Ordering::Acquire);
        self.tx.lock().unwrap().send(Job { root: root.to_string(), sub: root.to_string(), gen }).expect("the scanner thread has stopped");
    }

    pub fn watch(&self, root: &str) -> Result<(), String> {
        self.watcher.lock().unwrap().watch(Path::new(root), RecursiveMode::Recursive).map_err(|e| format!("watch {root}: {e}"))
    }

    pub fn unwatch(&self, root: &str) -> Result<(), String> {
        self.watcher.lock().unwrap().unwatch(Path::new(root)).map_err(|e| format!("unwatch {root}: {e}"))
    }

    /// Stops the running scan and drops the ones waiting; scans asked for afterwards run as usual.
    pub fn cancel(&self) {
        self.gen.fetch_add(1, Ordering::AcqRel);
        self.stop.store(true, Ordering::Release);
    }
}
