package io.github.thanhngochoang.mystify

/** What the Rust player says it is doing. The codes are the ones in `jni_boundary.rs`. */
object PlayState {
    const val IDLE = 0
    const val BUFFERING = 1
    const val PLAYING = 2
    const val PAUSED = 3
}

class NowPlaying(
    val title: String,
    val artist: String,
    val album: String,
    val coverPath: String?,
    val coverBytes: ByteArray?,
    val durationMs: Long,
    val positionMs: Long,
    val state: Int,
    val canNext: Boolean,
    val canPrevious: Boolean,
) {
    val isIdle get() = state == PlayState.IDLE
    val isPlaying get() = state == PlayState.PLAYING

    /** Playing, or about to. The time between two songs counts, or the phone would fall asleep in it. */
    val wantsToPlay get() = isPlaying || state == PlayState.BUFFERING

    /** The same song, whatever else changed. Rust sends no track id. */
    val identity get() = "$title\u0000$artist\u0000$album"
}
