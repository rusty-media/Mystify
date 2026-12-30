package io.github.thanhngochoang.mystify

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Handler
import android.os.Looper
import android.os.Process
import android.util.Log
import androidx.media3.common.util.UnstableApi
import androidx.media3.session.DefaultMediaNotificationProvider
import androidx.media3.session.MediaSession
import androidx.media3.session.MediaSessionService

/**
 * The media session: notification, lock screen, headset buttons and the foreground service that
 * keeps the process alive while music plays. The player behind it is Rust ([RustPlayer]).
 */
@UnstableApi
class PlaybackService : MediaSessionService() {
    private var session: MediaSession? = null
    private var player: RustPlayer? = null
    private var guards: PlaybackGuards? = null
    private var wasIdle = true

    private val onModel: () -> Unit = {
        val now = PlayerModel.current
        player?.refresh()
        guards?.update(now)
        if (now == null || now.isIdle) {
            if (!wasIdle) stopSelf() // nothing to show: give the service back until Rust plays again
            wasIdle = true
        } else {
            wasIdle = false
        }
    }

    override fun onCreate() {
        super.onCreate()
        running = true
        setMediaNotificationProvider(
            DefaultMediaNotificationProvider.Builder(this)
                .setChannelName(R.string.playback_channel)
                .build()
                .apply { setSmallIcon(R.drawable.ic_notification) },
        )
        val rustPlayer = RustPlayer(Looper.getMainLooper())
        player = rustPlayer
        guards = PlaybackGuards(this)
        val open = PendingIntent.getActivity(
            this, 0, Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val session = MediaSession.Builder(this, rustPlayer).setId("mystify").setSessionActivity(open).build()
        this.session = session
        setListener(object : Listener {
            // Android 12+ refuses a foreground service started from the background. That is not
            // fatal: the music goes on, only the promotion and the notification are missing.
            override fun onForegroundServiceStartNotAllowedException() {
                Log.w(TAG, "foreground service not allowed from the background; playing without a notification")
            }
        })
        // Media3 adds a session by itself only when a controller asks for it. Nobody does here, and
        // without this there is no notification and no foreground service: Android would end the app.
        addSession(session)
        PlayerModel.addListener(onModel)
        onModel()
    }

    override fun onGetSession(controllerInfo: MediaSession.ControllerInfo): MediaSession? = session

    // A killed service must not come back by itself: with no Rust player behind it, it would be empty.
    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        super.onStartCommand(intent, flags, startId)
        return START_NOT_STICKY
    }

    /**
     * Swiping the app away from the recent apps stops the music, the service and the process. The
     * end of the activity does that, so this is for a service without one. With one it may be old
     * news: what Android could not deliver before the process ended comes with the next start.
     */
    override fun onTaskRemoved(rootIntent: Intent?) {
        if (MainActivity.alive) return
        Log.i(TAG, "task removed: stop")
        stopEverything()
    }

    override fun onDestroy() {
        running = false
        PlayerModel.removeListener(onModel)
        guards?.close()
        session?.release()
        player?.release()
        session = null
        player = null
        super.onDestroy()
    }

    private fun stopEverything() {
        Native.stop()
        PlayerModel.clear()
        stopSelf()
        // Rust gets a moment to save, then the process goes: winit cannot start its loop twice, so
        // the next launch must be a new process. See MainActivity.onDestroy.
        Handler(Looper.getMainLooper()).postDelayed({ Process.killProcess(Process.myPid()) }, SAVE_TIME_MS)
    }

    companion object {
        private const val TAG = "MystifyService"
        const val SAVE_TIME_MS = 500L

        @Volatile
        var running = false
            private set

        /**
         * Starts the service the first time Rust has something to play. Allowed while the app is
         * visible, which is when a person starts music; later changes find it running. From the
         * background Android may refuse, and that is only logged.
         */
        fun ensureStarted(context: Context) {
            if (running) return
            try {
                context.startService(Intent(context, PlaybackService::class.java))
            } catch (e: IllegalStateException) {
                Log.w(TAG, "cannot start the service from the background: ${e.message}")
            } catch (e: SecurityException) {
                Log.w(TAG, "not allowed to start the service: ${e.message}")
            }
        }
    }
}
