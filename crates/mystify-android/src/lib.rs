//! Mystify for Android: the entry point Android loads and the one place that talks to the Kotlin
//! shell in `android/`. Everything but `android` also builds on the desktop, so it can be tested there.

pub mod bridge;
pub mod trial;
#[cfg(feature = "tone")]
pub mod tone;

#[cfg(target_os = "android")]
mod android;
