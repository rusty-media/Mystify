package io.github.thanhngochoang.mystify

import android.media.AudioManager
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Test

class FocusPolicyTest {
    @Test
    fun aShortInterruptionPausesAndResumesWhenItEnds() {
        val policy = FocusPolicy()
        assertEquals(FocusAction.PAUSE, policy.onChange(AudioManager.AUDIOFOCUS_LOSS_TRANSIENT, playing = true))
        assertEquals(FocusAction.RESUME, policy.onChange(AudioManager.AUDIOFOCUS_GAIN, playing = false))
        assertEquals(FocusAction.NONE, policy.onChange(AudioManager.AUDIOFOCUS_GAIN, playing = true))
    }

    @Test
    fun aShortInterruptionWhilePausedDoesNotStartAnythingLater() {
        val policy = FocusPolicy()
        assertEquals(FocusAction.NONE, policy.onChange(AudioManager.AUDIOFOCUS_LOSS_TRANSIENT, playing = false))
        assertEquals(FocusAction.NONE, policy.onChange(AudioManager.AUDIOFOCUS_GAIN, playing = false))
    }

    @Test
    fun aLossForGoodNeverResumes() {
        val policy = FocusPolicy()
        policy.onChange(AudioManager.AUDIOFOCUS_LOSS_TRANSIENT, playing = true)
        assertEquals(FocusAction.PAUSE_FOR_GOOD, policy.onChange(AudioManager.AUDIOFOCUS_LOSS, playing = false))
        assertFalse(policy.resumeOnGain)
        assertEquals(FocusAction.NONE, policy.onChange(AudioManager.AUDIOFOCUS_GAIN, playing = false))
    }

    @Test
    fun lowerVolumeIsLeftToAndroid() {
        val policy = FocusPolicy()
        assertEquals(FocusAction.NONE, policy.onChange(AudioManager.AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK, playing = true))
    }

    @Test
    fun aPressedButtonEndsTheInterruption() {
        val policy = FocusPolicy()
        policy.onChange(AudioManager.AUDIOFOCUS_LOSS_TRANSIENT, playing = true)
        policy.forget()
        assertEquals(FocusAction.NONE, policy.onChange(AudioManager.AUDIOFOCUS_GAIN, playing = false))
    }
}
