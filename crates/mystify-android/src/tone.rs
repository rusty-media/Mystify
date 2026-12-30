//! Debug only: a test tone through cpal (AAudio on Android) that the Kotlin service controls like a
//! player. It shows that sound goes on with the screen off, that the notification and the headset
//! buttons reach Rust, and that audio focus and the Wi-Fi and wake locks behave, with none of the app.
//!
//! Next and previous change the pitch, so a button press can be heard.

use crate::bridge::{Cover, Host, NowPlaying, PlayState, PlayerControl};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{OutputCallbackInfo, StreamConfig};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

const RATE: u32 = 48_000;
const LENGTH_MS: i64 = 10 * 60 * 1000;
/// A pentatonic scale, so every step sounds fine.
const PITCHES: [f32; 5] = [220.0, 246.9, 277.2, 329.6, 370.0];

struct Shared {
    playing: AtomicBool,
    /// Frames played, in 1/RATE seconds.
    frames: AtomicU64,
    pitch: AtomicU32,
    failed: AtomicBool,
}

impl Shared {
    fn position_ms(&self) -> i64 {
        (self.frames.load(Ordering::Relaxed) * 1000 / RATE as u64) as i64
    }
}

pub struct Tone {
    shared: Arc<Shared>,
    host: Arc<dyn Host>,
    /// The stream lives on its own thread, since cpal streams are not `Send` everywhere.
    to_stream: Mutex<mpsc::Sender<bool>>,
}

impl Tone {
    /// Starts paused. Call [`PlayerControl::play`] or press play in the notification.
    pub fn start(host: Arc<dyn Host>) -> Arc<Self> {
        let shared = Arc::new(Shared {
            playing: AtomicBool::new(false),
            frames: AtomicU64::new(0),
            pitch: AtomicU32::new(0),
            failed: AtomicBool::new(false),
        });
        let (tx, rx) = mpsc::channel();
        let for_stream = Arc::clone(&shared);
        std::thread::Builder::new()
            .name("mystify-tone".into())
            .spawn(move || stream_thread(for_stream, rx))
            .expect("start the tone thread");
        let tone = Arc::new(Self { shared, host, to_stream: Mutex::new(tx) });
        let for_clock = Arc::downgrade(&tone);
        std::thread::Builder::new()
            .name("mystify-tone-clock".into())
            .spawn(move || {
                // Once a second, as the real player will, so the notification's bar moves.
                while let Some(tone) = for_clock.upgrade() {
                    if tone.shared.playing.load(Ordering::Relaxed) {
                        tone.publish();
                    }
                    drop(tone);
                    std::thread::sleep(Duration::from_secs(1));
                }
            })
            .expect("start the tone clock");
        tone.publish();
        tone
    }

    fn pitch_index(&self) -> usize {
        self.shared.pitch.load(Ordering::Relaxed) as usize % PITCHES.len()
    }

    fn publish(&self) {
        let state = if self.shared.failed.load(Ordering::Relaxed) {
            PlayState::Paused
        } else if self.shared.playing.load(Ordering::Relaxed) {
            PlayState::Playing
        } else {
            PlayState::Paused
        };
        let now = NowPlaying {
            title: format!("Test tone {:.0} Hz", PITCHES[self.pitch_index()]),
            artist: "Mystify".into(),
            album: "Background playback test".into(),
            cover: None::<Cover>,
            duration_ms: LENGTH_MS,
            position_ms: self.shared.position_ms().min(LENGTH_MS),
            state,
            can_next: true,
            can_previous: true,
        };
        if let Err(e) = self.host.publish(&now) {
            log::warn!("tone: publish failed: {e}");
        }
    }

    fn set_playing(&self, playing: bool) {
        self.shared.playing.store(playing, Ordering::Relaxed);
        let _ = self.to_stream.lock().unwrap_or_else(|e| e.into_inner()).send(playing);
        self.publish();
    }

    fn step(&self, by: isize) {
        let index = (self.pitch_index() as isize + by).rem_euclid(PITCHES.len() as isize) as u32;
        self.shared.pitch.store(index, Ordering::Relaxed);
        self.publish();
    }
}

impl PlayerControl for Tone {
    fn play(&self) {
        self.set_playing(true);
    }
    fn pause(&self) {
        self.set_playing(false);
    }
    fn next(&self) {
        self.step(1);
    }
    fn previous(&self) {
        self.step(-1);
    }
    fn seek(&self, position_ms: u64) {
        let ms = position_ms.min(LENGTH_MS as u64);
        self.shared.frames.store(ms * RATE as u64 / 1000, Ordering::Relaxed);
        self.publish();
    }
    fn stop(&self) {
        self.shared.playing.store(false, Ordering::Relaxed);
        let _ = self.to_stream.lock().unwrap_or_else(|e| e.into_inner()).send(false);
        if let Err(e) = self.host.publish(&NowPlaying::idle()) {
            log::warn!("tone: publish failed: {e}");
        }
    }
    fn focus_lost(&self) {
        self.set_playing(false);
    }
    fn back(&self) {
        if let Err(e) = self.host.move_to_back() {
            log::warn!("tone: back: {e}");
        }
    }
}

fn stream_thread(shared: Arc<Shared>, commands: mpsc::Receiver<bool>) {
    let Some(device) = cpal::default_host().default_output_device() else {
        log::error!("tone: no output device");
        shared.failed.store(true, Ordering::Relaxed);
        return;
    };
    let config = StreamConfig { channels: 2, sample_rate: RATE, buffer_size: cpal::BufferSize::Default };
    let in_callback = Arc::clone(&shared);
    let mut phase = 0.0f32;
    let stream = device.build_output_stream(
        config,
        move |data: &mut [f32], _: &OutputCallbackInfo| {
            let playing = in_callback.playing.load(Ordering::Relaxed);
            let step = PITCHES[in_callback.pitch.load(Ordering::Relaxed) as usize % PITCHES.len()] / RATE as f32;
            for frame in data.chunks_mut(2) {
                let value = if playing { (phase * std::f32::consts::TAU).sin() * 0.15 } else { 0.0 };
                if playing {
                    phase = (phase + step).fract();
                }
                frame.fill(value);
            }
            if playing {
                in_callback.frames.fetch_add((data.len() / 2) as u64, Ordering::Relaxed);
            }
        },
        |e| log::warn!("tone: stream: {e}"),
        None,
    );
    let stream = match stream {
        Ok(stream) => stream,
        Err(e) => {
            log::error!("tone: cannot open the stream: {e}");
            shared.failed.store(true, Ordering::Relaxed);
            return;
        }
    };
    // Kept open and silent while paused; reopening an AAudio stream in the background can fail.
    if let Err(e) = stream.play() {
        log::error!("tone: cannot start the stream: {e}");
        shared.failed.store(true, Ordering::Relaxed);
        return;
    }
    while commands.recv().is_ok() {}
}
