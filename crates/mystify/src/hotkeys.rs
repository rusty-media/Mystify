//! Shortcuts that work while another window has the focus, on Windows and macOS.
use rust_glass::context::Waker;
use std::sync::mpsc::Receiver;

/// Whether this system has them.
pub const OFFERED: bool = cfg!(any(windows, target_os = "macos"));

#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hotkey {
    Toggle,
    Next,
    Previous,
    Louder,
    Quieter,
}

pub struct Hotkeys {
    pressed: Receiver<Hotkey>,
    /// Combinations another program has taken.
    pub taken: Vec<&'static str>,
    _listener: imp::Listener,
}

impl Hotkeys {
    /// Takes the combinations until it is dropped. macOS wants both on the main thread.
    pub fn start(waker: Option<Waker>) -> Option<Self> {
        let (listener, pressed, taken) = imp::start(waker)?;
        Some(Self { pressed, taken, _listener: listener })
    }

    pub fn next(&self) -> Option<Hotkey> {
        self.pressed.try_recv().ok()
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use super::*;
    use std::{
        ffi::c_void,
        ptr::{null_mut, NonNull},
        sync::mpsc::{channel, Sender},
    };

    // Names of the system's `CarbonEvents.h`. This needs no permission of the listener, unlike
    // reading the keyboard.
    #[link(name = "Carbon", kind = "framework")]
    extern "C" {
        fn GetApplicationEventTarget() -> *mut c_void;
        fn InstallEventHandler(target: *mut c_void, handler: Handler, count: usize, kinds: *const Kind, data: *mut c_void, out: *mut *mut c_void) -> i32;
        fn RemoveEventHandler(handler: *mut c_void) -> i32;
        fn RegisterEventHotKey(key: u32, modifiers: u32, id: KeyId, target: *mut c_void, options: u32, out: *mut *mut c_void) -> i32;
        fn UnregisterEventHotKey(key: *mut c_void) -> i32;
        fn GetEventParameter(event: *mut c_void, name: u32, kind: u32, actual_kind: *mut u32, size: usize, actual_size: *mut usize, out: *mut c_void) -> i32;
    }

    type Handler = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32;

    #[repr(C)]
    pub(super) struct Kind {
        pub class: u32,
        pub kind: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub(super) struct KeyId {
        pub signature: u32,
        pub id: u32,
    }

    pub(super) const PRESSED: Kind = Kind { class: u32::from_be_bytes(*b"keyb"), kind: 5 };
    pub(super) const DIRECT_OBJECT: u32 = u32::from_be_bytes(*b"----");
    pub(super) const HOT_KEY_ID: u32 = u32::from_be_bytes(*b"hkid");
    pub(super) const OURS: u32 = u32::from_be_bytes(*b"Myst");
    const NOT_HANDLED: i32 = -9874;
    const SHIFT_OPTION_CONTROL: u32 = 0x200 | 0x800 | 0x1000;
    /// Fails when another program has the combination, instead of both getting it.
    const EXCLUSIVE: u32 = 1;

    pub(super) const KEYS: [(Hotkey, u32, &str); 5] = [
        (Hotkey::Toggle, 0x31, "Control+Option+Shift+Space"),
        (Hotkey::Next, 0x7c, "Control+Option+Shift+→"),
        (Hotkey::Previous, 0x7b, "Control+Option+Shift+←"),
        (Hotkey::Louder, 0x7e, "Control+Option+Shift+↑"),
        (Hotkey::Quieter, 0x7d, "Control+Option+Shift+↓"),
    ];

    struct Told {
        pressed: Sender<Hotkey>,
        waker: Option<Waker>,
    }

    pub struct Listener {
        keys: Vec<*mut c_void>,
        handler: *mut c_void,
        told: NonNull<Told>,
    }

    impl Drop for Listener {
        fn drop(&mut self) {
            // SAFETY: all of them come from `start`, and `told` goes after the handler that reads it.
            unsafe {
                for key in &self.keys {
                    UnregisterEventHotKey(*key);
                }
                RemoveEventHandler(self.handler);
                drop(Box::from_raw(self.told.as_ptr()));
            }
        }
    }

    unsafe extern "C" fn on_press(_: *mut c_void, event: *mut c_void, told: *mut c_void) -> i32 {
        let mut id = KeyId::default();
        let read = GetEventParameter(event, DIRECT_OBJECT, HOT_KEY_ID, null_mut(), size_of::<KeyId>(), null_mut(), (&raw mut id).cast());
        let key = KEYS.get(id.id as usize).filter(|_| read == 0 && id.signature == OURS);
        let Some((hotkey, ..)) = key else { return NOT_HANDLED };
        let told = &*told.cast::<Told>();
        let _ = told.pressed.send(*hotkey);
        if let Some(waker) = &told.waker {
            waker.wake()
        }
        0
    }

    pub fn start(waker: Option<Waker>) -> Option<(Listener, Receiver<Hotkey>, Vec<&'static str>)> {
        let (tx, pressed) = channel();
        let told = NonNull::from(Box::leak(Box::new(Told { pressed: tx, waker })));
        // SAFETY: the handler gets `told`, which the listener keeps until the handler is removed.
        unsafe {
            let target = GetApplicationEventTarget();
            let mut handler = null_mut();
            if InstallEventHandler(target, on_press, 1, &PRESSED, told.as_ptr().cast(), &mut handler) != 0 {
                drop(Box::from_raw(told.as_ptr()));
                return None;
            }
            let mut listener = Listener { keys: Vec::new(), handler, told };
            let mut taken = Vec::new();
            for (id, (_, key, name)) in KEYS.iter().enumerate() {
                let id = KeyId { signature: OURS, id: id as u32 };
                let mut made = null_mut();
                if RegisterEventHotKey(*key, SHIFT_OPTION_CONTROL, id, target, EXCLUSIVE, &mut made) == 0 {
                    listener.keys.push(made)
                } else {
                    taken.push(*name)
                }
            }
            Some((listener, pressed, taken))
        }
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
mod imp {
    use super::*;

    pub struct Listener;

    pub fn start(_: Option<Waker>) -> Option<(Listener, Receiver<Hotkey>, Vec<&'static str>)> {
        None
    }
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::sync::mpsc::channel;
    use std::thread::JoinHandle;
    use windows::Win32::{
        Foundation::{LPARAM, WPARAM},
        System::Threading::GetCurrentThreadId,
        UI::{
            Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, VIRTUAL_KEY, VK_DOWN, VK_LEFT, VK_RIGHT, VK_SPACE, VK_UP},
            WindowsAndMessaging::{GetMessageW, PeekMessageW, PostThreadMessageW, MSG, PM_NOREMOVE, WM_HOTKEY, WM_QUIT},
        },
    };

    const KEYS: [(Hotkey, VIRTUAL_KEY, &str); 5] = [
        (Hotkey::Toggle, VK_SPACE, "Ctrl+Alt+Shift+Space"),
        (Hotkey::Next, VK_RIGHT, "Ctrl+Alt+Shift+→"),
        (Hotkey::Previous, VK_LEFT, "Ctrl+Alt+Shift+←"),
        (Hotkey::Louder, VK_UP, "Ctrl+Alt+Shift+↑"),
        (Hotkey::Quieter, VK_DOWN, "Ctrl+Alt+Shift+↓"),
    ];

    pub struct Listener {
        thread: u32,
        join: Option<JoinHandle<()>>,
    }

    impl Drop for Listener {
        fn drop(&mut self) {
            let told = unsafe { PostThreadMessageW(self.thread, WM_QUIT, WPARAM(0), LPARAM(0)) };
            // Waits, so that the combinations are free when they are asked for again.
            if let (Ok(()), Some(join)) = (told, self.join.take()) {
                let _ = join.join();
            }
        }
    }

    /// Hotkeys come as messages to the thread that registered them, so they get one of their own.
    pub fn start(waker: Option<Waker>) -> Option<(Listener, Receiver<Hotkey>, Vec<&'static str>)> {
        let (tx, pressed) = channel();
        let (ready_tx, ready) = channel();
        let join = std::thread::Builder::new()
            .name("hotkeys".into())
            .spawn(move || unsafe {
                let mut msg = MSG::default();
                // Makes the message queue, which has to be there before anyone posts to it.
                let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
                let mut taken = Vec::new();
                for (id, (hotkey, key, name)) in KEYS.iter().enumerate() {
                    let mut mods = MOD_CONTROL | MOD_ALT | MOD_SHIFT;
                    // Volume keeps going while its keys are held.
                    if !matches!(hotkey, Hotkey::Louder | Hotkey::Quieter) {
                        mods |= MOD_NOREPEAT
                    }
                    if RegisterHotKey(None, id as i32, mods, key.0 as u32).is_err() {
                        taken.push(*name)
                    }
                }
                let _ = ready_tx.send((GetCurrentThreadId(), taken));
                // 0 is WM_QUIT and -1 an error.
                while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                    if msg.message != WM_HOTKEY {
                        continue;
                    }
                    let Some((hotkey, ..)) = KEYS.get(msg.wParam.0) else { continue };
                    if tx.send(*hotkey).is_err() {
                        break;
                    }
                    if let Some(waker) = &waker {
                        waker.wake()
                    }
                }
                for id in 0..KEYS.len() {
                    let _ = UnregisterHotKey(None, id as i32);
                }
            })
            .ok()?;
        let (thread, taken) = ready.recv().ok()?;
        Some((Listener { thread, join: Some(join) }, pressed, taken))
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::{imp::*, *};
    use std::{ffi::c_void, ptr::{null, null_mut}};

    #[link(name = "Carbon", kind = "framework")]
    extern "C" {
        fn GetApplicationEventTarget() -> *mut c_void;
        fn CreateEvent(allocator: *const c_void, class: u32, kind: u32, when: f64, attributes: u32, out: *mut *mut c_void) -> i32;
        fn SetEventParameter(event: *mut c_void, name: u32, kind: u32, size: usize, data: *const c_void) -> i32;
        fn SendEventToEventTarget(event: *mut c_void, target: *mut c_void) -> i32;
        fn ReleaseEvent(event: *mut c_void);
    }

    /// What the system sends when a combination is pressed.
    fn press(signature: u32, id: u32) -> i32 {
        let key = KeyId { signature, id };
        unsafe {
            let mut event = null_mut();
            assert_eq!(CreateEvent(null(), PRESSED.class, PRESSED.kind, 0., 0, &mut event), 0);
            assert_eq!(SetEventParameter(event, DIRECT_OBJECT, HOT_KEY_ID, size_of::<KeyId>(), (&raw const key).cast()), 0);
            let result = SendEventToEventTarget(event, GetApplicationEventTarget());
            ReleaseEvent(event);
            result
        }
    }

    #[test]
    fn every_action_has_a_key_of_its_own() {
        for (n, (hotkey, key, name)) in KEYS.iter().enumerate() {
            assert!(KEYS[..n].iter().all(|(h, k, t)| h != hotkey && k != key && t != name));
        }
    }

    #[test]
    #[ignore = "takes the shortcuts of this Mac for a moment"]
    fn pressed_keys_arrive_until_it_is_dropped() {
        let keys = Hotkeys::start(None).unwrap();
        println!("taken: {:?}", keys.taken);
        for (id, (hotkey, ..)) in KEYS.iter().enumerate() {
            assert_eq!(press(OURS, id as u32), 0);
            assert_eq!(keys.next(), Some(*hotkey));
        }
        assert_ne!(press(OURS, 99), 0);
        assert_ne!(press(0, 0), 0, "the key of someone else");
        assert_eq!(keys.next(), None);
        // While they are held, nobody else gets them. Afterwards they are free again.
        assert_eq!(Hotkeys::start(None).unwrap().taken.len(), KEYS.len());
        let before = keys.taken.clone();
        drop(keys);
        assert_ne!(press(OURS, 0), 0);
        assert_eq!(Hotkeys::start(None).unwrap().taken, before);
    }
}
