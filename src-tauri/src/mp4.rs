//! Encoder delay and padding of an MP4 audio file (M4A/AAC), which Symphonia does not trim itself.
//! Two places can say it: iTunes' `iTunSMPB` tag (Apple's encoders), or the audio track's edit list (ffmpeg and others).

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// Frames to drop at the start, and how many frames of audio follow them, in the track's sample rate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Trim {
    pub delay: u64,
    pub valid: u64,
}

fn be32(b: &[u8], at: usize) -> Result<u32, String> {
    let s = b.get(at..at + 4).ok_or("box shorter than its fields")?;
    Ok(u32::from_be_bytes([s[0], s[1], s[2], s[3]]))
}

fn be64(b: &[u8], at: usize) -> Result<u64, String> {
    let s = b.get(at..at + 8).ok_or("box shorter than its fields")?;
    Ok(u64::from_be_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]]))
}

/// The child boxes of a box's contents: (type, contents).
fn children(b: &[u8]) -> Result<Vec<([u8; 4], &[u8])>, String> {
    let mut out = Vec::new();
    let mut at = 0;
    while at + 8 <= b.len() {
        let size32 = be32(b, at)? as usize;
        let kind = [b[at + 4], b[at + 5], b[at + 6], b[at + 7]];
        let (head, size) = match size32 {
            1 => (16, be64(b, at + 8)? as usize),
            0 => (8, b.len() - at),
            n => (8, n),
        };
        if size < head || at + size > b.len() {
            return Err(format!("box {} runs past its parent", String::from_utf8_lossy(&kind)));
        }
        out.push((kind, &b[at + head..at + size]));
        at += size;
    }
    Ok(out)
}

fn child<'a>(b: &'a [u8], kind: &[u8; 4]) -> Result<Option<&'a [u8]>, String> {
    Ok(children(b)?.into_iter().find(|(k, _)| k == kind).map(|(_, c)| c))
}

/// Reads the file's `moov` box.
fn read_moov(path: &Path) -> Result<Vec<u8>, String> {
    let mut f = File::open(path).map_err(|e| e.to_string())?;
    let len = f.metadata().map_err(|e| e.to_string())?.len();
    let mut at = 0u64;
    while at + 8 <= len {
        f.seek(SeekFrom::Start(at)).map_err(|e| e.to_string())?;
        let mut head = [0u8; 16];
        f.read_exact(&mut head[..8]).map_err(|e| e.to_string())?;
        let size32 = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as u64;
        let (hlen, size) = match size32 {
            1 => {
                f.read_exact(&mut head[8..16]).map_err(|e| e.to_string())?;
                (16, u64::from_be_bytes([head[8], head[9], head[10], head[11], head[12], head[13], head[14], head[15]]))
            }
            0 => (8, len - at),
            n => (8, n),
        };
        if size < hlen {
            return Err("top-level box with a bad size".into());
        }
        if &head[4..8] == b"moov" {
            let mut moov = vec![0u8; (size - hlen) as usize];
            f.read_exact(&mut moov).map_err(|e| e.to_string())?;
            return Ok(moov);
        }
        at += size;
    }
    Err("no moov box".into())
}

/// iTunSMPB: " 00000000 DDDDDDDD PPPPPPPP LLLLLLLLLLLLLLLL ..." in hex: delay, padding, valid length.
fn itunsmpb(moov: &[u8]) -> Result<Option<Trim>, String> {
    let Some(udta) = child(moov, b"udta")? else { return Ok(None) };
    let Some(meta) = child(udta, b"meta")? else { return Ok(None) };
    // meta is a full box: 4 bytes of version and flags before its children
    let Some(ilst) = child(meta.get(4..).ok_or("short meta box")?, b"ilst")? else { return Ok(None) };
    for (kind, item) in children(ilst)? {
        if &kind != b"----" {
            continue;
        }
        let parts = children(item)?;
        let name = parts.iter().find(|(k, _)| k == b"name").map(|(_, c)| c.get(4..).unwrap_or(&[]));
        if name != Some(b"iTunSMPB".as_slice()) {
            continue;
        }
        let data = parts.iter().find(|(k, _)| k == b"data").map(|(_, c)| *c).ok_or("iTunSMPB without data")?;
        let text = String::from_utf8_lossy(data.get(8..).ok_or("short iTunSMPB data")?).to_string();
        let fields: Vec<&str> = text.split_whitespace().collect();
        if fields.len() < 4 {
            return Err(format!("iTunSMPB with {} fields", fields.len()));
        }
        let hex = |s: &str| u64::from_str_radix(s, 16).map_err(|e| format!("iTunSMPB field {s}: {e}"));
        return Ok(Some(Trim { delay: hex(fields[1])?, valid: hex(fields[3])? }));
    }
    Ok(None)
}

/// The first non-empty edit of the sound track's edit list, converted to the media's sample rate.
fn edit_list(moov: &[u8], rate: u32) -> Result<Option<Trim>, String> {
    let mvhd = child(moov, b"mvhd")?.ok_or("no mvhd")?;
    let movie_scale = if mvhd[0] == 1 { be32(mvhd, 4 + 16)? } else { be32(mvhd, 4 + 8)? } as u64;
    for (kind, trak) in children(moov)? {
        if &kind != b"trak" {
            continue;
        }
        let Some(mdia) = child(trak, b"mdia")? else { continue };
        let hdlr = child(mdia, b"hdlr")?.ok_or("no hdlr")?;
        if hdlr.get(8..12) != Some(b"soun".as_slice()) {
            continue;
        }
        let mdhd = child(mdia, b"mdhd")?.ok_or("no mdhd")?;
        let media_scale = if mdhd[0] == 1 { be32(mdhd, 4 + 16)? } else { be32(mdhd, 4 + 8)? } as u64;
        let Some(edts) = child(trak, b"edts")? else { return Ok(None) };
        let Some(elst) = child(edts, b"elst")? else { return Ok(None) };
        let version = elst[0];
        let count = be32(elst, 4)? as usize;
        let entry = if version == 1 { 20 } else { 12 };
        for i in 0..count {
            let at = 8 + i * entry;
            let (duration, media_time) = if version == 1 {
                (be64(elst, at)?, be64(elst, at + 8)? as i64)
            } else {
                (be32(elst, at)? as u64, be32(elst, at + 4)? as i32 as i64)
            };
            if media_time < 0 {
                continue; // an empty edit: silence before the track, not part of the file's samples
            }
            assert!(movie_scale > 0 && media_scale > 0, "zero timescale");
            if duration == 0 {
                return Ok(None); // fragmented files leave the duration open; there is nothing to trim by
            }
            // the edit list counts in the track's timescale, which need not be the decoder's sample rate (HE-AAC)
            let r = rate as u64;
            return Ok(Some(Trim { delay: media_time as u64 * r / media_scale, valid: duration * r / movie_scale }));
        }
        return Ok(None);
    }
    Ok(None)
}

/// The trim of an MP4 file in frames at the decoder's `rate`: iTunSMPB first, then the edit list; None when the file says neither.
pub fn trim(path: &Path, rate: u32) -> Result<Option<Trim>, String> {
    let moov = read_moov(path)?;
    if let Some(t) = itunsmpb(&moov)? {
        return Ok(Some(t));
    }
    edit_list(&moov, rate)
}
