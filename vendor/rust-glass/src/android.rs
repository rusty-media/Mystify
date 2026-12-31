//! What the window host needs from Android that winit does not give: the text of the keyboard,
//! the insets of the screen, the clipboard and links.

use std::sync::OnceLock;

use jni::objects::{JObject, JString};
use jni::refs::Reference as _;
use jni::{JValue, JavaVM, jni_sig, jni_str};
use winit::dpi::PhysicalSize;
use winit::platform::android::activity::input::{
    ImeOptions, InputType, TextInputAction, TextInputState, TextSpan,
};
use winit::platform::android::activity::{AndroidApp, InsetType};

use crate::context::Context;
use crate::geometry::Insets;
use crate::ime_sync::{FieldSync, Out, Units};
use crate::input::{Event, FieldKind};
use crate::insets;

/// The activity, for the calls that go through Java. Set by [`crate::run_android`]. It stays the
/// first one: winit makes its event loop once per process.
static APP: OnceLock<AndroidApp> = OnceLock::new();

pub(crate) fn remember(app: &AndroidApp) {
    let _ = APP.set(app.clone());
}

/// Says in the log how evenly the frames came, once after every longer movement. A system trace
/// does not see into the frames, and nobody sees them stutter in a report.
#[derive(Default)]
pub(crate) struct Motion {
    frames: Vec<crate::app::FrameTimes>,
    /// Time for which each of them waited until the display had room, in milliseconds.
    waits: Vec<f32>,
    wait: f32,
    /// When the last frame was handed over, and how long the next one can wait before it begins.
    done: Option<std::time::Instant>,
    /// Reports of a moving finger since the last frame, and how many frames had none, one or more.
    moves: usize,
    touched: [usize; 3],
    spare: f32,
}

impl Motion {
    /// When the next frame should begin. A frame reads the finger when it begins, so one that then
    /// waits for the display shows where the finger was. It is better to wait first.
    pub fn begin_at(&self) -> Option<std::time::Instant> {
        Some(self.done? + std::time::Duration::from_secs_f32(self.spare / 1000.0))
    }

    pub fn finger_moved(&mut self) {
        self.moves += 1;
    }

    pub fn waited(&mut self, wait: std::time::Duration) {
        self.wait = wait.as_secs_f32() * 1000.0;
    }

    pub fn add(&mut self, frame: crate::app::FrameTimes, goes_on: bool, limit: Option<std::time::Duration>, finger: bool) {
        let moves = std::mem::take(&mut self.moves);
        if finger {
            self.touched[moves.min(2)] += 1;
        }
        let wait = std::mem::take(&mut self.wait);
        // Some milliseconds stay for frames that take longer. Never more than a frame at 60 Hz.
        self.spare = if frame.interval_ms > 0.0 { (self.spare + wait - 4.0).clamp(0.0, 12.0) } else { 0.0 };
        self.done = Some(std::time::Instant::now());
        if frame.interval_ms > 0.0 {
            self.frames.push(frame);
            self.waits.push(wait);
        }
        if (goes_on && self.frames.len() < 1200) || self.frames.is_empty() {
            return;
        }
        let frames = std::mem::take(&mut self.frames);
        let mut waits = std::mem::take(&mut self.waits);
        if frames.len() < 60 {
            return;
        }
        let of = |f: fn(&crate::app::FrameTimes) -> f32| {
            let mut all: Vec<f32> = frames.iter().map(f).collect();
            all.sort_by(f32::total_cmp);
            format!("{:.1}/{:.1}", all[all.len() / 2], all[all.len() * 95 / 100])
        };
        let [none, one, more] = std::mem::take(&mut self.touched);
        waits.sort_by(f32::total_cmp);
        log::info!(
            "{} frames, median/95% ms: apart {}, interface {}, sending {}, gpu {}, waiting {:.1}/{:.1}, limit {}, finger reports in a frame 0/1/2+: {none}/{one}/{more}",
            frames.len(),
            of(|f| f.interval_ms),
            of(|f| f.ui_ms),
            of(|f| f.encode_ms),
            of(|f| f.gpu_ms.unwrap_or(0.0)),
            waits[waits.len() / 2],
            waits[waits.len() * 95 / 100],
            limit.map_or("none".into(), |l| format!("{:.1}", l.as_secs_f32() * 1000.0)),
        );
    }
}

/// The state of the window host that belongs to Android.
pub(crate) struct Bridge {
    app: AndroidApp,
    sync: FieldSync,
    /// What the screen reader was shown last.
    pub seen: Vec<crate::reader::Seen>,
    pub motion: Motion,
}

impl Bridge {
    pub fn new(app: AndroidApp) -> Self {
        remember(&app);
        Bridge { app, sync: FieldSync::default(), seen: Vec::new(), motion: Motion::default() }
    }

    /// Whether the keyboard has to be asked again soon, because it is taking over a state.
    pub fn settling(&self) -> bool {
        self.sync.settling()
    }

    /// What the keyboard changed in the text since the last time, as an event for the field.
    /// It is read in every turn of the event loop, because winit drops the events about it.
    pub fn text_event(&mut self, now: f64) -> Option<Event> {
        if !self.sync.active() {
            return None;
        }
        let s = self.app.text_input_state();
        let units = Units {
            text: s.text,
            selection: (s.selection.start, s.selection.end),
            composing: s.compose_region.map(|c| (c.start, c.end)),
        };
        self.sync.from_android(&units, now).map(|(id, f)| Event::Field(id, f))
    }

    /// Gives the keyboard the focused field of the frame that was just drawn, when it is new or
    /// changed by itself.
    pub fn after_frame(&mut self, ctx: &Context, now: f64) {
        let state = match self.sync.after_frame(ctx.field.as_ref(), now) {
            Out::Open(kind, state) => {
                let (input, options) = editor_info(kind);
                // Enter comes as a key and not as an action: winit drops the action.
                self.app.set_ime_editor_info(input, TextInputAction::Unspecified, options);
                state
            }
            Out::Push(state) => state,
            Out::Nothing | Out::Close => return,
        };
        let u = Units::from_field(&state);
        self.app.set_text_input_state(TextInputState {
            text: u.text,
            selection: TextSpan { start: u.selection.0, end: u.selection.1 },
            compose_region: u.composing.map(|(start, end)| TextSpan { start, end }),
        });
    }

    /// The safe area and the height of the keyboard, in points.
    pub fn insets(&self, size: PhysicalSize<u32>, ppp: f32) -> (Insets, f32) {
        let edges = |kind| {
            self.app.window_insets(kind).map(|r| insets::from_edges(r.left, r.top, r.right, r.bottom, ppp))
        };
        let (bars, cutout) = (edges(InsetType::SystemBars), edges(InsetType::DisplayCutout));
        let keyboard = edges(InsetType::Ime).map_or(0.0, |i| i.bottom);
        let safe = match (bars, cutout) {
            (None, None) => {
                // GameActivity has them; this is for a glue that does not.
                let r = self.app.content_rect();
                insets::from_content_rect((r.left, r.top, r.right, r.bottom), (size.width, size.height), ppp)
            }
            (a, b) => insets::union(a.unwrap_or_default(), b.unwrap_or_default()),
        };
        (safe, keyboard)
    }
}

/// What the keyboard is told about a field. No full screen editor: it would show text that is not ours.
fn editor_info(kind: FieldKind) -> (InputType, ImeOptions) {
    let text = InputType::TYPE_CLASS_TEXT;
    let input = match kind {
        FieldKind::Text | FieldKind::Search => text,
        FieldKind::Multiline => text | InputType::TYPE_TEXT_FLAG_MULTI_LINE | InputType::TYPE_TEXT_FLAG_CAP_SENTENCES,
        FieldKind::Password => text | InputType::TYPE_TEXT_VARIATION_PASSWORD,
    };
    let options = ImeOptions::IME_FLAG_NO_FULLSCREEN
        | ImeOptions::IMG_FLAG_NO_EXTRACT_UI
        | ImeOptions::IME_FLAG_NO_ENTER_ACTION;
    (input, options)
}

/// Runs `f` with the activity, on this thread attached to Java.
fn with_activity<R>(
    f: impl FnOnce(&mut jni::Env, &JObject) -> jni::errors::Result<R>,
) -> Result<R, String> {
    let app = APP.get().ok_or("the activity is not known yet")?;
    let vm = JavaVM::singleton().map_err(|e| e.to_string())?;
    let raw = app.activity_as_ptr() as jni::sys::jobject;
    vm.attach_current_thread(|env| {
        // SAFETY: the activity lives as long as `app`, which `APP` keeps.
        let activity = unsafe { env.as_cast_raw::<JObject>(&raw)? };
        f(env, &activity)
    })
    .map_err(|e: jni::errors::Error| e.to_string())
}

/// The clipboard of the system. An app only reads it while it is in front.
pub(crate) fn clipboard_text() -> Option<String> {
    let text = with_activity(|env, activity| {
        let name = env.new_string("clipboard")?;
        let manager = env
            .call_method(
                activity,
                jni_str!("getSystemService"),
                jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;"),
                &[JValue::Object(&name)],
            )?
            .l()?;
        let clip = env
            .call_method(&manager, jni_str!("getPrimaryClip"), jni_sig!("()Landroid/content/ClipData;"), &[])?
            .l()?;
        if clip.is_null() {
            return Ok(None);
        }
        let count = env.call_method(&clip, jni_str!("getItemCount"), jni_sig!("()I"), &[])?.i()?;
        if count < 1 {
            return Ok(None);
        }
        let item = env
            .call_method(
                &clip,
                jni_str!("getItemAt"),
                jni_sig!("(I)Landroid/content/ClipData$Item;"),
                &[JValue::Int(0)],
            )?
            .l()?;
        let seq = env
            .call_method(
                &item,
                jni_str!("coerceToText"),
                jni_sig!("(Landroid/content/Context;)Ljava/lang/CharSequence;"),
                &[JValue::Object(activity)],
            )?
            .l()?;
        if seq.is_null() {
            return Ok(None);
        }
        let string = env
            .call_method(&seq, jni_str!("toString"), jni_sig!("()Ljava/lang/String;"), &[])?
            .l()?;
        let string = env.cast_local::<JString>(string)?;
        Ok(Some(string.try_to_string(env)?))
    });
    match text {
        Ok(t) => t,
        Err(e) => {
            log::warn!("cannot read the clipboard: {e}");
            None
        }
    }
}

pub(crate) fn set_clipboard_text(text: &str) {
    let done = with_activity(|env, activity| {
        let name = env.new_string("clipboard")?;
        let manager = env
            .call_method(
                activity,
                jni_str!("getSystemService"),
                jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;"),
                &[JValue::Object(&name)],
            )?
            .l()?;
        let label = env.new_string("Mystify")?;
        let content = env.new_string(text)?;
        let class = env.find_class(jni_str!("android/content/ClipData"))?;
        let clip = env
            .call_static_method(
                &class,
                jni_str!("newPlainText"),
                jni_sig!("(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Landroid/content/ClipData;"),
                &[JValue::Object(&label), JValue::Object(&content)],
            )?
            .l()?;
        env.call_method(
            &manager,
            jni_str!("setPrimaryClip"),
            jni_sig!("(Landroid/content/ClipData;)V"),
            &[JValue::Object(&clip)],
        )?;
        Ok(())
    });
    if let Err(e) = done {
        log::warn!("cannot write the clipboard: {e}");
    }
}

/// Opens `url` with the app the system picks for it.
pub(crate) fn open_url(url: &str) -> Result<(), String> {
    with_activity(|env, activity| {
        let address = env.new_string(url)?;
        let uri_class = env.find_class(jni_str!("android/net/Uri"))?;
        let uri = env
            .call_static_method(
                &uri_class,
                jni_str!("parse"),
                jni_sig!("(Ljava/lang/String;)Landroid/net/Uri;"),
                &[JValue::Object(&address)],
            )?
            .l()?;
        let action = env.new_string("android.intent.action.VIEW")?;
        let intent_class = env.find_class(jni_str!("android/content/Intent"))?;
        let intent = env.new_object(
            &intent_class,
            jni_sig!("(Ljava/lang/String;Landroid/net/Uri;)V"),
            &[JValue::Object(&action), JValue::Object(&uri)],
        )?;
        env.call_method(
            activity,
            jni_str!("startActivity"),
            jni_sig!("(Landroid/content/Intent;)V"),
            &[JValue::Object(&intent)],
        )?;
        Ok(())
    })
}
