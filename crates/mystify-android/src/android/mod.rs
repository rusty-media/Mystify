//! The part that only exists on Android: the entry point Android calls and the JNI boundary.

mod jni_boundary;

use crate::bridge::{commands, Host, PlayerControl};
use crate::trial::Trial;
use android_activity::AndroidApp;
use jni_boundary::AndroidHost;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// winit can make its event loop once per process. So `android_main` runs once too: see the
/// comment on `MainActivity.onDestroy`, which makes the process start over instead.
static STARTED: AtomicBool = AtomicBool::new(false);

#[no_mangle]
fn android_main(app: AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_tag("Mystify")
            // More than this is the shader compiler talking to itself, thousands of lines at each start.
            .with_max_level(log::LevelFilter::Info),
    );
    std::panic::set_hook(Box::new(|info| log::error!("panic: {info}")));

    if STARTED.swap(true, Ordering::SeqCst) {
        // A second activity in a process that already used its event loop. The Kotlin side is
        // restarting the process; leaving now lets this activity finish.
        log::warn!("android_main called twice in one process; leaving");
        return;
    }
    log::info!("android_main starts");

    let host: Arc<dyn Host> = match AndroidHost::new(&app) {
        Ok(host) => Arc::new(host),
        Err(e) => {
            log::error!("cannot reach the Kotlin shell: {e}");
            return;
        }
    };

    if let Err(e) = prepare_core(&app, &host) {
        log::error!("{e}");
        return;
    }

    // CONNECT HERE (1/2): the real player, in place of the test tone. Commands from the notification,
    // the lock screen and the headset arrive on their own thread, so they work while the activity is
    // paused.
    let control = test_control(&host);
    commands().connect(Arc::clone(&control));

    // CONNECT HERE (2/2): the real interface, in place of the trial.
    let options = rust_glass::Options { title: "Mystify".into(), min_size: (320.0, 480.0), ..Default::default() };
    if let Err(e) = rust_glass::run_android(app, options, Trial::new(control)) {
        log::error!("the interface ended: {e}");
    }
    log::info!("android_main ends");
}

/// What the core has to know before anything reads a file: its folder, and who keeps the login key.
fn prepare_core(app: &AndroidApp, host: &Arc<dyn Host>) -> Result<(), String> {
    let files = app.internal_data_path().ok_or("Android gave no folder for the app's files")?;
    // The standard temporary folder of Android is closed to apps. No other Rust thread reads the
    // environment yet.
    if let Some(cache) = files.parent().map(|p| p.join("cache")) {
        std::env::set_var("TMPDIR", cache);
    }
    mystify_core::user_data::set_root(files).map_err(|_| "the folder was set twice")?;
    mystify_core::login::set_key_store(Arc::new(LoginKey(Arc::clone(host))));
    Ok(())
}

/// The key to the login file, which the Kotlin shell keeps in the Android Keystore.
struct LoginKey(Arc<dyn Host>);

impl mystify_core::login::KeyStore for LoginKey {
    fn load(&self) -> Result<Option<[u8; 32]>, String> {
        self.0.load_key().map_err(|e| e.to_string())
    }
    fn save(&self, key: &[u8; 32]) -> Result<(), String> {
        self.0.save_key(key).map_err(|e| e.to_string())
    }
}

#[cfg(feature = "tone")]
fn test_control(host: &Arc<dyn Host>) -> Arc<dyn PlayerControl> {
    check_login_key(host);
    let tone = crate::tone::Tone::start(Arc::clone(host));
    // Starts at once, so a tester only has to open the app and lock the phone.
    tone.play();
    tone
}

#[cfg(not(feature = "tone"))]
fn test_control(host: &Arc<dyn Host>) -> Arc<dyn PlayerControl> {
    Arc::new(crate::bridge::LogOnly { host: Arc::clone(host) })
}

/// Debug only: tries the key to the login file on this phone, and says in the log what came of it.
/// The key that it makes the first time stays, and is the one the login will use.
#[cfg(feature = "tone")]
fn check_login_key(host: &Arc<dyn Host>) {
    use std::io::Read;
    let result = host.load_key().and_then(|found| {
        if found.is_some() {
            return Ok("opened the one from an earlier start");
        }
        let mut key = [0; crate::bridge::KEY_LEN];
        std::fs::File::open("/dev/urandom")
            .and_then(|mut f| f.read_exact(&mut key))
            .map_err(|e| crate::bridge::HostError::Failed(e.to_string()))?;
        host.save_key(&key)?;
        if host.load_key()? != Some(key) {
            return Err(crate::bridge::HostError::Failed("another key came back".into()));
        }
        if host.save_key(&key).is_ok() {
            return Err(crate::bridge::HostError::Failed("a second key was accepted".into()));
        }
        Ok("made one, read it back, and a second was refused")
    });
    match result {
        Ok(what) => log::info!("login key: {what}"),
        Err(e) => log::error!("login key: {e}"),
    }
}
