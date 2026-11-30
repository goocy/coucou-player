//! Every request the app makes to Discogs goes through here, as Discogs' API documentation asks
//! (https://www.discogs.com/developers, read 2026-11-26 in the Wayback Machine's copy of 2026-11-06): each carries a
//! User-Agent that names the app and its version, API requests carry the user's personal access token in the header
//! `Authorization: Discogs token=…` (from 2026-12-01 Discogs refuses requests without credentials), and API and image
//! requests together keep under Discogs' limit of 60 a minute for authenticated requests, counted over a moving window
//! of 60 seconds, by waiting here before a request that would go over it. Image URLs come signed in the answers to
//! authenticated API requests ("requesting that URL should succeed"), so image requests carry the User-Agent and no
//! token. Until 0.4.0 the page fetched from Discogs itself, with the browser's User-Agent, and read the colours of the
//! images through a third-party image proxy (wsrv.nl). The token is never written anywhere by this side, nor logged.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;

/// The API's address; the probe's `discogs` command points it at a local stub instead.
pub const API: &str = "https://api.discogs.com";
/// The hosts Discogs serves its images from; an image request for any other host is refused.
pub const IMAGE_HOSTS: [&str; 2] = ["https://i.discogs.com/", "https://img.discogs.com/"];
/// The API paths the page uses: a release, a master and its versions, an artist's releases, the search.
const PATHS: [&str; 4] = ["/releases/", "/masters/", "/artists/", "/database/search?"];
/// Below Discogs' 60 a minute, so a request counted slightly differently by Discogs does not tip it over.
const PER_MINUTE: usize = 55;
const WINDOW: Duration = Duration::from_secs(60);

pub fn user_agent() -> String {
    format!("CoucouPlayer/{} (desktop music player)", env!("CARGO_PKG_VERSION"))
}

/// Discogs' answer as it came: the page turns the status into words.
#[derive(Serialize)]
pub struct Reply {
    pub status: u16,
    pub body: String,
    /// Discogs' X-Discogs-Ratelimit-Remaining, when it sent one
    pub remaining: Option<u32>,
}

pub struct Client {
    agent: ureq::Agent,
    base: String,
    sent: Mutex<VecDeque<Instant>>,
    per_window: usize,
    window: Duration,
}

impl Client {
    /// The app's client: PER_MINUTE requests a minute.
    pub fn new(base: &str) -> Client {
        Client::with_limit(base, PER_MINUTE, WINDOW)
    }

    /// A client with another limit, for the probe's test of the waiting.
    pub fn with_limit(base: &str, per_window: usize, window: Duration) -> Client {
        let config = ureq::Agent::config_builder()
            .user_agent(user_agent())
            .timeout_global(Some(Duration::from_secs(30)))
            .http_status_as_error(false)
            .build();
        Client { agent: config.into(), base: base.to_string(), sent: Mutex::new(VecDeque::new()), per_window, window }
    }

    /// Waits until one more request stays within the limit over the last window, and counts it. The lock is held while
    /// waiting, so requests leave one after another in the order they came.
    fn wait_turn(&self) {
        let mut sent = self.sent.lock().unwrap();
        loop {
            let now = Instant::now();
            while sent.front().is_some_and(|t| now.duration_since(*t) >= self.window) {
                sent.pop_front();
            }
            if sent.len() < self.per_window {
                sent.push_back(now);
                return;
            }
            let oldest = *sent.front().expect("the window is full");
            std::thread::sleep(self.window - now.duration_since(oldest));
        }
    }

    /// A GET of the API with the token. `path` must be one the page uses (see PATHS); the token must look like a
    /// Discogs personal access token (letters and digits), which also keeps anything but the token out of the header.
    pub fn get(&self, path: &str, token: &str) -> Result<Reply, String> {
        if !PATHS.iter().any(|p| path.starts_with(p)) {
            return Err(format!("the app does not ask Discogs for {path}"));
        }
        if token.is_empty() || !token.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Err("token: a Discogs token is made of letters and digits only; paste it again".into());
        }
        self.wait_turn();
        let mut resp = self
            .agent
            .get(&format!("{}{path}", self.base))
            .header("Authorization", &format!("Discogs token={token}"))
            .call()
            .map_err(|e| format!("Discogs could not be reached: {e}"))?;
        let remaining = match resp.headers().get("X-Discogs-Ratelimit-Remaining") {
            Some(v) => Some(v.to_str().map_err(|e| e.to_string())?.trim().parse::<u32>().map_err(|e| format!("X-Discogs-Ratelimit-Remaining: {e}"))?),
            None => None,
        };
        let status = resp.status().as_u16();
        let body = resp.body_mut().with_config().limit(20 * 1024 * 1024).read_to_string().map_err(|e| format!("reading Discogs' answer: {e}"))?;
        Ok(Reply { status, body, remaining })
    }

    /// An image Discogs named in an answer: its bytes and their type, or the reason it could not be had.
    pub fn image(&self, url: &str) -> Result<(Vec<u8>, &'static str), String> {
        if !IMAGE_HOSTS.iter().any(|h| url.starts_with(h)) {
            return Err(format!("{url} is not a Discogs image"));
        }
        self.wait_turn();
        let mut resp = self.agent.get(url).call().map_err(|e| format!("Discogs could not be reached: {e}"))?;
        let status = resp.status().as_u16();
        if status != 200 {
            return Err(format!("Discogs answered {status} for the image"));
        }
        let bytes = resp.body_mut().with_config().limit(20 * 1024 * 1024).read_to_vec().map_err(|e| format!("reading the image: {e}"))?;
        let mime = if bytes.starts_with(&[0xFF, 0xD8]) {
            "image/jpeg"
        } else if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
            "image/png"
        } else if bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
            "image/webp"
        } else if bytes.starts_with(b"GIF8") {
            "image/gif"
        } else {
            return Err(format!("the image is neither JPEG, PNG, WebP nor GIF ({} bytes)", bytes.len()));
        };
        Ok((bytes, mime))
    }
}

/// Decodes the %XX escapes of the image address the page put into the path of a dgimg: request.
pub fn unescape(s: &str) -> Result<String, String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let hex = s.get(i + 1..i + 3).ok_or_else(|| format!("a cut escape in {s}"))?;
            out.push(u8::from_str_radix(hex, 16).map_err(|e| format!("escape %{hex} in {s}: {e}"))?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|e| e.to_string())
}
