//! The keyboard's media keys and Windows' media controls (the overlay that shows what is playing), through souvlaki.
//! A key press is passed to the page as the event "media-key" with "toggle", "play", "pause", "next" or "previous".

use souvlaki::{MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, PlatformConfig};

pub struct Media {
    controls: MediaControls,
}

impl Media {
    /// `hwnd`: the main window's handle, which Windows' media controls are tied to.
    pub fn start(hwnd: *mut std::ffi::c_void, on_key: impl Fn(&'static str) + Send + 'static) -> Result<Media, String> {
        let config = PlatformConfig { dbus_name: "coucou_player", display_name: "Coucou player", hwnd: Some(hwnd) };
        let mut controls = MediaControls::new(config).map_err(|e| format!("media controls: {e:?}"))?;
        controls
            .attach(move |event: MediaControlEvent| {
                let key = match event {
                    MediaControlEvent::Toggle => "toggle",
                    MediaControlEvent::Play => "play",
                    MediaControlEvent::Pause => "pause",
                    MediaControlEvent::Next => "next",
                    MediaControlEvent::Previous => "previous",
                    MediaControlEvent::Stop => "pause",
                    _ => return, // seeking and the like from the overlay are not offered
                };
                on_key(key);
            })
            .map_err(|e| format!("media controls: {e:?}"))?;
        Ok(Media { controls })
    }

    pub fn now_playing(&mut self, title: &str, artist: &str, album: &str, playing: bool) -> Result<(), String> {
        self.controls
            .set_metadata(MediaMetadata { title: Some(title), artist: Some(artist), album: Some(album), ..Default::default() })
            .map_err(|e| format!("media metadata: {e:?}"))?;
        let state = if playing { MediaPlayback::Playing { progress: None } } else { MediaPlayback::Paused { progress: None } };
        self.controls.set_playback(state).map_err(|e| format!("media playback state: {e:?}"))
    }
}
