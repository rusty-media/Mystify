package io.github.thanhngochoang.mystify

import android.view.KeyEvent
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class MediaButtonsTest {
    @Test
    fun headsetButtonsAreForThePlayer() {
        assertTrue(isMediaButton(KeyEvent.KEYCODE_HEADSETHOOK))
        assertTrue(isMediaButton(KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE))
        assertTrue(isMediaButton(KeyEvent.KEYCODE_MEDIA_NEXT))
    }

    @Test
    fun volumeBackAndTypingAreNot() {
        assertFalse(isMediaButton(KeyEvent.KEYCODE_VOLUME_UP))
        assertFalse(isMediaButton(KeyEvent.KEYCODE_BACK))
        assertFalse(isMediaButton(KeyEvent.KEYCODE_A))
    }
}
