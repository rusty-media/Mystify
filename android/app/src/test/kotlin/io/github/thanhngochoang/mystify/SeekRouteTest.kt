package io.github.thanhngochoang.mystify

import androidx.media3.common.Player
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class SeekRouteTest {
    @Test
    fun anotherItemIsNextOrPrevious() {
        assertEquals(SeekRoute.Next, routeSeek(currentIndex = 1, targetIndex = 2, positionMs = 0))
        assertEquals(SeekRoute.Previous, routeSeek(currentIndex = 1, targetIndex = 0, positionMs = 0))
    }

    @Test
    fun theSameItemIsASeek() {
        assertEquals(SeekRoute.To(12_000), routeSeek(currentIndex = 0, targetIndex = 0, positionMs = 12_000))
        assertEquals(SeekRoute.To(0), routeSeek(currentIndex = 0, targetIndex = 0, positionMs = -5))
    }

    private fun now(canNext: Boolean, canPrevious: Boolean, durationMs: Long = 180_000) =
        NowPlaying("t", "a", "b", null, null, durationMs, 0, PlayState.PLAYING, canNext, canPrevious)

    @Test
    fun nextAndPreviousFollowWhatRustSays() {
        val none = commandIds(now(canNext = false, canPrevious = false))
        assertFalse(none.contains(Player.COMMAND_SEEK_TO_NEXT))
        assertFalse(none.contains(Player.COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM))
        assertTrue(none.contains(Player.COMMAND_PLAY_PAUSE))
        val both = commandIds(now(canNext = true, canPrevious = true))
        assertTrue(both.contains(Player.COMMAND_SEEK_TO_NEXT))
        assertTrue(both.contains(Player.COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM))
    }

    @Test
    fun noSeekBarWithoutADuration() {
        assertFalse(commandIds(now(true, true, durationMs = 0)).contains(Player.COMMAND_SEEK_IN_CURRENT_MEDIA_ITEM))
    }
}
