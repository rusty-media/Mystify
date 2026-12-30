package io.github.thanhngochoang.mystify

import android.media.AudioManager

/** What to do about a change of audio focus. */
enum class FocusAction { NONE, PAUSE, PAUSE_FOR_GOOD, RESUME }

/**
 * Decides, with no Android in it, how the player answers other apps. Lowering the volume for
 * [AudioManager.AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK] is done by Android itself on API 26 and newer
 * (the request does not ask to be paused when ducked), so it needs no answer here.
 */
class FocusPolicy {
    /** We paused because of a short interruption and will play again when it ends. */
    var resumeOnGain = false
        private set

    fun onChange(change: Int, playing: Boolean): FocusAction = when (change) {
        AudioManager.AUDIOFOCUS_LOSS -> {
            resumeOnGain = false
            FocusAction.PAUSE_FOR_GOOD
        }
        AudioManager.AUDIOFOCUS_LOSS_TRANSIENT -> if (playing) {
            resumeOnGain = true
            FocusAction.PAUSE
        } else {
            FocusAction.NONE
        }
        AudioManager.AUDIOFOCUS_GAIN -> if (resumeOnGain) {
            resumeOnGain = false
            FocusAction.RESUME
        } else {
            FocusAction.NONE
        }
        else -> FocusAction.NONE
    }

    /** A person pressed play or pause: the interruption is over, whatever it was. */
    fun forget() {
        resumeOnGain = false
    }
}
