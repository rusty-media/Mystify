//! Keeps a text field of the window and the text state of an input method in step.
//!
//! The keyboard of Android has a copy of the text with a selection and a region it is composing, and
//! changes all of it whenever it likes. With Telex it replaces letters it has already put in, also in
//! the middle of a text: "tieng" becomes "tiếng", and a word that was done can be taken up again.
//! So the two sides do not exchange keystrokes but whole states, and whoever changed since the last
//! time they agreed wins. Nothing here knows about Android, so that all of it runs in tests.
#![cfg_attr(not(target_os = "android"), allow(dead_code))]

use crate::context::Id;
use crate::input::{FieldKind, FieldState, FocusedField};

/// Longest text that is kept in step. The text input of Android holds 64 KiB, and a longer one
/// would come back cut off and replace the text of the field.
pub(crate) const MAX_TEXT: usize = 32 * 1024;

/// How long Android has to take over a state that was set, in seconds. It does so on another
/// thread, and until then it still reports the old state, which must not be taken for typing.
const SETTLE: f64 = 0.4;

/// The text input state of Android. Offsets count UTF-16 code units, as Java does. The text came
/// from modified UTF-8, which android-activity has already turned into a `String`, but it passes
/// the offsets on unchanged.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Units {
    pub text: String,
    /// Where the selection starts and where the caret is. Android may give them in any order.
    pub selection: (usize, usize),
    pub composing: Option<(usize, usize)>,
}

/// The byte offset of the UTF-16 offset `unit` in `text`. One in the middle of a character that
/// takes two units goes back to its start, and one past the end stops at the end.
pub(crate) fn byte_of(text: &str, unit: usize) -> usize {
    let mut units = 0;
    for (i, c) in text.char_indices() {
        units += c.len_utf16();
        if unit < units {
            return i;
        }
    }
    text.len()
}

/// The UTF-16 offset of the byte offset `byte` in `text`, which goes back to a character boundary.
pub(crate) fn unit_of(text: &str, byte: usize) -> usize {
    let mut byte = byte.min(text.len());
    while !text.is_char_boundary(byte) {
        byte -= 1;
    }
    text[..byte].encode_utf16().count()
}

impl Units {
    /// The state as the field has it.
    pub fn to_field(&self) -> FieldState {
        let at = |u| byte_of(&self.text, u);
        let composing = self.composing.map(|(a, b)| (at(a.min(b)), at(a.max(b)))).filter(|(a, b)| a != b);
        FieldState { text: self.text.clone(), anchor: at(self.selection.0), cursor: at(self.selection.1), composing }
    }

    /// The state as Android wants it.
    pub fn from_field(f: &FieldState) -> Self {
        let at = |b| unit_of(&f.text, b);
        Units {
            text: f.text.clone(),
            selection: (at(f.anchor), at(f.cursor)),
            composing: f.composing.map(|(a, b)| (at(a), at(b))).filter(|(a, b)| a != b),
        }
    }
}

/// What the host has to do for Android after a frame.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Out {
    Nothing,
    /// A field got focus: tell Android what kind of text it takes, and its state.
    Open(FieldKind, FieldState),
    /// The field changed by itself: give Android the new state.
    Push(FieldState),
    /// No field has focus any more.
    Close,
}

/// The state both sides last agreed on, and what is going on around it.
#[derive(Debug, Default)]
pub(crate) struct FieldSync {
    id: Option<Id>,
    synced: FieldState,
    /// Android was given `synced` at this time and may not have taken it yet.
    pending: Option<f64>,
    /// The field has been sent what Android did, and has not had a frame with it yet.
    awaiting: bool,
}

impl FieldSync {
    /// Whether a field has focus and so Android's state has to be read.
    pub fn active(&self) -> bool {
        self.id.is_some()
    }

    /// Whether Android is still taking over a state, and so has to be asked again soon.
    pub fn settling(&self) -> bool {
        self.pending.is_some()
    }

    /// Android's state `android` at time `now`, as seen before a frame. Returns what the field has
    /// to be told if Android changed something.
    pub fn from_android(&mut self, android: &Units, now: f64) -> Option<(Id, FieldState)> {
        let id = self.id?;
        if self.awaiting {
            // The field does not know the last change yet; it comes back after the next frame.
            return None;
        }
        let state = android.to_field();
        if let Some(since) = self.pending {
            if state == self.synced {
                self.pending = None;
                return None;
            }
            if now - since < SETTLE {
                return None;
            }
            // Android did not take it; what it says now is the truth.
            self.pending = None;
        }
        if state == self.synced {
            return None;
        }
        self.synced = state.clone();
        self.awaiting = true;
        Some((id, state))
    }

    /// The focused field `field` after a frame at time `now`.
    pub fn after_frame(&mut self, field: Option<&FocusedField>, now: f64) -> Out {
        self.awaiting = false;
        let Some(f) = field.filter(|f| f.state.text.len() <= MAX_TEXT) else {
            self.pending = None;
            return if self.id.take().is_some() { Out::Close } else { Out::Nothing };
        };
        if self.id != Some(f.id) {
            self.id = Some(f.id);
            self.synced = f.state.clone();
            self.pending = Some(now);
            return Out::Open(f.kind, f.state.clone());
        }
        if f.state != self.synced {
            // Typed on a hardware keyboard, a tap that moved the caret, or the app changed the text.
            self.synced = f.state.clone();
            self.pending = Some(now);
            return Out::Push(f.state.clone());
        }
        Out::Nothing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn units(text: &str, selection: (usize, usize), composing: Option<(usize, usize)>) -> Units {
        Units { text: text.into(), selection, composing }
    }

    fn field(text: &str, anchor: usize, cursor: usize, composing: Option<(usize, usize)>) -> FieldState {
        FieldState { text: text.into(), anchor, cursor, composing }
    }

    fn focused(id: u64, state: FieldState) -> FocusedField {
        FocusedField { id: Id(id), kind: FieldKind::Text, state }
    }

    #[test]
    fn utf16_offsets_become_bytes() {
        // "é" takes two bytes and one unit, the emoji four bytes and two units.
        let s = "aé😀b";
        assert_eq!(byte_of(s, 0), 0);
        assert_eq!(byte_of(s, 1), 1);
        assert_eq!(byte_of(s, 2), 3);
        assert_eq!(byte_of(s, 3), 3, "the middle of the emoji goes back to its start");
        assert_eq!(byte_of(s, 4), 7);
        assert_eq!(byte_of(s, 5), 8);
        assert_eq!(byte_of(s, 6), 8, "past the end");
        assert_eq!(byte_of(s, 1000), 8);
        assert_eq!(byte_of("", 3), 0);
    }

    #[test]
    fn bytes_become_utf16_offsets() {
        let s = "aé😀b";
        assert_eq!(unit_of(s, 0), 0);
        assert_eq!(unit_of(s, 1), 1);
        assert_eq!(unit_of(s, 3), 2);
        assert_eq!(unit_of(s, 4), 2, "the middle of a character goes back to its start");
        assert_eq!(unit_of(s, 7), 4);
        assert_eq!(unit_of(s, 8), 5);
        assert_eq!(unit_of(s, 99), 5);
        for (i, _) in s.char_indices() {
            assert_eq!(byte_of(s, unit_of(s, i)), i);
        }
    }

    #[test]
    fn vietnamese_composition_in_bytes() {
        // Gboard with Telex: "tieng" and then "tiếng" in the composing region.
        let typed = units("tieng", (5, 5), Some((0, 5))).to_field();
        assert_eq!(typed, field("tieng", 5, 5, Some((0, 5))));
        let done = units("tiếng", (5, 5), Some((0, 5))).to_field();
        // ế is one unit and three bytes.
        assert_eq!(done, field("tiếng", 7, 7, Some((0, 7))));
        let again = Units::from_field(&done);
        assert_eq!(again, units("tiếng", (5, 5), Some((0, 5))));
    }

    #[test]
    fn odd_states_from_android_are_repaired() {
        // Selection backwards: kept as it is, anchor first.
        assert_eq!(units("abc", (3, 1), None).to_field(), field("abc", 3, 1, None));
        // A region backwards is put in order; an empty one is none.
        assert_eq!(units("abc", (0, 0), Some((2, 0))).to_field().composing, Some((0, 2)));
        assert_eq!(units("abc", (0, 0), Some((2, 2))).to_field().composing, None);
        // Offsets past the end, as android-activity may report them.
        assert_eq!(units("abc", (4, 9), Some((1, 99))).to_field(), field("abc", 3, 3, Some((1, 3))));
        // Inside an emoji.
        assert_eq!(units("😀", (1, 1), None).to_field(), field("😀", 0, 0, None));
    }

    /// A text field and Android side by side, with the steps the host makes.
    struct Pair {
        sync: FieldSync,
        field: FocusedField,
        android: Units,
        now: f64,
        /// What the host sent Android.
        pushed: Vec<FieldState>,
        /// What the host sent the field.
        events: Vec<FieldState>,
    }

    impl Pair {
        fn new(text: &str) -> Self {
            let mut p = Pair {
                sync: FieldSync::default(),
                field: focused(7, field(text, text.len(), text.len(), None)),
                android: Units::default(),
                now: 0.0,
                pushed: vec![],
                events: vec![],
            };
            p.frame();
            // Android takes the state that was set, a little later.
            p.android = Units::from_field(&p.field.state);
            p.poll();
            assert_eq!(p.pushed.len(), 1, "opening sends the field");
            assert!(!p.sync.settling());
            p.pushed.clear();
            p
        }

        /// A frame of the window: the field takes what it was told, then the host looks.
        fn frame(&mut self) {
            self.now += 0.016;
            match self.sync.after_frame(Some(&self.field), self.now) {
                Out::Open(_, s) | Out::Push(s) => {
                    self.pushed.push(s);
                }
                Out::Nothing | Out::Close => {}
            }
        }

        /// The host reads Android before a frame, and the frame follows when something came.
        fn poll(&mut self) {
            self.now += 0.016;
            if let Some((id, s)) = self.sync.from_android(&self.android, self.now) {
                assert_eq!(id, Id(7));
                self.events.push(s.clone());
                self.field.state = s;
                self.frame();
            }
        }

        /// Android changes its state, as the keyboard does.
        fn keyboard(&mut self, text: &str, selection: (usize, usize), composing: Option<(usize, usize)>) {
            self.android = units(text, selection, composing);
            self.poll();
        }
    }

    #[test]
    fn telex_tieng_viet() {
        let mut p = Pair::new("");
        // The keys t-i-e-n-g, then "s" turns "tieng" into "tiếng".
        for (i, word) in ["t", "ti", "tie", "tien", "tieng"].iter().enumerate() {
            let n = i + 1;
            p.keyboard(word, (n, n), Some((0, n)));
        }
        assert_eq!(p.field.state, field("tieng", 5, 5, Some((0, 5))));
        p.keyboard("tiếng", (5, 5), Some((0, 5)));
        assert_eq!(p.field.state, field("tiếng", 7, 7, Some((0, 7))));
        // The space settles the word.
        p.keyboard("tiếng ", (6, 6), None);
        assert_eq!(p.field.state, field("tiếng ", 8, 8, None));
        // "viet" composes after it, and "ê" and "ṇ" change what is already in.
        p.keyboard("tiếng v", (7, 7), Some((6, 7)));
        p.keyboard("tiếng viet", (10, 10), Some((6, 10)));
        assert_eq!(p.field.state, field("tiếng viet", 12, 12, Some((8, 12))));
        p.keyboard("tiếng việt", (10, 10), Some((6, 10)));
        assert_eq!(p.field.state, field("tiếng việt", 14, 14, Some((8, 14))));
        p.keyboard("tiếng việt", (10, 10), None);
        assert_eq!(p.field.state, field("tiếng việt", 14, 14, None));
        assert!(p.pushed.is_empty(), "nothing the keyboard did went back to it: {:?}", p.pushed);
    }

    #[test]
    fn telex_correction_in_the_middle_of_a_word() {
        let mut p = Pair::new("tiếng việt");
        // The user taps after the "ế". The field moves its caret and tells Android.
        p.field.state = field("tiếng việt", 5, 5, None);
        p.frame();
        assert_eq!(p.pushed, vec![field("tiếng việt", 5, 5, None)]);
        p.pushed.clear();
        // Android still says the caret is at the end: that is its old state, not typing.
        p.poll();
        assert!(p.events.is_empty());
        // Android takes it, and nothing comes of that.
        p.keyboard("tiếng việt", (3, 3), None);
        assert!(p.events.is_empty());
        // The keyboard takes up the word to correct it. The text stays, the region is new.
        p.keyboard("tiếng việt", (3, 3), Some((0, 5)));
        assert_eq!(p.events, vec![field("tiếng việt", 5, 5, Some((0, 7)))]);
        p.keyboard("tiếng việt", (3, 3), Some((0, 5)));
        assert_eq!(p.events.len(), 1, "the same state twice is one change");
        // It replaces letters that are already in: more than appending.
        p.keyboard("tiềng việt", (5, 5), Some((0, 5)));
        assert_eq!(p.field.state, field("tiềng việt", 7, 7, Some((0, 7))));
        p.keyboard("tiềng việt", (5, 5), None);
        assert_eq!(p.field.state, field("tiềng việt", 7, 7, None));
        assert!(p.pushed.is_empty(), "{:?}", p.pushed);
    }

    #[test]
    fn deletions_and_selections() {
        let mut p = Pair::new("hello");
        p.keyboard("hell", (4, 4), None);
        assert_eq!(p.field.state, field("hell", 4, 4, None));
        p.keyboard("hell", (0, 4), None);
        assert_eq!(p.field.state, field("hell", 0, 4, None), "a selection");
        p.keyboard("", (0, 0), None);
        assert_eq!(p.field.state, field("", 0, 0, None), "the selection deleted");
        p.keyboard("a😀b", (3, 3), None);
        assert_eq!(p.field.state, field("a😀b", 5, 5, None), "after the emoji");
        p.keyboard("ab", (1, 1), None);
        assert_eq!(p.field.state, field("ab", 1, 1, None), "the emoji deleted");
        assert!(p.pushed.is_empty());
    }

    #[test]
    fn what_the_field_does_goes_to_android_once() {
        let mut p = Pair::new("abc");
        // A hardware key typed "d".
        p.field.state = field("abcd", 4, 4, None);
        p.frame();
        assert_eq!(p.pushed, vec![field("abcd", 4, 4, None)]);
        assert!(p.sync.settling());
        // Android has not got it yet and still says "abc": that is not a deletion.
        p.poll();
        p.poll();
        assert!(p.events.is_empty());
        assert!(p.field.state.text == "abcd");
        // It arrives, and nothing comes of it.
        p.android = Units::from_field(&p.field.state);
        p.poll();
        assert!(!p.sync.settling());
        p.frame();
        assert_eq!(p.pushed.len(), 1, "no echo");
        assert!(p.events.is_empty());
    }

    #[test]
    fn android_that_never_takes_it_wins_later() {
        let mut p = Pair::new("abc");
        p.field.state = field("abcd", 4, 4, None);
        p.frame();
        p.keyboard("abc", (3, 3), None);
        assert!(p.events.is_empty(), "still settling");
        p.now += 1.0;
        p.poll();
        assert_eq!(p.events, vec![field("abc", 3, 3, None)]);
    }

    #[test]
    fn a_change_between_poll_and_frame_is_not_lost_or_doubled() {
        let mut p = Pair::new("");
        p.keyboard("a", (1, 1), Some((0, 1)));
        // Android changes again before the field had a frame: the poll waits.
        p.android = units("ab", (2, 2), Some((0, 2)));
        p.sync.awaiting = true;
        p.poll();
        assert_eq!(p.events.len(), 1);
        // The frame ran: the next poll picks it up.
        p.sync.awaiting = false;
        p.poll();
        assert_eq!(p.events.len(), 2);
        assert_eq!(p.field.state.text, "ab");
    }

    #[test]
    fn the_field_that_fixes_up_what_it_got_wins() {
        let mut p = Pair::new("");
        // The app cuts the text after the keyboard typed it.
        p.android = units("abc", (3, 3), None);
        if let Some((_, s)) = p.sync.from_android(&p.android, 1.0) {
            p.field.state = s;
        }
        p.field.state.text = "ab".into();
        p.field.state.anchor = 2;
        p.field.state.cursor = 2;
        p.frame();
        assert_eq!(p.pushed, vec![field("ab", 2, 2, None)]);
    }

    #[test]
    fn focus_moves_between_fields() {
        let mut s = FieldSync::default();
        assert!(!s.active());
        let a = focused(1, field("one", 3, 3, None));
        assert_eq!(s.after_frame(Some(&a), 0.0), Out::Open(FieldKind::Text, a.state.clone()));
        assert!(s.active());
        assert_eq!(s.after_frame(Some(&a), 0.1), Out::Nothing);
        let b = focused(2, field("two", 0, 0, None));
        assert_eq!(s.after_frame(Some(&b), 0.2), Out::Open(FieldKind::Text, b.state.clone()));
        assert_eq!(s.after_frame(None, 0.3), Out::Close);
        assert!(!s.active());
        assert_eq!(s.after_frame(None, 0.4), Out::Nothing);
        assert_eq!(s.from_android(&units("x", (1, 1), None), 9.0), None, "no field, no text");
    }

    #[test]
    fn a_text_too_long_for_android_is_left_alone() {
        let mut s = FieldSync::default();
        let long = focused(1, field(&"a".repeat(MAX_TEXT + 1), 0, 0, None));
        assert_eq!(s.after_frame(Some(&long), 0.0), Out::Nothing);
        assert!(!s.active());
    }
}
