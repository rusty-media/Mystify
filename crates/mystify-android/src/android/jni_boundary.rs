//! The whole JNI boundary. Nothing else in the crate names a Java class, method or signature.
//!
//! Rust -> Kotlin: methods of `MainActivity` (see `MainActivity.kt`, "Called from Rust"), reached
//! through the activity object that android-activity gives us. No class lookup is needed, which is
//! the part that goes wrong on threads Java did not start.
//!
//! Kotlin -> Rust: the `Java_..._Native_*` functions at the bottom, for the Kotlin object `Native`.
//! They only put a [`Command`] on the channel in [`crate::bridge`] and return.

use crate::bridge::{commands, Action, Ask, Command, Cover, Host, HostError, NowPlaying, PlayState, Role, Seen, KEY_LEN};
use android_activity::AndroidApp;
use jni::objects::{JByteArray, JObject, JString, JValue};
use jni::refs::Global;
use jni::{jni_sig, jni_str, Env, JavaVM};
use std::ffi::c_void;

pub struct AndroidHost {
    vm: JavaVM,
    activity: Global<JObject<'static>>,
}

impl AndroidHost {
    pub fn new(app: &AndroidApp) -> Result<Self, HostError> {
        // SAFETY: both pointers come from android-activity and stay valid while `app` lives.
        let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
        let raw = app.activity_as_ptr() as jni::sys::jobject;
        let activity = vm
            .attach_current_thread(|env| {
                let local = unsafe { JObject::from_raw(env, raw) };
                env.new_global_ref(&local)
            })
            .map_err(failed)?;
        Ok(Self { vm, activity })
    }

    /// Runs `body` on this thread attached to the JVM. Java exceptions come back as errors.
    fn with<R>(&self, body: impl FnOnce(&mut Env<'_>, &JObject<'_>) -> jni::errors::Result<R>) -> Result<R, HostError> {
        self.vm.attach_current_thread(|env| body(env, &self.activity)).map_err(failed)
    }
}

fn failed(e: jni::errors::Error) -> HostError {
    HostError::Failed(e.to_string())
}

fn state_code(state: PlayState) -> i32 {
    match state {
        PlayState::Idle => 0,
        PlayState::Buffering => 1,
        PlayState::Playing => 2,
        PlayState::Paused => 3,
    }
}

/// Role and state of an element in one number. `ScreenReader.kt` takes it apart.
fn look(s: &Seen) -> i32 {
    let kind = match s.role {
        Role::Label => 0,
        Role::Heading => 1,
        Role::Switch | Role::CheckBox => 3,
        Role::Slider | Role::SpinButton => 4,
        Role::TextInput | Role::SearchInput | Role::MultilineTextInput | Role::PasswordInput => 5,
        Role::ScrollView => 7,
        Role::Image | Role::ProgressIndicator | Role::Meter | Role::Group | Role::List => 6,
        _ => 2,
    };
    let flag = |on: bool, bit: i32| if on { 1 << bit } else { 0 };
    kind | flag(s.toggled == Some(true), 4) | flag(s.selected, 5) | flag(s.disabled, 6) | flag(s.news, 7)
}

impl Host for AndroidHost {
    fn publish(&self, now: &NowPlaying) -> Result<(), HostError> {
        self.with(|env, activity| {
            let title = JString::from_str(env, &now.title)?;
            let artist = JString::from_str(env, &now.artist)?;
            let album = JString::from_str(env, &now.album)?;
            let cover_path = match &now.cover {
                Some(Cover::File(path)) => JString::from_str(env, path.to_string_lossy())?,
                _ => JString::null(),
            };
            let cover_bytes = match &now.cover {
                Some(Cover::Bytes(bytes)) => env.byte_array_from_slice(bytes)?,
                _ => JByteArray::null(),
            };
            env.call_method(
                activity,
                jni_str!("publishNowPlaying"),
                jni_sig!("(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;[BJJIZZ)V"),
                &[
                    JValue::Object(&title),
                    JValue::Object(&artist),
                    JValue::Object(&album),
                    JValue::Object(&cover_path),
                    JValue::Object(&cover_bytes),
                    JValue::Long(now.duration_ms),
                    JValue::Long(now.position_ms),
                    JValue::Int(state_code(now.state)),
                    JValue::Bool(now.can_next),
                    JValue::Bool(now.can_previous),
                ],
            )?;
            Ok(())
        })
    }

    fn load_key(&self) -> Result<Option<[u8; KEY_LEN]>, HostError> {
        // `loadKey` answers an empty array for "no key yet" and throws when the key cannot be
        // unlocked. The reason goes to logcat on the Kotlin side; the exception is not a secret.
        let bytes = self
            .with(|env, activity| {
                let value = env.call_method(activity, jni_str!("loadKey"), jni_sig!("()[B"), &[])?.l()?;
                let array = unsafe { JByteArray::from_raw(env, value.into_raw()) };
                env.convert_byte_array(&array)
            })
            .map_err(|_| HostError::KeyLocked)?;
        match bytes.len() {
            0 => Ok(None),
            KEY_LEN => Ok(Some(bytes.try_into().expect("length checked"))),
            other => Err(HostError::Failed(format!("the stored login key has {other} bytes"))),
        }
    }

    fn save_key(&self, key: &[u8; KEY_LEN]) -> Result<(), HostError> {
        self.with(|env, activity| {
            let array = env.byte_array_from_slice(key)?;
            env.call_method(activity, jni_str!("saveKey"), jni_sig!("([B)V"), &[JValue::Object(&array)])?;
            Ok(())
        })
    }

    fn open_link(&self, url: &str) -> Result<(), HostError> {
        let opened = self.with(|env, activity| {
            let url = JString::from_str(env, url)?;
            env.call_method(activity, jni_str!("openLink"), jni_sig!("(Ljava/lang/String;)Z"), &[JValue::Object(&url)])?
                .z()
        })?;
        if opened {
            Ok(())
        } else {
            Err(HostError::Failed("no app opened the link".into()))
        }
    }

    fn copy_text(&self, text: &str) -> Result<(), HostError> {
        self.with(|env, activity| {
            let text = JString::from_str(env, text)?;
            env.call_method(activity, jni_str!("copyText"), jni_sig!("(Ljava/lang/String;)V"), &[JValue::Object(&text)])?;
            Ok(())
        })
    }

    fn move_to_back(&self) -> Result<(), HostError> {
        self.with(|env, activity| {
            env.call_method(activity, jni_str!("moveToBack"), jni_sig!("()V"), &[])?;
            Ok(())
        })
    }

    fn show_to_reader(&self, seen: &[Seen]) -> Result<(), HostError> {
        // The id of each, then the id of what it is in.
        let ids: Vec<i64> = seen.iter().map(|s| s.id).chain(seen.iter().map(|s| s.page)).map(|id| id as i64).collect();
        let boxes: Vec<i32> = seen.iter().flat_map(|s| s.pixels).collect();
        let looks: Vec<i32> = seen.iter().map(look).collect();
        let numbers: Vec<f32> =
            seen.iter().flat_map(|s| s.numeric.map_or([0.; 3], |n| [n.value as f32, n.min as f32, n.max as f32])).collect();
        // One text instead of an array of them: each array element would be a call into Java.
        let texts = seen.iter().map(|s| s.text.replace('\0', "")).collect::<Vec<_>>().join("\0");
        self.with(|env, activity| {
            let id_array = env.new_long_array(ids.len())?;
            id_array.set_region(env, 0, &ids)?;
            let box_array = env.new_int_array(boxes.len())?;
            box_array.set_region(env, 0, &boxes)?;
            let look_array = env.new_int_array(looks.len())?;
            look_array.set_region(env, 0, &looks)?;
            let number_array = env.new_float_array(numbers.len())?;
            number_array.set_region(env, 0, &numbers)?;
            let text_array = env.byte_array_from_slice(texts.as_bytes())?;
            env.call_method(
                activity,
                jni_str!("showToReader"),
                jni_sig!("([J[I[I[F[B)V"),
                &[
                    JValue::Object(&id_array),
                    JValue::Object(&box_array),
                    JValue::Object(&look_array),
                    JValue::Object(&number_array),
                    JValue::Object(&text_array),
                ],
            )?;
            Ok(())
        })
    }
}

// Kotlin -> Rust. The first two arguments are the JNIEnv and the class of the Kotlin `object`;
// neither is needed. Nothing here may block, since Android calls it on the main thread.

#[no_mangle]
pub extern "system" fn Java_io_github_thanhngochoang_mystify_Native_play(_env: *mut c_void, _class: *mut c_void) {
    commands().send(Command::Play);
}

#[no_mangle]
pub extern "system" fn Java_io_github_thanhngochoang_mystify_Native_pause(_env: *mut c_void, _class: *mut c_void) {
    commands().send(Command::Pause);
}

#[no_mangle]
pub extern "system" fn Java_io_github_thanhngochoang_mystify_Native_next(_env: *mut c_void, _class: *mut c_void) {
    commands().send(Command::Next);
}

#[no_mangle]
pub extern "system" fn Java_io_github_thanhngochoang_mystify_Native_previous(_env: *mut c_void, _class: *mut c_void) {
    commands().send(Command::Previous);
}

#[no_mangle]
pub extern "system" fn Java_io_github_thanhngochoang_mystify_Native_seekTo(
    _env: *mut c_void,
    _class: *mut c_void,
    position_ms: i64,
) {
    commands().send(Command::Seek { position_ms: position_ms.max(0) as u64 });
}

#[no_mangle]
pub extern "system" fn Java_io_github_thanhngochoang_mystify_Native_stop(_env: *mut c_void, _class: *mut c_void) {
    commands().send(Command::Stop);
}

#[no_mangle]
pub extern "system" fn Java_io_github_thanhngochoang_mystify_Native_focusLost(_env: *mut c_void, _class: *mut c_void) {
    commands().send(Command::FocusLost);
}

#[no_mangle]
pub extern "system" fn Java_io_github_thanhngochoang_mystify_Native_back(_env: *mut c_void, _class: *mut c_void) {
    commands().send(Command::Back);
}

#[no_mangle]
pub extern "system" fn Java_io_github_thanhngochoang_mystify_Native_textSize(_env: *mut c_void, _class: *mut c_void, scale: f32) {
    mystify_app::phone::set_text_size(scale);
}

#[no_mangle]
pub extern "system" fn Java_io_github_thanhngochoang_mystify_Native_screenReader(_env: *mut c_void, _class: *mut c_void, on: u8) {
    mystify_app::phone::set_screen_reader(on != 0);
}

/// `what`: 0 press, 1 type here, 2 one step up, 3 one step down. The same numbers are in `ScreenReader.kt`.
#[no_mangle]
pub extern "system" fn Java_io_github_thanhngochoang_mystify_Native_readerAct(
    _env: *mut c_void,
    _class: *mut c_void,
    id: i64,
    what: i32,
) {
    let action = match what {
        0 => Action::Click,
        1 => Action::Focus,
        2 => Action::Increment,
        3 => Action::Decrement,
        _ => return,
    };
    mystify_app::phone::ask(Ask::Act(id as u64, action));
}

#[no_mangle]
pub extern "system" fn Java_io_github_thanhngochoang_mystify_Native_readerScroll(
    _env: *mut c_void,
    _class: *mut c_void,
    id: i64,
    on: u8,
) {
    mystify_app::phone::ask(Ask::Scroll { id: id as u64, on: on != 0 });
}
