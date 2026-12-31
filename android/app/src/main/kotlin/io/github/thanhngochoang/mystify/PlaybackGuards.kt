package io.github.thanhngochoang.mystify

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.net.wifi.WifiManager
import android.os.Handler
import android.os.Looper
import android.os.PowerManager
import android.util.Log

/**
 * What a music player owes the system while it plays: audio focus, silence when the headphones come
 * out, and a CPU that stays awake. All of it is taken when Rust says it is playing and given back
 * when it is not. Main thread only.
 */
class PlaybackGuards(context: Context) {
    private val app = context.applicationContext
    private val audio = app.getSystemService(AudioManager::class.java)
    private val power = app.getSystemService(PowerManager::class.java)
    private val wifi = app.getSystemService(WifiManager::class.java)

    private val policy = FocusPolicy()
    private var playing = false
    private var focus: AudioFocusRequest? = null
    private var noisyRegistered = false

    private val wakeLock = power.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "Mystify:playback").apply {
        setReferenceCounted(false)
    }

    // Only for a song that somebody waits for. Songs are downloaded whole and the next one long before
    // its turn, so the rest of the time Wi-Fi may save power. The low latency mode only works with the
    // screen on, so it is no use here. Android 14 treats the high-performance mode as that one, and
    // older versions still keep Wi-Fi awake with it.
    @Suppress("DEPRECATION")
    private val wifiLock = wifi.createWifiLock(
        WifiManager.WIFI_MODE_FULL_HIGH_PERF,
        "Mystify:playback",
    ).apply { setReferenceCounted(false) }

    private val noisy = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            if (intent.action == AudioManager.ACTION_AUDIO_BECOMING_NOISY) {
                Log.i(TAG, "headphones unplugged: pause")
                Native.pause()
            }
        }
    }

    private val onFocusChange = AudioManager.OnAudioFocusChangeListener { change ->
        when (policy.onChange(change, playing)) {
            FocusAction.PAUSE -> Native.pause()
            FocusAction.PAUSE_FOR_GOOD -> {
                Native.focusLost()
                abandonFocus()
            }
            FocusAction.RESUME -> Native.play()
            FocusAction.NONE -> Unit
        }
    }

    /** Call on every state Rust publishes. */
    fun update(now: NowPlaying?) {
        val nowPlaying = now?.wantsToPlay == true
        if (nowPlaying == playing) {
            hurry(nowPlaying && now?.state == PlayState.BUFFERING)
            return
        }
        playing = nowPlaying
        if (playing) {
            // The person asked for sound, so whatever interrupted us before no longer matters.
            policy.forget()
            if (!requestFocus()) {
                Log.i(TAG, "audio focus refused (a call?): pause")
                Native.pause()
                return
            }
            // A day is more than any album; it only keeps a forgotten lock from draining the battery.
            wakeLock.acquire(WAKE_LOCK_MS)
            hurry(now?.state == PlayState.BUFFERING)
            if (!noisyRegistered) {
                app.registerReceiver(noisy, IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY))
                noisyRegistered = true
            }
        } else {
            release(keepFocus = policy.resumeOnGain)
        }
    }

    /** Keeps Wi-Fi fast while a song is not there yet. */
    private fun hurry(on: Boolean) {
        if (on == wifiLock.isHeld) return
        if (on) wifiLock.acquire() else wifiLock.release()
    }

    /** Gives back everything, for when the service ends. */
    fun close() {
        playing = false
        release(keepFocus = false)
    }

    private fun release(keepFocus: Boolean) {
        if (wakeLock.isHeld) wakeLock.release()
        if (wifiLock.isHeld) wifiLock.release()
        if (noisyRegistered) {
            app.unregisterReceiver(noisy)
            noisyRegistered = false
        }
        // After a short interruption the focus is kept, or Android would never tell us it came back.
        if (!keepFocus) abandonFocus()
    }

    private fun requestFocus(): Boolean {
        val request = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
            .setAudioAttributes(
                AudioAttributes.Builder()
                    .setUsage(AudioAttributes.USAGE_MEDIA)
                    .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
                    .build(),
            )
            .setOnAudioFocusChangeListener(onFocusChange, Handler(Looper.getMainLooper()))
            .build()
        val result = audio.requestAudioFocus(request)
        if (result == AudioManager.AUDIOFOCUS_REQUEST_GRANTED) {
            focus = request
            return true
        }
        return false
    }

    private fun abandonFocus() {
        focus?.let { audio.abandonAudioFocusRequest(it) }
        focus = null
    }

    private companion object {
        const val TAG = "MystifyGuards"
        const val WAKE_LOCK_MS = 24L * 60 * 60 * 1000
    }
}
