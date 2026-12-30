package io.github.thanhngochoang.mystify

import android.os.Handler
import android.os.Looper
import java.util.concurrent.CopyOnWriteArraySet

/**
 * The last state Rust published, for the service. The Rust player is the owner: nothing here is
 * ever changed by a Kotlin command, only by Rust saying so.
 */
object PlayerModel {
    @Volatile
    var current: NowPlaying? = null
        private set

    private val listeners = CopyOnWriteArraySet<() -> Unit>()
    private val main = Handler(Looper.getMainLooper())

    /** Listeners run on the main thread. */
    fun addListener(listener: () -> Unit) {
        listeners.add(listener)
    }

    fun removeListener(listener: () -> Unit) {
        listeners.remove(listener)
    }

    /** Called from the Rust player's thread. */
    fun publish(now: NowPlaying?) {
        current = now
        main.post { listeners.forEach { it() } }
    }

    fun clear() = publish(null)
}
