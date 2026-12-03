pub mod applog;
pub mod decode;
pub mod discogs;
pub mod itunes;
pub mod library;
pub mod media;
pub mod mp4;
pub mod player;
pub mod playlists;
pub mod scanner;
pub mod spectrum;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::ipc::Channel;
use tauri::{Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::DialogExt;

use player::{Cmd, Entry, Player, Status};
use scanner::{ScanState, Scanner};

struct App {
    player: Player,
    db: Mutex<rusqlite::Connection>,
    covers: PathBuf,
    scanner: Scanner,
    watching: AtomicBool,
    media: Mutex<Option<media::Media>>,
    discogs: Arc<discogs::Client>,
}

/// A request of the Discogs API with the user's token (see discogs.rs); the page turns the answer's status into words.
#[tauri::command]
async fn discogs_get(state: State<'_, App>, path: String, token: String) -> Result<discogs::Reply, String> {
    let client = state.discogs.clone();
    tauri::async_runtime::spawn_blocking(move || client.get(&path, &token)).await.map_err(|e| e.to_string())?
}

/// An image Discogs named, fetched for the page at http://dgimg.localhost/<its address, escaped>; with permission for
/// the page to read its pixels, so its colours can be taken.
fn discogs_image(client: &discogs::Client, uri_path: &str) -> tauri::http::Response<Vec<u8>> {
    let builder = tauri::http::Response::builder().header("Access-Control-Allow-Origin", "*");
    let got = discogs::unescape(uri_path.trim_start_matches('/')).and_then(|url| client.image(&url).map_err(|e| format!("{url}: {e}")));
    match got {
        Ok((bytes, mime)) => builder.status(200).header("Content-Type", mime).header("Cache-Control", "max-age=86400").body(bytes).unwrap(),
        Err(e) => {
            applog::write(&format!("Discogs image {e}"));
            builder.status(502).body(e.into_bytes()).unwrap()
        }
    }
}

#[tauri::command]
async fn pick_folder(app: tauri::AppHandle) -> Result<Option<String>, String> {
    let picked = app.dialog().file().blocking_pick_folder();
    match picked {
        None => Ok(None),
        Some(f) => Ok(Some(f.simplified().into_path().map_err(|e| e.to_string())?.display().to_string())),
    }
}

/// Asks for an iTunes or MusicBee Library.xml; None when the dialog is closed.
#[tauri::command]
async fn pick_itunes_xml(app: tauri::AppHandle) -> Result<Option<String>, String> {
    let picked = app.dialog().file().add_filter("iTunes Library.xml", &["xml"]).blocking_pick_file();
    match picked {
        None => Ok(None),
        Some(f) => Ok(Some(f.simplified().into_path().map_err(|e| e.to_string())?.display().to_string())),
    }
}

/// Imports play counts, ratings and dates from an iTunes Library.xml; `library` then returns them with each track.
#[tauri::command]
async fn import_itunes(state: State<'_, App>, path: String) -> Result<itunes::ImportReport, String> {
    let result = itunes::import(&mut state.db.lock().unwrap(), std::path::Path::new(&path));
    match &result {
        Ok(rep) => {
            for line in rep.log_lines() {
                applog::write(&line);
            }
        }
        Err(e) => applog::write(&format!("iTunes import of {path} failed: {e}")),
    }
    result
}

#[tauri::command]
fn folders(state: State<App>) -> Result<Vec<String>, String> {
    library::folders(&state.db.lock().unwrap())
}

#[tauri::command]
fn add_folder(app: tauri::AppHandle, state: State<App>, path: String) -> Result<(), String> {
    // The app writes only in its own data folder; a library folder holding that folder would let it write inside the
    // music, so it is refused.
    let data = app.path().app_local_data_dir().map_err(|e| e.to_string())?.display().to_string();
    if library::inside_or_same(&data, &path) {
        return Err(format!("{path} holds the app's own data folder ({data}); choose the music folder inside it instead"));
    }
    let db = state.db.lock().unwrap();
    library::add_folder(&db, &path)?;
    state.scanner.watch(&path)?;
    state.scanner.scan_folder(&path);
    Ok(())
}

/// Takes a folder out of the library. A scan that runs is stopped (the scanner clears whatever rows it still writes for
/// the folder), and the other folders are scanned again, since a stop drops their waiting scans too.
#[tauri::command]
fn remove_folder(state: State<App>, path: String) -> Result<usize, String> {
    state.scanner.cancel();
    state.scanner.unwatch(&path)?;
    let db = state.db.lock().unwrap();
    let n = library::remove_folder(&db, &path)?;
    for f in library::folders(&db)? {
        state.scanner.scan_folder(&f);
    }
    Ok(n)
}

/// Scans every library folder again (only new and changed files are read).
#[tauri::command]
fn rescan(state: State<App>) -> Result<(), String> {
    for f in library::folders(&state.db.lock().unwrap())? {
        state.scanner.scan_folder(&f);
    }
    Ok(())
}

#[tauri::command]
fn cancel_scan(state: State<App>) {
    state.scanner.cancel();
}

#[tauri::command]
fn scan_state(state: State<App>) -> ScanState {
    state.scanner.state.lock().unwrap().clone()
}

#[tauri::command]
fn library(state: State<App>) -> Result<Vec<library::Album>, String> {
    library::albums(&state.db.lock().unwrap())
}

/// A rating clicked in the track table or the album panel; kept in the database, never written into the file.
#[tauri::command]
fn set_rating(state: State<App>, path: String, rating: i64) -> Result<(), String> {
    library::set_rating(&state.db.lock().unwrap(), &path, rating)
}

/// Records a listened play of a track in the stats table and returns the updated play count.
#[tauri::command]
fn record_play(state: State<App>, path: String) -> Result<i64, String> {
    library::record_play(&state.db.lock().unwrap(), &path)
}

// ---------- saved playlists ----------

#[tauri::command]
fn playlists(state: State<App>) -> Result<Vec<playlists::Saved>, String> {
    playlists::list(&state.db.lock().unwrap())
}

#[tauri::command]
fn playlist_entries(state: State<App>, id: i64) -> Result<Vec<String>, String> {
    playlists::entries(&state.db.lock().unwrap(), id)
}

#[tauri::command]
fn save_playlist(state: State<App>, name: String, paths: Vec<String>, replace: bool) -> Result<i64, String> {
    playlists::save(&mut state.db.lock().unwrap(), &name, &paths, replace)
}

#[tauri::command]
fn rename_playlist(state: State<App>, id: i64, name: String) -> Result<(), String> {
    playlists::rename(&state.db.lock().unwrap(), id, &name)
}

#[tauri::command]
fn delete_playlist(state: State<App>, id: i64) -> Result<(), String> {
    playlists::delete(&state.db.lock().unwrap(), id)
}

/// Asks for one or more .m3u or .m3u8 files; an empty list when the dialog is closed.
#[tauri::command]
async fn pick_m3u(app: tauri::AppHandle) -> Result<Vec<String>, String> {
    let picked = app.dialog().file().add_filter("Playlist files", &["m3u", "m3u8"]).blocking_pick_files();
    match picked {
        None => Ok(Vec::new()),
        Some(files) => files.into_iter().map(|f| Ok(f.simplified().into_path().map_err(|e| e.to_string())?.display().to_string())).collect(),
    }
}

/// Reads a playlist file (never written to) into a saved playlist; the report goes to the log as counts and reasons.
#[tauri::command]
async fn import_m3u(state: State<'_, App>, path: String) -> Result<playlists::ImportReport, String> {
    let result = playlists::import_m3u(&mut state.db.lock().unwrap(), std::path::Path::new(&path));
    match &result {
        Ok(r) => {
            applog::write(&format!("playlist import of {}: {} entries, {} found in the library, {} not ({})", r.file, r.entries, r.matched, r.unmatched.len(), r.encoding));
            for u in &r.unmatched {
                applog::write(&format!("  {u}"));
            }
        }
        Err(e) => applog::write(&format!("playlist import of {path} failed: {e}")),
    }
    result
}

#[tauri::command]
fn get_settings(state: State<App>) -> Result<HashMap<String, String>, String> {
    library::settings(&state.db.lock().unwrap())
}

#[tauri::command]
fn set_settings(state: State<App>, values: HashMap<String, String>) -> Result<(), String> {
    library::set_settings(&mut state.db.lock().unwrap(), &values)
}

#[tauri::command]
fn play(state: State<App>, entries: Vec<Entry>, index: usize, secs: f64, gen: u64) {
    state.player.send(Cmd::Play { entries, index, secs, gen });
}

#[tauri::command]
fn set_queue(state: State<App>, entries: Vec<Entry>) {
    state.player.send(Cmd::SetQueue(entries));
}

#[tauri::command]
fn seek(state: State<App>, entry: u64, secs: f64, gen: u64) {
    state.player.send(Cmd::Seek { entry, secs, gen });
}

#[tauri::command]
fn pause(state: State<App>) {
    state.player.send(Cmd::Pause);
}

#[tauri::command]
fn resume(state: State<App>) {
    state.player.send(Cmd::Resume);
}

#[tauri::command]
fn set_volume(state: State<App>, volume: f32) {
    state.player.send(Cmd::Volume(volume));
}

#[tauri::command]
fn now_playing(state: State<App>, title: String, artist: String, album: String, playing: bool) -> Result<(), String> {
    match state.media.lock().unwrap().as_mut() {
        Some(m) => m.now_playing(&title, &artist, &album, playing),
        None => Err("the media controls did not start".into()),
    }
}

#[derive(Serialize)]
struct AppInfo {
    version: String,
    data_dir: String,
    log: String,
}

/// The version, shown in the settings window so feedback can name it, and where the log is.
#[tauri::command]
fn app_info(app: tauri::AppHandle) -> Result<AppInfo, String> {
    let data = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
    Ok(AppInfo {
        version: env!("CARGO_PKG_VERSION").to_string(),
        log: data.join("coucou-player.log").display().to_string(),
        data_dir: data.display().to_string(),
    })
}

/// An error in the page, for the log.
#[tauri::command]
fn log_line(line: String) {
    applog::write(&format!("page: {line}"));
}

#[derive(Serialize, Clone)]
struct Frame {
    seq: u64,
    /// milliseconds since the stream started, taken when the frame was computed in Rust
    t: f64,
    bins: Vec<u8>,
    wave: Vec<u8>,
    status: Status,
}

/// Streams the spectrum, the waveform and the player's position to the interface about 60 times a second.
#[tauri::command]
fn watch(state: State<App>, on_frame: Channel<Frame>) -> Result<(), String> {
    if state.watching.swap(true, Ordering::AcqRel) {
        return Err("the interface is already watching the player".into());
    }
    let shared: Arc<player::Shared> = state.player.shared.clone();
    std::thread::Builder::new()
        .name("spectrum".into())
        .spawn(move || {
            let mut analyser = spectrum::Analyser::new();
            let started = Instant::now();
            let mut seq = 0u64;
            let period = Duration::from_micros(16_667);
            let mut next = Instant::now();
            loop {
                let samples: Vec<f32> = {
                    let tap = shared.tap.lock().unwrap();
                    tap.iter().skip(player::TAP_LEN - spectrum::FFT_SIZE).copied().collect()
                };
                let (bins, wave) = analyser.frame(&samples);
                let frame = Frame { seq, t: started.elapsed().as_secs_f64() * 1000.0, bins, wave, status: shared.status() };
                if on_frame.send(frame).is_err() {
                    return;
                }
                seq += 1;
                next += period;
                let now = Instant::now();
                if next > now {
                    std::thread::sleep(next - now);
                } else {
                    next = now;
                }
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn cover_response(covers: &PathBuf, uri_path: &str) -> tauri::http::Response<Vec<u8>> {
    let name = uri_path.trim_start_matches('/');
    // only names the scan writes: a hex hash and the extension jpg or png
    let ok_name = match name.split_once('.') {
        Some((stem, ext)) => !stem.is_empty() && stem.chars().all(|c| c.is_ascii_hexdigit()) && (ext == "jpg" || ext == "png"),
        None => false,
    };
    let builder = tauri::http::Response::builder().header("Access-Control-Allow-Origin", "*");
    if !ok_name {
        return builder.status(400).body(format!("bad cover name {name}").into_bytes()).unwrap();
    }
    let mime = if name.ends_with(".png") { "image/png" } else { "image/jpeg" };
    match std::fs::read(covers.join(name)) {
        Ok(bytes) => builder.status(200).header("Content-Type", mime).header("Cache-Control", "max-age=31536000, immutable").body(bytes).unwrap(),
        Err(e) => builder.status(404).body(format!("{name}: {e}").into_bytes()).unwrap(),
    }
}

struct EmitScan(tauri::AppHandle);

impl scanner::Notify for EmitScan {
    fn progress(&self, p: &library::Progress) {
        self.0.emit("scan-progress", p).expect("emit scan progress");
    }
    fn finished(&self, s: &library::ScanSummary) {
        self.0.emit("scan-finished", s).expect("emit scan summary");
    }
}

pub fn run() {
    let design_study = std::env::args().any(|a| a == "--design-study");
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .register_uri_scheme_protocol("cover", |ctx, req| {
            let state = ctx.app_handle().state::<App>();
            cover_response(&state.covers, req.uri().path())
        })
        .register_asynchronous_uri_scheme_protocol("dgimg", |ctx, req, responder| {
            let client = ctx.app_handle().state::<App>().discogs.clone();
            let path = req.uri().path().to_string();
            std::thread::spawn(move || responder.respond(discogs_image(&client, &path)));
        })
        .setup(move |app| {
            let data = app.path().app_local_data_dir()?;
            std::fs::create_dir_all(&data)?;
            applog::open(&data).map_err(|e| -> Box<dyn std::error::Error> { e.into() })?;
            applog::write(&format!("Coucou player {} started", env!("CARGO_PKG_VERSION")));
            let default_hook = std::panic::take_hook();
            std::panic::set_hook(Box::new(move |info| {
                applog::write(&format!("crash: {info}"));
                default_hook(info);
            }));
            let db_path = data.join("library.db");
            let covers = data.join("covers");
            let db = library::open_db(&db_path).map_err(|e| -> Box<dyn std::error::Error> { e.into() })?;
            let player = Player::start().map_err(|e| -> Box<dyn std::error::Error> { e.into() })?;
            let scanner = Scanner::start(db_path, covers.clone(), Arc::new(EmitScan(app.handle().clone())))
                .map_err(|e| -> Box<dyn std::error::Error> { e.into() })?;
            // the state is in place before the page can ask for anything; the media controls join once the window exists
            app.manage(App {
                player,
                db: Mutex::new(db),
                covers,
                scanner,
                watching: AtomicBool::new(false),
                media: Mutex::new(None),
                discogs: Arc::new(discogs::Client::new(discogs::API)),
            });
            let page = if design_study { "prototype.html" } else { "index.html" };
            let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::App(page.into()))
                .title("Coucou player")
                .inner_size(1440.0, 900.0)
                .min_inner_size(900.0, 600.0)
                .build()?;
            // A minimised window's WebView2 still counts as visible and keeps drawing (measured: about half a core while
            // music plays in the cover flow); marking it invisible lets Chromium stop drawing and slow the page's timers.
            // The music plays on, since it is played natively.
            let w2 = window.clone();
            window.on_window_event(move |e| {
                if let tauri::WindowEvent::Resized(_) = e {
                    let visible = !w2.is_minimized().expect("read whether the window is minimised");
                    w2.with_webview(move |pw| unsafe { pw.controller().SetIsVisible(visible).expect("set the webview's visibility") })
                        .expect("reach the webview");
                }
            });
            let hwnd = window.hwnd()?.0 as *mut std::ffi::c_void;
            let handle = app.handle().clone();
            let media = media::Media::start(hwnd, move |key| {
                handle.emit("media-key", key).expect("emit media key");
            })
            .map_err(|e| -> Box<dyn std::error::Error> { e.into() })?;
            *app.state::<App>().media.lock().unwrap() = Some(media);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            pick_folder, folders, add_folder, remove_folder, rescan, cancel_scan, scan_state, library, get_settings, set_settings,
            play, set_queue, seek, pause, resume, set_volume, now_playing, watch, app_info, log_line, pick_itunes_xml, import_itunes,
            set_rating, record_play, playlists, playlist_entries, save_playlist, rename_playlist, delete_playlist, pick_m3u, import_m3u, discogs_get
        ])
        .run(tauri::generate_context!())
        .expect("error while running the app");
}
