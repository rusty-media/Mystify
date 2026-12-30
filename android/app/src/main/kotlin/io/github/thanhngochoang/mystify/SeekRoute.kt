package io.github.thanhngochoang.mystify

import androidx.media3.common.Player

/** What a seek that Media3 asks the player for means for the Rust player. */
sealed interface SeekRoute {
    data object Next : SeekRoute
    data object Previous : SeekRoute
    data class To(val positionMs: Long) : SeekRoute
}

/**
 * The player shows the song before and after the current one as placeholders, because Media3 only
 * offers next and previous when the playlist has them. A seek to another item is therefore next or
 * previous, and a seek inside the item is a seek. The "previous" button of a song that has played
 * for a while asks for position 0 in the same item: that restarts the song, as on every player.
 */
fun routeSeek(currentIndex: Int, targetIndex: Int, positionMs: Long): SeekRoute = when {
    targetIndex > currentIndex -> SeekRoute.Next
    targetIndex < currentIndex -> SeekRoute.Previous
    else -> SeekRoute.To(positionMs.coerceAtLeast(0))
}

/** Which Media3 commands the notification, lock screen and headset may use for this state. */
fun commandIds(now: NowPlaying): List<Int> = buildList {
    add(Player.COMMAND_PLAY_PAUSE)
    add(Player.COMMAND_PREPARE)
    add(Player.COMMAND_STOP)
    add(Player.COMMAND_GET_CURRENT_MEDIA_ITEM)
    add(Player.COMMAND_GET_TIMELINE)
    add(Player.COMMAND_GET_METADATA)
    add(Player.COMMAND_SEEK_TO_PREVIOUS) // restarts the song when there is no earlier one
    if (now.durationMs > 0) add(Player.COMMAND_SEEK_IN_CURRENT_MEDIA_ITEM)
    if (now.canNext) {
        add(Player.COMMAND_SEEK_TO_NEXT)
        add(Player.COMMAND_SEEK_TO_NEXT_MEDIA_ITEM)
    }
    if (now.canPrevious) add(Player.COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM)
}
