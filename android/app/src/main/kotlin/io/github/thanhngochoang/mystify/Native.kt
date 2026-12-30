package io.github.thanhngochoang.mystify

/**
 * Kotlin -> Rust. Each function only queues a command for the player and returns, so it is safe on
 * the main thread, and the Rust side delivers it on a thread of its own: it works with the activity
 * paused or gone. The Rust names are in `crates/mystify-android/src/android/jni_boundary.rs`.
 */
object Native {
    init {
        // Already loaded by GameActivity when the activity runs. This covers the service on its own.
        System.loadLibrary("mystify_android")
    }

    @JvmStatic external fun play()
    @JvmStatic external fun pause()
    @JvmStatic external fun next()
    @JvmStatic external fun previous()
    @JvmStatic external fun seekTo(positionMs: Long)
    @JvmStatic external fun stop()

    /** Another app took the sound for good. */
    @JvmStatic external fun focusLost()

    /** The back gesture. Rust decides what it does and calls `moveToBack` at the first page. */
    @JvmStatic external fun back()

    /** How large text is in the settings of Android. 1 is the usual size. */
    @JvmStatic external fun textSize(scale: Float)

    // ---- For ScreenReader ----

    @JvmStatic external fun screenReader(on: Boolean)
    @JvmStatic external fun readerAct(key: Long, what: Int)
    @JvmStatic external fun readerScroll(key: Long, on: Boolean)
}
