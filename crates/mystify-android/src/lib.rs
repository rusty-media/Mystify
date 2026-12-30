//! Mystify for Android: the entry point Android loads and the one place that talks to the Kotlin
//! shell in `android/`. The app itself is `crates/mystify`, above all its `phone` module.

pub use mystify_app::bridge;
#[cfg(feature = "tone")]
pub mod tone;
#[cfg(feature = "tone")]
pub mod trial;

#[cfg(target_os = "android")]
mod android;
