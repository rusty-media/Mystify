package io.github.thanhngochoang.mystify

import android.graphics.BitmapFactory
import android.net.Uri
import android.os.Looper
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.Player
import androidx.media3.common.SimpleBasePlayer
import androidx.media3.common.util.UnstableApi
import com.google.common.util.concurrent.Futures
import com.google.common.util.concurrent.ListenableFuture
import java.io.ByteArrayOutputStream
import java.io.File

/**
 * Shows the state of the Rust player to Media3 (notification, lock screen, headset buttons) and
 * hands what they ask for back to it. It owns no state: the answer to a button is whatever Rust
 * publishes next, so the notification never shows something that is not true.
 */
@UnstableApi
class RustPlayer(looper: Looper) : SimpleBasePlayer(looper) {
    private var currentIndex = 0

    /** Call on the main thread after Rust published. */
    fun refresh() = invalidateState()

    override fun getState(): State {
        val now = PlayerModel.current
        if (now == null || now.isIdle) {
            return State.Builder().setPlaybackState(Player.STATE_IDLE).build()
        }
        val items = ArrayList<MediaItemData>(3)
        if (now.canPrevious) items += placeholder("before")
        currentIndex = items.size
        items += current(now)
        if (now.canNext) items += placeholder("after")

        val playing = now.isPlaying || now.state == PlayState.BUFFERING
        return State.Builder()
            .setAvailableCommands(Player.Commands.Builder().addAll(*commandIds(now).toIntArray()).build())
            .setPlaybackState(if (now.state == PlayState.BUFFERING) Player.STATE_BUFFERING else Player.STATE_READY)
            .setPlayWhenReady(playing, Player.PLAY_WHEN_READY_CHANGE_REASON_USER_REQUEST)
            .setPlaylist(items)
            .setCurrentMediaItemIndex(currentIndex)
            .setContentPositionMs(
                if (now.isPlaying) PositionSupplier.getExtrapolating(now.positionMs, 1f) else PositionSupplier.getConstant(now.positionMs),
            )
            .build()
    }

    private fun current(now: NowPlaying): MediaItemData {
        val metadata = MediaMetadata.Builder()
            .setTitle(now.title)
            .setArtist(now.artist)
            .setAlbumTitle(now.album)
            .setIsPlayable(true)
        when {
            now.coverBytes != null -> scaledCover(now.coverBytes)?.let {
                metadata.setArtworkData(it, MediaMetadata.PICTURE_TYPE_FRONT_COVER)
            }
            now.coverPath != null -> metadata.setArtworkUri(Uri.fromFile(File(now.coverPath)))
        }
        return MediaItemData.Builder(now.identity)
            .setMediaItem(MediaItem.Builder().setMediaId(now.identity).setMediaMetadata(metadata.build()).build())
            .setMediaMetadata(metadata.build())
            .setDurationUs(if (now.durationMs > 0) now.durationMs * 1000 else C.TIME_UNSET)
            .setIsSeekable(now.durationMs > 0)
            .build()
    }

    private fun placeholder(id: String) = MediaItemData.Builder("mystify-$id").build()

    override fun handleSetPlayWhenReady(playWhenReady: Boolean): ListenableFuture<*> {
        if (playWhenReady) Native.play() else Native.pause()
        return Futures.immediateVoidFuture()
    }

    override fun handlePrepare(): ListenableFuture<*> = Futures.immediateVoidFuture()

    override fun handleStop(): ListenableFuture<*> {
        Native.stop()
        return Futures.immediateVoidFuture()
    }

    override fun handleSeek(mediaItemIndex: Int, positionMs: Long, seekCommand: Int): ListenableFuture<*> {
        when (val route = routeSeek(currentIndex, mediaItemIndex, positionMs)) {
            SeekRoute.Next -> Native.next()
            SeekRoute.Previous -> Native.previous()
            is SeekRoute.To -> Native.seekTo(route.positionMs)
        }
        return Futures.immediateVoidFuture()
    }

    override fun handleRelease(): ListenableFuture<*> = Futures.immediateVoidFuture()

    private companion object {
        /** A binder transaction holds about 1 MB, and a notification needs far less than a full cover. */
        const val COVER_SIDE = 512

        fun scaledCover(bytes: ByteArray): ByteArray? {
            val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            BitmapFactory.decodeByteArray(bytes, 0, bytes.size, bounds)
            if (bounds.outWidth <= 0) return null
            var sample = 1
            while (bounds.outWidth / (sample * 2) >= COVER_SIDE) sample *= 2
            val bitmap = BitmapFactory.decodeByteArray(bytes, 0, bytes.size, BitmapFactory.Options().apply { inSampleSize = sample })
                ?: return null
            return ByteArrayOutputStream().also { bitmap.compress(android.graphics.Bitmap.CompressFormat.JPEG, 90, it) }.toByteArray()
        }
    }
}
