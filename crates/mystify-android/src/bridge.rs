//! What the Kotlin shell and the app say to each other, without any JNI in it.
//!
//! * App -> shell: [`Host`] (what is playing, the login key, links, the clipboard).
//! * Shell -> app: [`Command`]s, which [`Commands`] hands to a [`PlayerControl`] on a thread of its own.
//!
//! The thread is the point. winit stops delivering wake-ups once Android pauses the activity, so a
//! headset button pressed with the screen off must not wait for the event loop.

use std::collections::VecDeque;
use std::fmt;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, OnceLock};

pub const KEY_LEN: usize = 32;

/// Cover art for the notification and the lock screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cover {
    /// A file the app already has, which the shell can read itself.
    File(PathBuf),
    /// Encoded image bytes (JPEG or PNG).
    Bytes(Vec<u8>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayState {
    /// Nothing is loaded; the shell removes its notification.
    Idle,
    Buffering,
    Playing,
    Paused,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NowPlaying {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub cover: Option<Cover>,
    pub duration_ms: i64,
    pub position_ms: i64,
    pub state: PlayState,
    pub can_next: bool,
    pub can_previous: bool,
}

impl NowPlaying {
    pub fn idle() -> Self {
        Self {
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            cover: None,
            duration_ms: 0,
            position_ms: 0,
            state: PlayState::Idle,
            can_next: false,
            can_previous: false,
        }
    }
}

/// Something the shell could not do. The text is for the log, not for the listener.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostError {
    /// The Keystore key is gone or the stored key does not open. The caller must not make a new
    /// key: that would silently lock the user out of the saved login.
    KeyLocked,
    Failed(String),
}

impl fmt::Display for HostError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::KeyLocked => f.write_str("the saved login key cannot be unlocked"),
            Self::Failed(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for HostError {}

/// What the app asks of the Kotlin shell. Called from any thread.
pub trait Host: Send + Sync {
    /// Shows this in the media notification and on the lock screen.
    fn publish(&self, now: &NowPlaying) -> Result<(), HostError>;
    /// The login key, or `None` when none was saved yet. An error means it exists but is locked.
    fn load_key(&self) -> Result<Option<[u8; KEY_LEN]>, HostError>;
    /// Saves a new key. Refuses to replace one that exists.
    fn save_key(&self, key: &[u8; KEY_LEN]) -> Result<(), HostError>;
    /// Opens an https link in the browser.
    fn open_link(&self, url: &str) -> Result<(), HostError>;
    fn copy_text(&self, text: &str) -> Result<(), HostError>;
    /// Sends the app to the background, as the back gesture does at the first page.
    fn move_to_back(&self) -> Result<(), HostError>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Play,
    Pause,
    Next,
    Previous,
    Seek { position_ms: u64 },
    /// The notification was dismissed or the app swiped away: stop and save.
    Stop,
    /// Another app took the sound for good. Pause, and do not resume by yourself.
    FocusLost,
    /// The back gesture. Android no longer sends a key for it, so the shell forwards it.
    Back,
}

/// What a [`Command`] does in the app. Called on the dispatcher's thread, never on the event loop's.
pub trait PlayerControl: Send + Sync {
    fn play(&self);
    fn pause(&self);
    fn next(&self);
    fn previous(&self);
    fn seek(&self, position_ms: u64);
    fn stop(&self);
    fn focus_lost(&self);
    fn back(&self);
}

fn run(control: &dyn PlayerControl, command: Command) {
    match command {
        Command::Play => control.play(),
        Command::Pause => control.pause(),
        Command::Next => control.next(),
        Command::Previous => control.previous(),
        Command::Seek { position_ms } => control.seek(position_ms),
        Command::Stop => control.stop(),
        Command::FocusLost => control.focus_lost(),
        Command::Back => control.back(),
    }
}

/// More than a person can press while nobody listens; older ones are dropped, not newer ones.
const BACKLOG: usize = 32;

#[derive(Default)]
struct Inner {
    queue: VecDeque<Command>,
    control: Option<Arc<dyn PlayerControl>>,
    started: bool,
}

/// The channel from the shell to the app. Commands wait here until a [`PlayerControl`] is set.
#[derive(Default)]
pub struct Commands {
    inner: Mutex<Inner>,
    wake: Condvar,
}

impl Commands {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a command. Never blocks, so the JNI thread can call it.
    pub fn send(&self, command: Command) {
        let mut inner = self.lock();
        if let (Command::Seek { .. }, Some(Command::Seek { .. })) = (command, inner.queue.back()) {
            inner.queue.pop_back();
        }
        if inner.queue.len() == BACKLOG {
            inner.queue.pop_front();
        }
        inner.queue.push_back(command);
        self.wake.notify_one();
    }

    /// Takes the commands to the app from now on, including those that came earlier. Starts the
    /// dispatcher thread on the first call; later calls only replace the target.
    pub fn connect(self: &Arc<Self>, control: Arc<dyn PlayerControl>) {
        let mut inner = self.lock();
        inner.control = Some(control);
        if !inner.started {
            inner.started = true;
            let this = Arc::clone(self);
            std::thread::Builder::new()
                .name("mystify-commands".into())
                .spawn(move || this.dispatch())
                .expect("start the command thread");
        }
        self.wake.notify_one();
    }

    /// Keeps commands for later, which is what happens until the interface is connected.
    pub fn disconnect(&self) {
        self.lock().control = None;
    }

    pub fn pending(&self) -> usize {
        self.lock().queue.len()
    }

    fn dispatch(&self) {
        loop {
            let (control, command) = {
                let mut inner = self.lock();
                loop {
                    if let (Some(control), false) = (&inner.control, inner.queue.is_empty()) {
                        let control = Arc::clone(control);
                        break (control, inner.queue.pop_front().expect("checked above"));
                    }
                    inner = self.wake.wait(inner).unwrap_or_else(|e| e.into_inner());
                }
            };
            // The lock is free here, so a slow player cannot hold up `send`.
            run(control.as_ref(), command);
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// The one channel of the process. Kotlin has no object to hold, so it reaches this through JNI.
pub fn commands() -> &'static Arc<Commands> {
    static COMMANDS: OnceLock<Arc<Commands>> = OnceLock::new();
    COMMANDS.get_or_init(|| Arc::new(Commands::new()))
}

/// Stands in until the real player is connected: it only logs, and the back gesture leaves the app.
pub struct LogOnly {
    pub host: Arc<dyn Host>,
}

impl PlayerControl for LogOnly {
    fn play(&self) {
        log::info!("command: play (no player connected)");
    }
    fn pause(&self) {
        log::info!("command: pause (no player connected)");
    }
    fn next(&self) {
        log::info!("command: next (no player connected)");
    }
    fn previous(&self) {
        log::info!("command: previous (no player connected)");
    }
    fn seek(&self, position_ms: u64) {
        log::info!("command: seek to {position_ms} ms (no player connected)");
    }
    fn stop(&self) {
        log::info!("command: stop (no player connected)");
    }
    fn focus_lost(&self) {
        log::info!("command: audio focus lost (no player connected)");
    }
    fn back(&self) {
        if let Err(e) = self.host.move_to_back() {
            log::warn!("back gesture: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    struct Record(Mutex<mpsc::Sender<Command>>);

    impl Record {
        fn say(&self, command: Command) {
            self.0.lock().unwrap().send(command).unwrap();
        }
    }

    impl PlayerControl for Record {
        fn play(&self) {
            self.say(Command::Play)
        }
        fn pause(&self) {
            self.say(Command::Pause)
        }
        fn next(&self) {
            self.say(Command::Next)
        }
        fn previous(&self) {
            self.say(Command::Previous)
        }
        fn seek(&self, position_ms: u64) {
            self.say(Command::Seek { position_ms })
        }
        fn stop(&self) {
            self.say(Command::Stop)
        }
        fn focus_lost(&self) {
            self.say(Command::FocusLost)
        }
        fn back(&self) {
            self.say(Command::Back)
        }
    }

    fn recorder() -> (Arc<Record>, mpsc::Receiver<Command>) {
        let (tx, rx) = mpsc::channel();
        (Arc::new(Record(Mutex::new(tx))), rx)
    }

    const WAIT: Duration = Duration::from_secs(5);

    #[test]
    fn commands_sent_before_connecting_arrive_in_order() {
        let commands = Arc::new(Commands::new());
        commands.send(Command::Play);
        commands.send(Command::Next);
        assert_eq!(commands.pending(), 2);
        let (control, rx) = recorder();
        commands.connect(control);
        assert_eq!(rx.recv_timeout(WAIT), Ok(Command::Play));
        assert_eq!(rx.recv_timeout(WAIT), Ok(Command::Next));
    }

    #[test]
    fn commands_sent_while_connected_arrive_without_an_event_loop() {
        let commands = Arc::new(Commands::new());
        let (control, rx) = recorder();
        commands.connect(control);
        for command in [Command::Pause, Command::Seek { position_ms: 42_000 }, Command::Stop, Command::FocusLost, Command::Back] {
            commands.send(command);
            assert_eq!(rx.recv_timeout(WAIT), Ok(command));
        }
    }

    #[test]
    fn repeated_seeks_collapse_into_the_last() {
        let commands = Arc::new(Commands::new());
        for ms in [1_000, 2_000, 3_000] {
            commands.send(Command::Seek { position_ms: ms });
        }
        commands.send(Command::Play);
        assert_eq!(commands.pending(), 2);
        let (control, rx) = recorder();
        commands.connect(control);
        assert_eq!(rx.recv_timeout(WAIT), Ok(Command::Seek { position_ms: 3_000 }));
        assert_eq!(rx.recv_timeout(WAIT), Ok(Command::Play));
    }

    #[test]
    fn the_backlog_drops_the_oldest() {
        let commands = Arc::new(Commands::new());
        commands.send(Command::Stop);
        for _ in 0..BACKLOG {
            commands.send(Command::Next);
        }
        assert_eq!(commands.pending(), BACKLOG);
        let (control, rx) = recorder();
        commands.connect(control);
        assert_eq!(rx.recv_timeout(WAIT), Ok(Command::Next));
    }

    #[test]
    fn disconnecting_keeps_commands_for_the_next_player() {
        let commands = Arc::new(Commands::new());
        let (first, rx_first) = recorder();
        commands.connect(first);
        commands.send(Command::Play);
        assert_eq!(rx_first.recv_timeout(WAIT), Ok(Command::Play));
        commands.disconnect();
        commands.send(Command::Pause);
        let (second, rx_second) = recorder();
        commands.connect(second);
        assert_eq!(rx_second.recv_timeout(WAIT), Ok(Command::Pause));
    }

    struct Leaving(Mutex<u32>);

    impl Host for Leaving {
        fn publish(&self, _: &NowPlaying) -> Result<(), HostError> {
            Ok(())
        }
        fn load_key(&self) -> Result<Option<[u8; KEY_LEN]>, HostError> {
            Err(HostError::KeyLocked)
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
            *self.0.lock().unwrap() += 1;
            Ok(())
        }
    }

    #[test]
    fn without_a_player_the_back_gesture_leaves_the_app() {
        let host = Arc::new(Leaving(Mutex::new(0)));
        let stand_in = LogOnly { host: host.clone() };
        stand_in.back();
        stand_in.play();
        assert_eq!(*host.0.lock().unwrap(), 1);
    }

    #[test]
    fn a_locked_key_is_an_error_and_not_an_empty_answer() {
        let host = Leaving(Mutex::new(0));
        assert_eq!(host.load_key(), Err(HostError::KeyLocked));
    }
}
