//! One audio file opened for decoding: Symphonia's demuxers and decoders, with Opus from the libopus adapter, and
//! the encoder delay and padding of MP4 files trimmed here, since Symphonia does not do it for MP4.

use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::LazyLock;

use symphonia::core::codecs::audio::well_known::{CODEC_ID_MP1, CODEC_ID_MP2, CODEC_ID_MP3};
use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::codecs::registry::CodecRegistry;
use symphonia::core::errors::Error;
use symphonia::core::formats::probe::{Hint, Probe, ProbeOptions};
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::units::Time;
use symphonia_adapter_libopus::OpusDecoder;

use crate::mp4;

static CODECS: LazyLock<CodecRegistry> = LazyLock::new(|| {
    let mut reg = CodecRegistry::new();
    symphonia::default::register_enabled_codecs(&mut reg);
    reg.register_audio_decoder::<OpusDecoder>();
    reg
});

/// Symphonia's own probe gives up after 1 MB without finding the audio. A tag whose size field is wrong leaves its
/// cover (often more than 1 MB) in front of the first frame, which other players read past; this probe searches the
/// whole file.
static PROBE: LazyLock<Probe> = LazyLock::new(|| {
    let mut opts = ProbeOptions::default();
    opts.max_probe_depth = u32::MAX;
    let mut probe = Probe::new_with_options(&opts);
    symphonia::default::register_enabled_formats(&mut probe);
    probe
});

pub const MP4_EXTENSIONS: [&str; 3] = ["m4a", "mp4", "aac"];

/// How many packets in a row may fail to decode before the file counts as unplayable rather than damaged.
const MAX_BAD_RUN: u32 = 50;

/// A byte range of a file read as if it were the whole file: the MPEG audio inside a RIFF WAVE file.
struct Slice {
    file: std::fs::File,
    start: u64,
    len: u64,
    pos: u64,
}

impl Read for Slice {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let left = self.len - self.pos;
        let n = (buf.len() as u64).min(left) as usize;
        let got = self.file.read(&mut buf[..n])?;
        self.pos += got as u64;
        Ok(got)
    }
}

impl Seek for Slice {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        let target = match to {
            SeekFrom::Start(p) => p as i128,
            SeekFrom::End(d) => self.len as i128 + d as i128,
            SeekFrom::Current(d) => self.pos as i128 + d as i128,
        };
        if target < 0 || target > self.len as i128 {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, format!("seek to {target} outside 0..{}", self.len)));
        }
        self.pos = target as u64;
        self.file.seek(SeekFrom::Start(self.start + self.pos))?;
        Ok(self.pos)
    }
}

impl MediaSource for Slice {
    fn is_seekable(&self) -> bool {
        true
    }
    fn byte_len(&self) -> Option<u64> {
        Some(self.len)
    }
}

/// When the file is a RIFF WAVE whose audio is MPEG (format tag 0x50 or 0x55, as some rippers wrote MP3 files),
/// the byte range of its data chunk; Symphonia's WAVE reader takes PCM and ADPCM only.
fn riff_mpeg(file: &mut std::fs::File) -> std::io::Result<Option<(u64, u64)>> {
    let total = file.metadata()?.len();
    let mut head = [0u8; 12];
    if total < 12 {
        return Ok(None);
    }
    file.read_exact(&mut head)?;
    file.seek(SeekFrom::Start(0))?;
    if &head[0..4] != b"RIFF" || &head[8..12] != b"WAVE" {
        return Ok(None);
    }
    let mut at = 12u64;
    let mut format: Option<u16> = None;
    while at + 8 <= total {
        let mut ch = [0u8; 8];
        file.seek(SeekFrom::Start(at))?;
        file.read_exact(&mut ch)?;
        let size = u32::from_le_bytes([ch[4], ch[5], ch[6], ch[7]]) as u64;
        if &ch[0..4] == b"fmt " {
            let mut tag = [0u8; 2];
            file.read_exact(&mut tag)?;
            format = Some(u16::from_le_bytes(tag));
        }
        if &ch[0..4] == b"data" {
            file.seek(SeekFrom::Start(0))?;
            let mpeg = matches!(format, Some(0x50) | Some(0x55));
            // a data chunk written before its length was known says 0 or more than the file holds: it runs to the end
            let len = if size == 0 || at + 8 + size > total { total - at - 8 } else { size };
            return Ok(if mpeg { Some((at + 8, len)) } else { None });
        }
        at += 8 + size + (size & 1);
    }
    file.seek(SeekFrom::Start(0))?;
    Ok(None)
}

pub struct Source {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track_id: u32,
    pub rate: u32,
    pub channels: usize,
    pub path: String,
    trim: Option<mp4::Trim>,
    /// frames still to drop before the first audible one
    skip: u64,
    /// frames still to give out before the padding begins; None when the file has no trim
    remaining: Option<u64>,
    /// packets that failed to decode and were played as silence (a damaged frame), in the whole file and in a row
    pub damaged: u64,
    bad_run: u32,
    /// the reason the last damaged packet gave
    pub last_damage: Option<String>,
}

impl Source {
    pub fn open(path: &Path) -> Result<Source, String> {
        let name = path.display().to_string();
        let mut file = std::fs::File::open(path).map_err(|e| format!("{name}: {e}"))?;
        let ext = path.extension().and_then(|e| e.to_str()).ok_or_else(|| format!("{name}: no file extension"))?;
        let mut hint = Hint::new();
        let source: Box<dyn MediaSource> = match riff_mpeg(&mut file).map_err(|e| format!("{name}: reading the RIFF header: {e}"))? {
            Some((start, len)) => {
                hint.with_extension("mp3");
                file.seek(SeekFrom::Start(start)).map_err(|e| format!("{name}: {e}"))?;
                Box::new(Slice { file, start, len, pos: 0 })
            }
            None => {
                hint.with_extension(ext);
                Box::new(file)
            }
        };
        let mss = MediaSourceStream::new(source, Default::default());
        let format = PROBE
            .probe(&hint, mss, FormatOptions::default(), MetadataOptions::default())
            .map_err(|e| format!("{name}: no audio found in the file: {e}"))?;
        let track = format.default_track(TrackType::Audio).ok_or_else(|| format!("{name}: no audio track"))?;
        let track_id = track.id;
        let params = track
            .codec_params
            .as_ref()
            .and_then(|p| p.audio())
            .ok_or_else(|| format!("{name}: no audio codec parameters"))?
            .clone();
        let rate = params.sample_rate.ok_or_else(|| format!("{name}: no sample rate"))?;
        let channels = params.channels.as_ref().map(|c| c.count()).ok_or_else(|| format!("{name}: no channel layout"))?;
        if channels > 2 {
            return Err(format!("{name}: {channels} channels; the player plays mono and stereo only"));
        }
        // Symphonia cuts the decoded audio to the track's length. For MPEG audio without a LAME tag that length is
        // only guessed from the first frame's bitrate (measured: a VBR file without a Xing frame lost 1.1 s of 6), so
        // there the cut is left out; with a LAME tag the length is exact and the cut removes the encoder's padding.
        let mpeg = [CODEC_ID_MP1, CODEC_ID_MP2, CODEC_ID_MP3].contains(&params.codec);
        let mut opts = AudioDecoderOptions::default();
        opts.gapless = !mpeg || track.delay.is_some() || track.padding.is_some();
        let decoder = CODECS
            .make_audio_decoder(&params, &opts)
            .map_err(|e| format!("{name}: decoder: {e}"))?;
        let is_mp4 = MP4_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str());
        let trim = if is_mp4 { mp4::trim(path, rate).map_err(|e| format!("{name}: reading the MP4 trim: {e}"))? } else { None };
        let (skip, remaining) = match trim {
            Some(t) => (t.delay, Some(t.valid)),
            None => (0, None),
        };
        Ok(Source { format, decoder, track_id, rate, channels, path: name, trim, skip, remaining, damaged: 0, bad_run: 0, last_damage: None })
    }

    /// Replaces `out` with the next block of interleaved samples. Returns false at the end of the file.
    ///
    /// A packet whose data is damaged (a decode error, as from a bad rip or download) plays as silence of its length,
    /// as other players do, and is counted; MAX_BAD_RUN of them in a row make the file unplayable with the reason.
    pub fn next_block(&mut self, out: &mut Vec<f32>) -> Result<bool, String> {
        loop {
            if self.remaining == Some(0) {
                return Ok(false);
            }
            let packet = match self.format.next_packet() {
                Ok(Some(p)) => p,
                Ok(None) => return Ok(false),
                Err(e) => return Err(format!("{}: read: {e}", self.path)),
            };
            if packet.track_id != self.track_id {
                continue;
            }
            match self.decoder.decode(&packet) {
                Ok(buf) => {
                    self.bad_run = 0;
                    if buf.frames() == 0 {
                        continue;
                    }
                    buf.copy_to_vec_interleaved(out);
                }
                Err(Error::DecodeError(why)) => {
                    self.damaged += 1;
                    self.bad_run += 1;
                    self.last_damage = Some(why.to_string());
                    if self.bad_run >= MAX_BAD_RUN {
                        return Err(format!("{}: {} packets in a row could not be decoded: {why}", self.path, self.bad_run));
                    }
                    out.clear();
                    out.resize(packet.dur.get() as usize * self.channels, 0.0);
                    if out.is_empty() {
                        continue;
                    }
                }
                Err(e) => return Err(format!("{}: decode: {e}", self.path)),
            }
            let ch = self.channels;
            let frames = (out.len() / ch) as u64;
            let drop = self.skip.min(frames);
            if drop > 0 {
                out.drain(..drop as usize * ch);
                self.skip -= drop;
            }
            if let Some(rem) = self.remaining.as_mut() {
                let keep = (*rem).min((out.len() / ch) as u64);
                out.truncate(keep as usize * ch);
                *rem -= keep;
            }
            if out.is_empty() {
                continue;
            }
            return Ok(true);
        }
    }

    /// Seeks to a time in seconds of the audible track and returns where it landed (at or just before the target).
    pub fn seek(&mut self, secs: f64) -> Result<f64, String> {
        let delay = self.trim.map(|t| t.delay).unwrap_or(0) as f64 / self.rate as f64;
        let target = secs + delay;
        let time = Time::try_from_secs_f64(target).ok_or_else(|| format!("{}: cannot seek to {secs} s", self.path))?;
        let seeked = self
            .format
            .seek(SeekMode::Accurate, SeekTo::Time { time, track_id: Some(self.track_id) })
            .map_err(|e: Error| format!("{}: seek: {e}", self.path))?;
        self.decoder.reset();
        let tb = self
            .format
            .tracks()
            .iter()
            .find(|t| t.id == self.track_id)
            .and_then(|t| t.time_base)
            .ok_or_else(|| format!("{}: no time base to seek with", self.path))?;
        let landed = seeked.actual_ts.get() as f64 * tb.numer.get() as f64 / tb.denom.get() as f64;
        let landed_frame = (landed * self.rate as f64).round() as u64;
        if let Some(t) = self.trim {
            let past_delay = landed_frame.saturating_sub(t.delay);
            self.skip = t.delay.saturating_sub(landed_frame);
            self.remaining = Some(t.valid.saturating_sub(past_delay));
            return Ok(past_delay as f64 / self.rate as f64);
        }
        Ok(landed)
    }
}
