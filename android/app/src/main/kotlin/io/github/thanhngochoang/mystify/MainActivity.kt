package io.github.thanhngochoang.mystify

import android.Manifest
import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Intent
import android.content.pm.PackageManager
import android.content.res.Configuration
import android.graphics.Color
import android.media.AudioManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.Process
import android.util.Log
import android.view.KeyEvent
import android.view.Surface
import android.view.SurfaceHolder
import androidx.activity.OnBackPressedCallback
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.annotation.Keep
import androidx.core.content.ContextCompat
import androidx.media3.common.util.UnstableApi
import com.google.androidgamesdk.GameActivity
import java.io.File

/**
 * Hosts the Rust interface: the native library draws into this activity's surface.
 *
 * **One activity per process.** winit can make its event loop once per process, and `android_main`
 * ends when the activity is destroyed. So the process lives exactly as long as the activity:
 *  - Turning the phone, resizing, a keyboard, dark mode and the like are listed in `configChanges`
 *    in the manifest, so the activity is not destroyed for them.
 *  - The back gesture does not finish the activity: Rust is told ([Native.back]) and at the first
 *    page asks for [moveToBack], so music goes on in the background.
 *  - When Android destroys the activity anyway (memory), [onDestroy] stops the music and ends the
 *    process. The next start is a clean one, and the app restores itself from its own files.
 *
 * The functions under "Called from Rust" are called by name from `jni_boundary.rs`. Keep both in step.
 */
@Keep
@UnstableApi
class MainActivity : GameActivity() {
    private val askForNotifications = registerForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        Log.i(TAG, "notification permission: $granted")
    }

    private val vault by lazy { KeyVault(File(filesDir, "keyvault/login.sealed"), KeystoreWrapper()) }
    private val main = Handler(Looper.getMainLooper())
    private var reader: ScreenReader? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        // The interface is dark whatever the phone is set to, so the icons of the bars are light.
        val bars = SystemBarStyle.dark(Color.TRANSPARENT)
        enableEdgeToEdge(bars, bars)
        super.onCreate(null) // nothing to restore: Rust keeps its own state
        if (created) {
            // Only if a new launch beat the end of the old process. There is no second event loop.
            Log.w(TAG, "second activity in one process: ending it")
            finish()
            main.postDelayed({ Process.killProcess(Process.myPid()) }, PlaybackService.SAVE_TIME_MS)
            return
        }
        created = true
        alive = true
        Native.textSize(resources.configuration.fontScale)
        reader = ScreenReader(mSurfaceView)

        onBackPressedDispatcher.addCallback(
            this,
            object : OnBackPressedCallback(true) {
                override fun handleOnBackPressed() = Native.back()
            },
        )
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        ) {
            askForNotifications.launch(Manifest.permission.POST_NOTIFICATIONS)
        }
    }

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
        super.surfaceChanged(holder, format, width, height)
        askForSpeed(holder.surface)
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        // The battery saver may have been switched in the meantime.
        if (hasFocus) mSurfaceView?.holder?.surface?.let(::askForSpeed)
    }

    /** Android cannot tell how fast Rust draws, and may leave the display at 60 Hz. */
    private fun askForSpeed(surface: Surface) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R || !surface.isValid) return
        val now = display?.mode ?: return
        val best = display?.supportedModes.orEmpty()
            .filter { it.physicalWidth == now.physicalWidth && it.physicalHeight == now.physicalHeight }
            .maxOfOrNull { it.refreshRate } ?: return
        surface.setFrameRate(best, Surface.FRAME_RATE_COMPATIBILITY_DEFAULT)
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        Native.textSize(newConfig.fontScale)
    }

    override fun onDestroy() {
        Log.i(TAG, "activity destroyed: stop and end the process")
        alive = false
        Native.stop()
        PlayerModel.clear()
        // Before the process ends, or Android starts the service again by itself.
        stopService(Intent(this, PlaybackService::class.java))
        // GameActivity waits in super.onDestroy for android_main to return, and winit never tells
        // the event loop to. So this thread would stand still, and another one has to end the
        // process. Rust gets a moment to save before that.
        Thread {
            Thread.sleep(PlaybackService.SAVE_TIME_MS)
            Process.killProcess(Process.myPid())
        }.start()
        super.onDestroy()
    }

    /**
     * Headset buttons go to the window in front first, and the event loop in Rust says that it took
     * every key but volume. So they are handed to the system, which gives them to the playing app.
     */
    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        if (!isMediaButton(event.keyCode)) return super.dispatchKeyEvent(event)
        getSystemService(AudioManager::class.java).dispatchMediaKeyEvent(event)
        return true
    }

    // ---- Called from Rust (any thread) ----

    fun publishNowPlaying(
        title: String,
        artist: String,
        album: String,
        coverPath: String?,
        coverBytes: ByteArray?,
        durationMs: Long,
        positionMs: Long,
        state: Int,
        canNext: Boolean,
        canPrevious: Boolean,
    ) {
        val now = NowPlaying(title, artist, album, coverPath, coverBytes, durationMs, positionMs, state, canNext, canPrevious)
        PlayerModel.publish(if (now.isIdle) null else now)
        if (!now.isIdle) PlaybackService.ensureStarted(applicationContext)
    }

    /** The saved key, or an empty array when there is none. Throws when it exists but cannot be opened. */
    fun loadKey(): ByteArray {
        try {
            return vault.load() ?: ByteArray(0)
        } catch (e: KeyUnavailableException) {
            Log.e(TAG, "login key: ${e.message}", e)
            throw e
        }
    }

    /** Saves a first key. Throws when one exists, so the old one is never lost by accident. */
    fun saveKey(key: ByteArray) = vault.save(key)

    /** Only https links are opened. Returns whether an app took it. */
    fun openLink(url: String): Boolean {
        val uri = Uri.parse(url)
        if (uri.scheme != "https" || uri.host.isNullOrEmpty()) return false
        val intent = Intent(Intent.ACTION_VIEW, uri)
            .addCategory(Intent.CATEGORY_BROWSABLE)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        return try {
            applicationContext.startActivity(intent)
            true
        } catch (e: ActivityNotFoundException) {
            false
        }
    }

    fun copyText(text: String) {
        main.post {
            getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("Mystify", text))
        }
    }

    fun moveToBack() {
        main.post { moveTaskToBack(true) }
    }

    /** Everything on the screen that can be reached, for TalkBack. See `rust_glass::reader`. */
    fun showToReader(keys: LongArray, boxes: IntArray, looks: IntArray, numbers: FloatArray, texts: ByteArray) {
        val nodes = readerNodes(keys, boxes, looks, numbers, texts)
        main.post { reader?.show(nodes) }
    }

    companion object {
        private const val TAG = "MystifyActivity"

        /** Set once per process. See the class comment. */
        private var created = false

        /** Whether there is an activity now. Main thread only. */
        var alive = false
            private set
    }
}
