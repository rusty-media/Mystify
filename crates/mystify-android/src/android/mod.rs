//! The part that only exists on Android: the entry point Android calls and the JNI boundary.

mod jni_boundary;

use crate::bridge::{commands, Host, PlayerControl};
use android_activity::{AndroidApp, MainEvent, PollEvent};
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
            .with_max_level(if cfg!(debug_assertions) { log::LevelFilter::Debug } else { log::LevelFilter::Info }),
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

    // CONNECT HERE (1/2): the real player. Replace `control` with the app's implementation of
    // `PlayerControl`, and give the app `host` for `Host::publish`, `load_key`, `save_key`,
    // `open_link` and `copy_text`. Commands from the notification, the lock screen and the headset
    // arrive on their own thread, so they work while the activity is paused.
    let control: Arc<dyn PlayerControl> = test_control(&host);
    commands().connect(control);

    // CONNECT HERE (2/2): the interface. `rust-glass` takes over this loop: it needs `app` for the
    // window, and its event loop is made here, once. Until then this only answers the activity.
    run_activity_loop(&app);
    log::info!("android_main ends");
}

#[cfg(feature = "tone")]
fn test_control(host: &Arc<dyn Host>) -> Arc<dyn PlayerControl> {
    let tone = crate::tone::Tone::start(Arc::clone(host));
    // Starts at once, so a tester only has to open the app and lock the phone.
    tone.play();
    tone
}

#[cfg(not(feature = "tone"))]
fn test_control(host: &Arc<dyn Host>) -> Arc<dyn PlayerControl> {
    Arc::new(crate::bridge::LogOnly { host: Arc::clone(host) })
}

fn run_activity_loop(app: &AndroidApp) {
    let mut quit = false;
    while !quit {
        app.poll_events(None, |event| {
            if let PollEvent::Main(event) = event {
                log::debug!("activity event: {event:?}");
                if matches!(event, MainEvent::Destroy) {
                    quit = true;
                }
            }
        });
    }
}
