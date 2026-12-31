//! Mystify on Android: the start, the playback controls of the system and what goes on while the app
//! is in the background.
//!
//! Android stops the event loop there, while the music and what belongs to it have to go on. So the
//! app lives behind a lock that three sides share: the event loop while there is a window, a thread
//! of its own for the upkeep while there is none ([`Upkeep`]), and the thread that brings the buttons
//! of the notification and the headset ([`Remote`]).

// The part with the app in it exists on Android alone; the rest is also there for the tests.
#![cfg_attr(not(target_os = "android"), allow(dead_code))]

use crate::bridge::{Cover, Host, NowPlaying, PlayState};
use crate::tray;
use mystify_player::{Player, PlayerState};
use rust_glass::winit::window::Window;
use std::sync::atomic::{AtomicBool, AtomicI8, AtomicU32, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

mod colors;
mod find;
mod kit;
mod lists;
mod more;
mod options;
mod playing;
mod sheets;
mod shell;
mod welcome;
#[cfg(test)]
mod pictures;

pub use shell::State;
#[cfg(test)]
pub(crate) use sheets::Sheet;

static HOST: OnceLock<Arc<dyn Host>> = OnceLock::new();
/// How large text is in the settings of Android, as the bits of an `f32`.
static TEXT_SIZE: AtomicU32 = AtomicU32::new(0x3f80_0000);
static UPKEEP: Upkeep = Upkeep::new();

/// Whether the interface for phones is used.
pub(crate) fn on() -> bool {
    #[cfg(test)]
    if FOR_TESTS.get() {
        return true;
    }
    cfg!(target_os = "android")
}

#[cfg(test)]
thread_local! {
    /// Lets tests draw the interface for phones on a computer.
    pub(crate) static FOR_TESTS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The back gesture arrives on a thread of Android. The next frame acts on it.
static BACK: AtomicBool = AtomicBool::new(false);

fn take_back() -> bool {
    BACK.swap(false, Ordering::AcqRel)
}

/// How much larger than usual the interface is. Everything grows and not only the text, so it stays
/// together; `rust_glass::Options::min_size` keeps enough of it on the screen.
pub(crate) fn zoom() -> f32 {
    f32::from_bits(TEXT_SIZE.load(Ordering::Acquire))
}

/// The size of text in the settings of Android, where 1 is the usual one.
pub fn set_text_size(scale: f32) {
    if scale.is_finite() {
        TEXT_SIZE.store(scale.clamp(0.85, 2.).to_bits(), Ordering::Release);
        tray::wake()
    }
}

/// Whether a screen reader such as TalkBack is on.
pub fn set_screen_reader(on: bool) {
    rust_glass::reader::set_on(on);
    tray::wake()
}

/// What somebody does through the screen reader.
pub fn ask(what: rust_glass::reader::Ask) {
    rust_glass::reader::ask(what);
    tray::wake()
}

/// Goes to the home screen. The music goes on.
fn leave() {
    if let Some(Err(e)) = HOST.get().map(|host| host.move_to_back()) {
        log::warn!("back gesture: {e}")
    }
}

/// Tells the upkeep that something has happened, such as a new song.
pub(crate) fn wake() {
    UPKEEP.wake()
}

/// The narrowest page in points. Large text stops growing there.
const SMALLEST: f32 = 280.;

#[cfg(target_os = "android")]
mod start {
    use super::*;
    use crate::bridge::PlayerControl;
    use crate::{Desk, Mystify};
    use mystify_player::PlayerCommand;
    use rust_glass::{App, Context, FrameInfo};
    use std::path::Path;
    use rust_glass::winit::platform::android::activity::AndroidApp;

    /// How often the position is saved while music plays. Android ends apps without telling them.
    const SAVE_EVERY: Duration = Duration::from_secs(15);

    static LOGCAT: OnceLock<Box<dyn log::Log>> = OnceLock::new();

    /// The log of the system, next to the one of the app.
    pub(crate) fn echo(record: &log::Record) {
        if let Some(logcat) = LOGCAT.get() {
            logcat.log(record)
        }
    }

    /// Runs the app until its activity ends. The folder for its files and the keeper of the login key
    /// have to be known by then, see `user_data::set_root` and `login::set_key_store`.
    pub fn run(android: AndroidApp, host: Arc<dyn Host>, logcat: Box<dyn log::Log>) -> Result<(), String> {
        let _ = LOGCAT.set(logcat);
        crate::crash::install();
        let _ = HOST.set(host.clone());
        let stored = crate::stored_interface();
        let rt = crate::runtime()?;
        let entered = rt.enter();
        tokio::task::spawn_blocking(mystify_core::user_data::remove_old_logs);
        let (app, _) = crate::start_app(&rt, stored);
        let app = Arc::new(Mutex::new(app));
        let remote = Remote { app: app.clone(), host, runtime: rt.handle().clone() };
        crate::bridge::commands().connect(Arc::new(remote));
        let (kept, handle) = (app.clone(), rt.handle().clone());
        std::thread::Builder::new()
            .name("mystify-upkeep".into())
            .spawn(move || {
                let _entered = handle.enter();
                UPKEEP.run(|| lock(&kept).in_background())
            })
            .map_err(|e| e.to_string())?;
        let options = rust_glass::Options { title: "Mystify".into(), min_size: (SMALLEST, SMALLEST), ..Default::default() };
        let result = rust_glass::run_android(android, options, Phone(app));
        drop(entered);
        rt.shutdown_timeout(Duration::from_millis(250));
        result
    }

    /// Whether the app has no window: the upkeep takes over, and Spotify is asked less.
    fn set_away(away: bool) {
        crate::connect::set_away(away);
        UPKEEP.set_away(away)
    }

    /// The event loop's side of the app.
    struct Phone(Arc<Mutex<Mystify>>);

    impl App for Phone {
        fn decorations(&self) -> bool {
            lock(&self.0).decorations()
        }
        fn frame_limit(&self) -> Option<Duration> {
            lock(&self.0).frame_limit()
        }
        fn zoom(&self) -> f32 {
            lock(&self.0).zoom()
        }
        fn host_window(&mut self, window: Arc<Window>) {
            set_away(false);
            lock(&self.0).host_window(window)
        }
        fn window_dropped(&mut self) {
            let mut app = lock(&self.0);
            app.window_dropped();
            // Android may end the process at any time from here on.
            if let Some(d) = app.desk.as_mut() {
                d.save()
            }
            drop(app);
            set_away(true)
        }
        fn woken(&mut self, ctx: &mut Context) {
            lock(&self.0).woken(ctx)
        }
        fn closed(&mut self) {
            set_away(false);
            lock(&self.0).closed()
        }
        fn setup(&mut self, ctx: &mut Context) {
            lock(&self.0).setup(ctx)
        }
        fn update(&mut self, ctx: &mut Context, info: &FrameInfo) {
            lock(&self.0).update(ctx, info)
        }
        fn file_dropped(&mut self, ctx: &mut Context, path: &Path) {
            lock(&self.0).file_dropped(ctx, path)
        }
        fn seen(&mut self, seen: &[rust_glass::reader::Seen]) {
            if let Some(Err(e)) = HOST.get().map(|host| host.show_to_reader(seen)) {
                log::warn!("screen reader: {e}")
            }
        }
    }

    impl Mystify {
        /// One round of what a window otherwise does. Returns when the next one is due.
        fn in_background(&mut self) -> Duration {
            self.minimized_update();
            let Some(d) = self.desk.as_mut() else { return IDLE_ROUND };
            d.save_position_now_and_then();
            round(&d.local)
        }
    }

    impl Desk {
        fn save_position_now_and_then(&mut self) {
            static SAVED: Mutex<Option<Instant>> = Mutex::new(None);
            let mut saved = lock(&SAVED);
            if self.local.is_playing() && saved.is_none_or(|at| at.elapsed() >= SAVE_EVERY) {
                *saved = Some(Instant::now());
                self.save_position_async()
            }
        }
    }

    /// The buttons of the notification, the lock screen and the headset. They belong to what this phone
    /// plays, also while the app shows another device.
    struct Remote {
        app: Arc<Mutex<Mystify>>,
        host: Arc<dyn Host>,
        runtime: tokio::runtime::Handle,
    }

    impl Remote {
        fn with_desk(&self, act: impl FnOnce(&mut Desk)) {
            let _entered = self.runtime.enter();
            if let Some(d) = lock(&self.app).desk.as_mut() {
                act(d)
            }
            // Either the window or the upkeep shows what came of it.
            tray::wake()
        }
        fn step(&self, step: i8) {
            self.with_desk(|d| match (d.remote_target().is_some(), step > 0) {
                (false, _) => d.skip(step),
                (true, true) => d.player.next(),
                (true, false) => d.player.previous(),
            })
        }
    }

    impl PlayerControl for Remote {
        fn play(&self) {
            self.with_desk(|d| {
                if d.player.snapshot().now_playing.is_some() {
                    d.player.send(PlayerCommand::SetPaused(false))
                } else if d.remote_target().is_none() {
                    // What the play button does then: start Liked Songs.
                    d.toggle()
                }
            })
        }
        fn pause(&self) {
            self.with_desk(|d| {
                if d.player.snapshot().now_playing.is_some() {
                    d.player.send(PlayerCommand::SetPaused(true))
                }
            })
        }
        fn next(&self) {
            self.step(1)
        }
        fn previous(&self) {
            self.step(-1)
        }
        fn seek(&self, position_ms: u64) {
            self.with_desk(|d| d.player.seek_ms(position_ms))
        }
        fn stop(&self) {
            self.pause();
            self.with_desk(Desk::save)
        }
        fn focus_lost(&self) {
            self.pause()
        }
        fn back(&self) {
            BACK.store(true, Ordering::Release);
            tray::wake()
        }
    }
}
#[cfg(target_os = "android")]
pub(crate) use start::echo;
#[cfg(target_os = "android")]
pub use start::run;

fn lock<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

const PLAYING_ROUND: Duration = Duration::from_millis(500);
/// News wakes the upkeep by itself, so without music there is little to look after.
const IDLE_ROUND: Duration = Duration::from_secs(10);

fn round(a: &PlayerState) -> Duration {
    if a.is_playing() || a.audio_loading { PLAYING_ROUND } else { IDLE_ROUND }
}

/// Runs a round of upkeep when it is due and whenever something happens, as long as the app has no
/// window.
struct Upkeep {
    state: Mutex<Waiting>,
    changed: Condvar,
}

struct Waiting {
    away: bool,
    woken: bool,
}

impl Upkeep {
    const fn new() -> Self {
        Self { state: Mutex::new(Waiting { away: false, woken: false }), changed: Condvar::new() }
    }
    fn wake(&self) {
        let mut state = lock(&self.state);
        if state.away && !state.woken {
            state.woken = true;
            self.changed.notify_all()
        }
    }
    fn set_away(&self, away: bool) {
        // The first round follows at once: the last frame may be a while ago.
        *lock(&self.state) = Waiting { away, woken: away };
        self.changed.notify_all()
    }
    /// Waits until a round is wanted, at the latest at `due` while the app is away.
    fn wait(&self, due: Instant) {
        let mut state = lock(&self.state);
        loop {
            if !state.away {
                state = self.changed.wait(state).unwrap_or_else(PoisonError::into_inner);
                continue;
            }
            let left = due.saturating_duration_since(Instant::now());
            if state.woken || left.is_zero() {
                state.woken = false;
                return;
            }
            state = self.changed.wait_timeout(state, left).unwrap_or_else(PoisonError::into_inner).0;
        }
    }
    fn run(&self, mut round: impl FnMut() -> Duration) {
        let mut due = Instant::now();
        loop {
            self.wait(due);
            due = Instant::now() + round();
            // Many wake-ups in a row are one piece of news.
            std::thread::sleep(Duration::from_millis(20))
        }
    }
}

/// The playback controls of Android, under the name that the other systems have for theirs.
pub struct Media {
    host: Arc<dyn Host>,
    shown: Option<(NowPlaying, Instant)>,
    art: Art,
    /// The last step that was asked for outside the app. [`Remote`] tells the app itself.
    pub direction: Arc<AtomicI8>,
}

impl Media {
    pub fn start(_: &Window, _: &Player) -> Option<Self> {
        Some(Self::new(HOST.get()?.clone(), Art::start()))
    }
    fn new(host: Arc<dyn Host>, art: Art) -> Self {
        Self { host, shown: None, art, direction: Default::default() }
    }
    /// Tells Android what plays, when that is news.
    pub fn sync(&mut self, a: &PlayerState) -> Result<(), ()> {
        let mut now = describe(a);
        now.cover = self.art.of(a);
        if self.shown.as_ref().is_some_and(|(shown, at)| !is_news(shown, &now, at.elapsed())) {
            return Ok(());
        }
        let published = self.host.publish(&now).map_err(|e| log::warn!("playback controls: {e}"));
        // One that failed is not tried again before the next news.
        self.shown = Some((now, Instant::now()));
        published
    }
}

impl Drop for Media {
    fn drop(&mut self) {
        let _ = self.host.publish(&NowPlaying::idle());
    }
}

fn describe(a: &PlayerState) -> NowPlaying {
    let Some(song) = &a.now_playing else { return NowPlaying::idle() };
    let artist = if song.artists.is_empty() {
        song.artist_names.clone()
    } else {
        song.artists.iter().map(|x| x.name.as_str()).collect::<Vec<_>>().join(", ")
    };
    NowPlaying {
        title: song.title.clone(),
        artist,
        album: song.album.as_ref().map(|x| x.name.clone()).unwrap_or_default(),
        cover: None,
        duration_ms: if a.duration_ms > 0 { a.duration_ms } else { song.duration_ms } as i64,
        position_ms: a.position_ms as i64,
        state: if a.audio_loading {
            PlayState::Buffering
        } else if a.is_playing() {
            PlayState::Playing
        } else {
            PlayState::Paused
        },
        can_next: true,
        can_previous: true,
    }
}

/// Android counts on by itself while a song plays, so only a jump is news.
fn is_news(shown: &NowPlaying, now: &NowPlaying, since: Duration) -> bool {
    const DRIFT_MS: i64 = 1500;
    let played = if shown.state == PlayState::Playing { since.as_millis() as i64 } else { 0 };
    let expected = shown.position_ms + played;
    (now.position_ms - expected).abs() > DRIFT_MS || NowPlaying { position_ms: now.position_ms, ..shown.clone() } != *now
}

/// Gets the cover of the song that plays.
struct Art {
    ask: mpsc::Sender<String>,
    got: mpsc::Receiver<(String, Vec<u8>)>,
    url: String,
    cover: Option<Cover>,
}

impl Art {
    fn start() -> Self {
        let client = std::cell::OnceCell::new();
        Self::with(move |url| {
            let client = client.get_or_init(|| {
                let builder = reqwest::blocking::ClientBuilder::from(mystify_core::proxy::client_builder());
                builder.timeout(Duration::from_secs(10)).build().unwrap_or_default()
            });
            fetch(client, url)
        })
    }
    fn with(fetch: impl Fn(&str) -> Option<Vec<u8>> + Send + 'static) -> Self {
        let (ask, asked) = mpsc::channel::<String>();
        let (give, got) = mpsc::channel();
        let _ = std::thread::Builder::new().name("mystify-cover".into()).spawn(move || {
            while let Ok(mut url) = asked.recv() {
                // After several quick skips only the last song matters.
                while let Ok(newer) = asked.try_recv() {
                    url = newer
                }
                let Some(bytes) = fetch(&url) else { continue };
                if give.send((url, bytes)).is_err() {
                    break;
                }
                tray::wake()
            }
        });
        Self { ask, got, url: String::new(), cover: None }
    }
    /// The cover if it is here already. Otherwise it follows with a later call.
    fn of(&mut self, a: &PlayerState) -> Option<Cover> {
        let url = a.now_playing.as_ref().and_then(|t| t.art.pick(640)).unwrap_or_default();
        if url != self.url {
            self.cover = None;
            self.url = url;
            if !self.url.is_empty() {
                let _ = self.ask.send(self.url.clone());
            }
        }
        while let Ok((url, bytes)) = self.got.try_recv() {
            if url == self.url {
                self.cover = Some(Cover::Bytes(bytes))
            }
        }
        self.cover.clone()
    }
}

#[cfg(target_os = "android")]
use crate::media::fetch_art_bytes as fetch;
#[cfg(not(target_os = "android"))]
fn fetch(_: &reqwest::blocking::Client, _: &str) -> Option<Vec<u8>> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bridge::{HostError, KEY_LEN};
    use mystify_core::catalog::{ImageSource, Track};
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[derive(Default)]
    struct Shell(Mutex<Vec<NowPlaying>>);

    impl Host for Shell {
        fn publish(&self, now: &NowPlaying) -> Result<(), HostError> {
            lock(&self.0).push(now.clone());
            Ok(())
        }
        fn load_key(&self) -> Result<Option<[u8; KEY_LEN]>, HostError> {
            Ok(None)
        }
        fn save_key(&self, _: &[u8; KEY_LEN]) -> Result<(), HostError> {
            Ok(())
        }
        fn open_link(&self, _: &str) -> Result<(), HostError> {
            Ok(())
        }
        fn copy_text(&self, _: &str) -> Result<(), HostError> {
            Ok(())
        }
        fn move_to_back(&self) -> Result<(), HostError> {
            Ok(())
        }
    }

    fn playing(title: &str) -> PlayerState {
        let mut song = Track { title: title.into(), artist_names: "Someone".into(), duration_ms: 200_000, ..Default::default() };
        song.art.sources.push(ImageSource { url: format!("https://covers.test/{title}"), width: Some(640), height: Some(640) });
        PlayerState { now_playing: Some(song), playing: true, position_ms: 5_000, ..Default::default() }
    }

    #[test]
    fn android_hears_only_news() {
        let shell = Arc::new(Shell::default());
        let mut media = Media::new(shell.clone(), Art::with(|_| None));
        let count = || lock(&shell.0).len();
        let mut a = playing("One");
        media.sync(&a).unwrap();
        a.position_ms += 200;
        media.sync(&a).unwrap();
        assert_eq!(count(), 1, "the clock of the notification runs by itself");
        a.position_ms = 90_000;
        media.sync(&a).unwrap();
        assert_eq!(count(), 2, "a jump");
        a.paused = true;
        media.sync(&a).unwrap();
        assert_eq!(lock(&shell.0).last().unwrap().state, PlayState::Paused);
        media.sync(&playing("Two")).unwrap();
        assert_eq!(lock(&shell.0).last().unwrap().title, "Two");
        assert_eq!(count(), 4);
        drop(media);
        assert_eq!(lock(&shell.0).last().unwrap().state, PlayState::Idle, "signing out takes the notification away");
    }

    #[test]
    fn a_song_that_loads_keeps_the_phone_awake() {
        let mut a = playing("One");
        a.playing = false;
        a.audio_loading = true;
        assert_eq!(describe(&a).state, PlayState::Buffering);
        assert_eq!(round(&a), PLAYING_ROUND);
        a.audio_loading = false;
        assert_eq!(describe(&a).state, PlayState::Paused, "restored at the start, no stream yet");
        assert_eq!(round(&a), IDLE_ROUND);
        a.now_playing = None;
        assert_eq!(describe(&a).state, PlayState::Idle);
    }

    #[test]
    fn the_cover_follows_and_is_never_the_one_of_another_song() {
        let (release, wait) = mpsc::channel::<()>();
        let mut art = Art::with(move |url| {
            let _ = wait.recv();
            Some(url.as_bytes().to_vec())
        });
        assert_eq!(art.of(&playing("One")), None);
        // The worker is busy with the first cover when the listener goes on.
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(art.of(&playing("Two")), None);
        release.send(()).unwrap();
        release.send(()).unwrap();
        let end = Instant::now() + Duration::from_secs(5);
        let cover = loop {
            if let Some(cover) = art.of(&playing("Two")) {
                break cover;
            }
            assert!(Instant::now() < end, "no cover came");
            std::thread::sleep(Duration::from_millis(5));
        };
        assert_eq!(cover, Cover::Bytes(b"https://covers.test/Two".to_vec()));
    }

    #[test]
    fn upkeep_runs_only_without_a_window() {
        let upkeep: &'static Upkeep = Box::leak(Box::new(Upkeep::new()));
        static ROUNDS: AtomicUsize = AtomicUsize::new(0);
        let rounds = || ROUNDS.load(Ordering::SeqCst);
        let pause = || std::thread::sleep(Duration::from_millis(150));
        std::thread::spawn(move || {
            upkeep.run(|| {
                ROUNDS.fetch_add(1, Ordering::SeqCst);
                Duration::from_secs(60)
            })
        });
        upkeep.wake();
        pause();
        assert_eq!(rounds(), 0, "the window does it");
        upkeep.set_away(true);
        pause();
        assert_eq!(rounds(), 1, "one at once");
        upkeep.wake();
        pause();
        assert_eq!(rounds(), 2, "and one for news, long before it is due");
        upkeep.set_away(false);
        upkeep.wake();
        pause();
        assert_eq!(rounds(), 2);
    }
}
