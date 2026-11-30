//! The native player: a decoder thread feeds one continuous sample stream into a cpal output stream.
//! A queue of files is decoded back to back into the same stream, which is what makes playback gapless:
//! the device never sees where one file ends and the next begins.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Indexing, Resampler};
use serde::Serialize;

use crate::decode::Source;

/// How many mono samples of what was last sent to the device are kept for the spectrum.
pub const TAP_LEN: usize = 2048;
const CHUNK: usize = 1024;

/// One playlist entry. The id stays with the entry when the playlist is reordered, so the player and the page
/// agree on what is playing while entries move around it.
#[derive(serde::Deserialize, Clone, Debug)]
pub struct Entry {
    pub id: u64,
    pub path: String,
}

/// Play and Seek carry a number the page counts up with each of them; the status names the last one handled, so the page
/// can tell a report made before its command from one made after (a report on its way while the command travels would
/// otherwise say "ended" or name the old entry).
pub enum Cmd {
    Play { entries: Vec<Entry>, index: usize, secs: f64, gen: u64 },
    SetQueue(Vec<Entry>),
    Seek { entry: u64, secs: f64, gen: u64 },
    Pause,
    Resume,
    Volume(f32),
}

struct Seg {
    start: u64,
    entry: u64,
    base: f64,
}

pub struct Shared {
    buf: Mutex<VecDeque<f32>>,
    played: AtomicU64,
    paused: AtomicBool,
    active: AtomicBool,
    finished: AtomicBool,
    volume: AtomicU32,
    underruns: AtomicU64,
    segs: Mutex<Vec<Seg>>,
    pub tap: Mutex<VecDeque<f32>>,
    /// why the playback stopped, and the playlist entry whose file it was (None when no file was at fault)
    error: Mutex<Option<(Option<u64>, String)>>,
    /// the number of the last Play or Seek handled; changed together with the stream, under the buf lock
    gen: AtomicU64,
    pub out_rate: u32,
    pub out_channels: usize,
}

#[derive(Serialize, Clone)]
pub struct Status {
    /// the id of the playlist entry that is audible now
    pub entry: Option<u64>,
    pub pos: f64,
    pub playing: bool,
    pub ended: bool,
    pub underruns: u64,
    pub error: Option<String>,
    /// the playlist entry whose file could not be played
    pub error_entry: Option<u64>,
    /// the last Play or Seek this status follows
    pub gen: u64,
}

pub struct Player {
    tx: Mutex<Sender<Cmd>>,
    pub shared: Arc<Shared>,
}

impl Player {
    pub fn start() -> Result<Player, String> {
        let (tx, rx) = channel::<Cmd>();
        let (ready_tx, ready_rx) = channel::<Result<Arc<Shared>, String>>();
        std::thread::Builder::new()
            .name("audio".into())
            .spawn(move || audio_thread(rx, ready_tx))
            .map_err(|e| e.to_string())?;
        let shared = ready_rx.recv().map_err(|e| e.to_string())??;
        Ok(Player { tx: Mutex::new(tx), shared })
    }

    pub fn send(&self, cmd: Cmd) {
        self.tx.lock().unwrap().send(cmd).expect("the audio thread has stopped");
    }

    pub fn status(&self) -> Status {
        self.shared.status()
    }
}

impl Shared {
    pub fn status(&self) -> Status {
        let s = self;
        // lock order everywhere: buf before segs (flush takes them in this order too)
        let buf = s.buf.lock().unwrap();
        let ended = s.finished.load(Ordering::Acquire) && buf.is_empty();
        let played = s.played.load(Ordering::Acquire);
        let gen = s.gen.load(Ordering::Acquire);
        let segs = s.segs.lock().unwrap();
        let error = s.error.lock().unwrap().clone();
        drop(buf);
        let seg = segs.iter().rev().find(|g| g.start <= played);
        let (entry, pos) = match seg {
            Some(g) => (Some(g.entry), g.base + (played - g.start) as f64 / s.out_rate as f64),
            None => (None, 0.0),
        };
        let (error_entry, error) = match error {
            Some((e, why)) => (e, Some(why)),
            None => (None, None),
        };
        Status {
            entry,
            pos,
            playing: s.active.load(Ordering::Acquire) && !s.paused.load(Ordering::Acquire) && !ended,
            ended,
            underruns: s.underruns.load(Ordering::Acquire),
            error,
            error_entry,
            gen,
        }
    }
}

fn audio_thread(rx: Receiver<Cmd>, ready: Sender<Result<Arc<Shared>, String>>) {
    let opened = open_output();
    let (device, config) = match opened {
        Ok(v) => v,
        Err(e) => {
            ready.send(Err(e)).unwrap();
            return;
        }
    };
    let shared = Arc::new(Shared {
        buf: Mutex::new(VecDeque::new()),
        played: AtomicU64::new(0),
        paused: AtomicBool::new(false),
        active: AtomicBool::new(false),
        finished: AtomicBool::new(false),
        volume: AtomicU32::new(1.0f32.to_bits()),
        underruns: AtomicU64::new(0),
        segs: Mutex::new(Vec::new()),
        tap: Mutex::new(VecDeque::from(vec![0.0; TAP_LEN])),
        error: Mutex::new(None),
        gen: AtomicU64::new(0),
        out_rate: config.sample_rate,
        out_channels: config.channels as usize,
    });
    let cb = shared.clone();
    let stream = device.build_output_stream(
        config,
        move |data: &mut [f32], _: &cpal::OutputCallbackInfo| fill(&cb, data),
        |err: cpal::Error| crate::applog::write(&format!("audio output error: {err}")),
        None,
    );
    let stream = match stream {
        Ok(s) => s,
        Err(e) => {
            ready.send(Err(format!("open output stream: {e}"))).unwrap();
            return;
        }
    };
    if let Err(e) = stream.play() {
        ready.send(Err(format!("start output stream: {e}"))).unwrap();
        return;
    }
    ready.send(Ok(shared.clone())).unwrap();
    let mut feeder = Feeder::new(shared.clone());
    if let Err(e) = feeder.run(rx) {
        *shared.error.lock().unwrap() = Some((None, e.clone()));
        shared.active.store(false, Ordering::Release);
        crate::applog::write(&format!("player stopped: {e}"));
    }
    drop(stream);
}

fn open_output() -> Result<(cpal::Device, cpal::StreamConfig), String> {
    let host = cpal::default_host();
    let device = host.default_output_device().ok_or("no audio output device")?;
    let sup = device.default_output_config().map_err(|e| format!("output config: {e}"))?;
    if sup.sample_format() != cpal::SampleFormat::F32 {
        return Err(format!("the output device wants {:?} samples; step 1 handles f32 only", sup.sample_format()));
    }
    Ok((device, sup.config()))
}

/// The device callback: hands out what the decoder has queued, and keeps a copy for the spectrum.
fn fill(s: &Shared, data: &mut [f32]) {
    let ch = s.out_channels;
    let mut tap = s.tap.lock().unwrap();
    if s.paused.load(Ordering::Acquire) {
        data.fill(0.0);
        for _ in 0..data.len() / ch {
            tap.pop_front();
            tap.push_back(0.0);
        }
        return;
    }
    let vol = f32::from_bits(s.volume.load(Ordering::Acquire));
    let mut buf = s.buf.lock().unwrap();
    let take = data.len().min(buf.len());
    for (i, v) in buf.drain(..take).enumerate() {
        data[i] = v;
    }
    data[take..].fill(0.0);
    // the spectrum shows the music before the volume, so it moves also when the sound is turned down
    for frame in data.chunks(ch) {
        tap.pop_front();
        tap.push_back(frame.iter().take(2).sum::<f32>() / ch.min(2) as f32);
    }
    for v in data.iter_mut() {
        *v *= vol;
    }
    let before = s.played.fetch_add((take / ch) as u64, Ordering::AcqRel);
    if take < data.len() && before > 0 && s.active.load(Ordering::Acquire) && !s.finished.load(Ordering::Acquire) {
        s.underruns.fetch_add(1, Ordering::AcqRel);
    }
}

/// The entry being decoded, or the last one decoded once the queue has run out (src None): if the playlist then grows
/// while that entry is still audible, the player goes on into the new entries.
struct Current {
    src: Option<Source>,
    entry: u64,
    /// where the entry stands in the queue
    pos: usize,
    /// the entry was taken out of the queue while it was being decoded
    removed: bool,
    /// when removed: the id of the entry that follows it
    next_id: Option<u64>,
}

struct Feeder {
    s: Arc<Shared>,
    queue: Vec<Entry>,
    cur: Option<Current>,
    /// the entry whose file is being opened or decoded, so an error can name it
    trying: Option<u64>,
    pushed: u64,
    resampler: Option<(u32, Fft<f32>)>,
    pending: Vec<f32>,
    block: Vec<f32>,
    out: Vec<f32>,
}

impl Feeder {
    fn new(s: Arc<Shared>) -> Feeder {
        Feeder { s, queue: Vec::new(), cur: None, trying: None, pushed: 0, resampler: None, pending: Vec::new(), block: Vec::new(), out: Vec::new() }
    }

    fn decoding(&self) -> bool {
        matches!(&self.cur, Some(c) if c.src.is_some())
    }

    fn run(&mut self, rx: Receiver<Cmd>) -> Result<(), String> {
        let target = self.s.out_rate as usize * self.s.out_channels / 2; // half a second ahead
        loop {
            let busy = self.decoding();
            let cmd = if busy {
                match rx.try_recv() {
                    Ok(c) => Some(c),
                    Err(std::sync::mpsc::TryRecvError::Empty) => None,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => return Ok(()),
                }
            } else {
                match rx.recv_timeout(Duration::from_millis(200)) {
                    Ok(c) => Some(c),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => return Ok(()),
                }
            };
            if let Some(c) = cmd {
                let r = self.handle(c);
                self.stop_on_error(r);
                continue;
            }
            if !self.decoding() {
                continue;
            }
            if self.s.buf.lock().unwrap().len() >= target {
                std::thread::sleep(Duration::from_millis(5));
                continue;
            }
            let r = self.step();
            self.stop_on_error(r);
        }
    }

    /// A file that cannot be played stops the playback with its reason for the page to show; the player stays ready
    /// for the next command.
    fn stop_on_error(&mut self, r: Result<(), String>) {
        if let Err(e) = r {
            crate::applog::write(&format!("playback stopped: {e}"));
            let entry = self.trying;
            let gen = self.s.gen.load(Ordering::Acquire);
            self.flush(gen);
            *self.s.error.lock().unwrap() = Some((entry, e));
            self.s.active.store(false, Ordering::Release);
        }
    }

    fn handle(&mut self, cmd: Cmd) -> Result<(), String> {
        match cmd {
            Cmd::Play { entries, index, secs, gen } => {
                assert!(index < entries.len(), "play index {index} outside a queue of {}", entries.len());
                self.queue = entries;
                self.flush(gen);
                self.s.paused.store(false, Ordering::Release);
                self.open(index, secs)?;
            }
            Cmd::SetQueue(entries) => {
                let old = std::mem::replace(&mut self.queue, entries);
                // The entry being decoded keeps its id; where it now stands decides what follows it. Taken out, it is
                // followed by the first entry after it in the old order that is still there, kept by id so that later
                // edits move it along.
                let queue = &self.queue;
                if let Some(c) = self.cur.as_mut() {
                    match queue.iter().position(|e| e.id == c.entry) {
                        Some(p) => {
                            c.pos = p;
                            c.next_id = None;
                            c.removed = false;
                        }
                        None => {
                            let from = if c.removed {
                                match c.next_id {
                                    Some(id) => old.iter().position(|e| e.id == id).expect("a kept successor was in the old queue"),
                                    None => old.len(),
                                }
                            } else {
                                c.pos + 1
                            };
                            c.next_id = old.iter().skip(from).find(|e| queue.iter().any(|n| n.id == e.id)).map(|e| e.id);
                            c.removed = true;
                        }
                    }
                }
                // The queue had run out but its last entry is still audible: entries added after it are played on,
                // without a break. Once it has died away the page has seen "ended" and plays again by itself.
                let finished = matches!(&self.cur, Some(c) if c.src.is_none());
                if let (true, Some(next)) = (finished, self.successor()) {
                    // checked and changed under the buf lock, so no status can see "ended" in between
                    let audible = {
                        let buf = self.s.buf.lock().unwrap();
                        let audible = !buf.is_empty();
                        if audible {
                            self.s.finished.store(false, Ordering::Release);
                        }
                        audible
                    };
                    if audible {
                        self.open(next, 0.0)?;
                    }
                }
            }
            Cmd::Seek { entry, secs, gen } => {
                let index = self.queue.iter().position(|e| e.id == entry).ok_or(format!("seek in entry {entry}, which is not in the queue"))?;
                self.flush(gen);
                self.open(index, secs)?;
            }
            Cmd::Pause => self.s.paused.store(true, Ordering::Release),
            Cmd::Resume => self.s.paused.store(false, Ordering::Release),
            Cmd::Volume(v) => self.s.volume.store(v.to_bits(), Ordering::Release),
        }
        Ok(())
    }

    fn flush(&mut self, gen: u64) {
        let mut buf = self.s.buf.lock().unwrap();
        buf.clear();
        self.s.gen.store(gen, Ordering::Release);
        self.s.played.store(0, Ordering::Release);
        self.s.segs.lock().unwrap().clear();
        self.s.finished.store(false, Ordering::Release);
        *self.s.error.lock().unwrap() = None;
        self.pushed = 0;
        self.pending.clear();
        self.resampler = None;
        self.cur = None;
        self.trying = None;
    }

    /// Opens the queue entry at `index` at `secs` and marks where its samples start in the output stream.
    fn open(&mut self, index: usize, secs: f64) -> Result<(), String> {
        let entry = self.queue[index].id;
        self.trying = Some(entry);
        let mut src = Source::open(&PathBuf::from(&self.queue[index].path))?;
        let base = if secs > 0.0 { src.seek(secs)? } else { 0.0 };
        if src.rate != self.s.out_rate {
            let same = matches!(&self.resampler, Some((r, _)) if *r == src.rate);
            if !same {
                self.drain_resampler()?;
                let rs = Fft::<f32>::new(src.rate as usize, self.s.out_rate as usize, CHUNK, 2, FixedSync::Input)
                    .map_err(|e| format!("resampler: {e}"))?;
                self.resampler = Some((src.rate, rs));
            }
        } else {
            self.drain_resampler()?;
            self.resampler = None;
        }
        // where this track's first sample will come out: what is pushed already, plus what still waits in the resampler
        let waiting = match &self.resampler {
            Some((r, _)) => (self.pending.len() / 2) as f64 * self.s.out_rate as f64 / *r as f64,
            None => 0.0,
        };
        self.s.segs.lock().unwrap().push(Seg { start: self.pushed + waiting as u64, entry, base });
        self.cur = Some(Current { src: Some(src), entry, pos: index, removed: false, next_id: None });
        self.s.active.store(true, Ordering::Release);
        Ok(())
    }

    /// Where in the queue the entry after the current one stands, if any.
    fn successor(&self) -> Option<usize> {
        let cur = self.cur.as_ref().expect("a current entry");
        if cur.removed {
            cur.next_id.map(|id| self.queue.iter().position(|e| e.id == id).expect("the successor is kept only while it is in the queue"))
        } else if cur.pos + 1 < self.queue.len() {
            Some(cur.pos + 1)
        } else {
            None
        }
    }

    /// Decodes one block and queues it; at the end of a file moves on to the next one without a break.
    fn step(&mut self) -> Result<(), String> {
        let cur = self.cur.as_mut().unwrap();
        self.trying = Some(cur.entry);
        let src = cur.src.as_mut().expect("step runs only while a file is being decoded");
        let more = src.next_block(&mut self.block)?;
        if more {
            let ch = src.channels;
            let stereo: Vec<f32> = if ch == 1 { self.block.iter().flat_map(|v| [*v, *v]).collect() } else { self.block.clone() };
            self.feed(&stereo)?;
            return Ok(());
        }
        if src.damaged > 0 {
            crate::applog::write(&format!(
                "{} damaged packets played as silence in {} (last: {})",
                src.damaged,
                src.path,
                src.last_damage.as_deref().expect("a damaged packet gave its reason")
            ));
        }
        match self.successor() {
            Some(next) => self.open(next, 0.0)?,
            None => {
                self.drain_resampler()?;
                self.cur.as_mut().unwrap().src = None;
                self.s.finished.store(true, Ordering::Release);
            }
        }
        Ok(())
    }

    /// Takes stereo frames at the current source rate.
    fn feed(&mut self, stereo: &[f32]) -> Result<(), String> {
        if self.resampler.is_none() {
            self.push(stereo);
            return Ok(());
        }
        self.pending.extend_from_slice(stereo);
        loop {
            let (_, rs) = self.resampler.as_mut().unwrap();
            let need = rs.input_frames_next();
            if self.pending.len() / 2 < need {
                return Ok(());
            }
            let produced = resample(rs, &self.pending[..need * 2], need, None, &mut self.out)?;
            self.pending.drain(..need * 2);
            let out = std::mem::take(&mut self.out);
            self.push(&out[..produced * 2]);
            self.out = out;
        }
    }

    /// Sends what is left in the resampler, padded, so the last samples of a rate are not lost.
    fn drain_resampler(&mut self) -> Result<(), String> {
        let Some((_, rs)) = self.resampler.as_mut() else { return Ok(()) };
        if self.pending.is_empty() {
            return Ok(());
        }
        let need = rs.input_frames_next();
        let have = self.pending.len() / 2;
        assert!(have < need, "a full chunk was left unresampled");
        let mut input = std::mem::take(&mut self.pending);
        input.resize(need * 2, 0.0);
        let produced = resample(rs, &input, need, Some(have), &mut self.out)?;
        let out = std::mem::take(&mut self.out);
        self.push(&out[..produced * 2]);
        self.out = out;
        Ok(())
    }

    /// Queues stereo frames at the device rate, spread over the device's channels.
    fn push(&mut self, stereo: &[f32]) {
        let ch = self.s.out_channels;
        let mut buf = self.s.buf.lock().unwrap();
        for f in stereo.chunks(2) {
            if ch == 1 {
                buf.push_back((f[0] + f[1]) / 2.0);
                continue;
            }
            buf.push_back(f[0]);
            buf.push_back(f[1]);
            for _ in 2..ch {
                buf.push_back(0.0);
            }
        }
        self.pushed += (stereo.len() / 2) as u64;
    }
}

fn resample(rs: &mut Fft<f32>, input: &[f32], frames: usize, partial: Option<usize>, out: &mut Vec<f32>) -> Result<usize, String> {
    let max = rs.output_frames_max();
    out.resize(max * 2, 0.0);
    let inp = InterleavedSlice::new(input, 2, frames).map_err(|e| format!("resampler input: {e:?}"))?;
    let mut outp = InterleavedSlice::new_mut(out, 2, max).map_err(|e| format!("resampler output: {e:?}"))?;
    let mut idx = Indexing::new();
    idx.partial_len = partial;
    let (_, written) = rs.process_into_buffer(&inp, &mut outp, Some(&idx)).map_err(|e| format!("resample: {e}"))?;
    Ok(written)
}
