package io.github.thanhngochoang.mystify

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Rect
import android.os.Bundle
import android.view.View
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityManager
import androidx.core.view.ViewCompat
import androidx.core.view.accessibility.AccessibilityNodeInfoCompat
import androidx.core.view.accessibility.AccessibilityNodeInfoCompat.AccessibilityActionCompat
import androidx.customview.widget.ExploreByTouchHelper

/**
 * Makes the interface that Rust draws into [surface] known to TalkBack and the like.
 *
 * Rust sends a list of what can be reached after each frame that changed it, but only while an
 * accessibility service is on. Main thread only.
 */
@SuppressLint("ClickableViewAccessibility")
class ScreenReader(private val surface: View) : ExploreByTouchHelper(surface) {
    private val manager = surface.context.getSystemService(Context.ACCESSIBILITY_SERVICE) as AccessibilityManager
    private val numbers = ReaderNumbers()
    private var nodes: Map<Int, ReaderNode> = emptyMap()
    /** The page that was asked to scroll and has not moved yet. */
    private var scrolled: Int? = null

    init {
        ViewCompat.setAccessibilityDelegate(surface, this)
        surface.importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_YES
        // Where the finger is while TalkBack explores the screen.
        surface.setOnHoverListener { _, event -> dispatchHoverEvent(event) }
        manager.addAccessibilityStateChangeListener { on -> Native.screenReader(on) }
        Native.screenReader(manager.isEnabled)
    }

    fun show(list: List<ReaderNode>) {
        val old = nodes
        // In the order of the list, which is the one to read in.
        nodes = list.associateByTo(LinkedHashMap()) { numbers.of(it.key) }
        numbers.keep(list.mapTo(HashSet()) { it.key })
        if (nodes == old) return
        for ((id, node) in nodes) {
            if (node.isNews && id !in old) @Suppress("DEPRECATION") surface.announceForAccessibility(node.text)
        }
        if (nodes.keys == old.keys) {
            // The same elements: only what is different is news, or the time of a song would make
            // the whole screen new each second.
            for ((id, node) in nodes) if (old[id] != node) invalidateVirtualView(id)
        } else {
            invalidateRoot()
        }
        // TalkBack waits for this before it goes on to the next element.
        scrolled?.let { page ->
            scrolled = null
            if (page in nodes) sendEventForVirtualView(page, AccessibilityEvent.TYPE_VIEW_SCROLLED)
        }
    }

    override fun getVirtualViewAt(x: Float, y: Float): Int {
        var found = HOST_ID
        var size = Long.MAX_VALUE
        // The last ones are in front. Of those behind each other the smaller one is meant.
        for ((id, n) in nodes) {
            val area = (n.right - n.left).toLong() * (n.bottom - n.top)
            if (n.kind != ReaderNode.PAGE && n.contains(x, y) && area <= size) {
                found = id
                size = area
            }
        }
        return found
    }

    override fun getVisibleVirtualViews(ids: MutableList<Int>) {
        // The others are children of their page.
        for ((id, n) in nodes) if (n.page == 0L) ids.add(id)
    }

    @Suppress("DEPRECATION") // setBoundsInParent is what ExploreByTouchHelper asks for
    override fun onPopulateNodeForVirtualView(id: Int, info: AccessibilityNodeInfoCompat) {
        val n = nodes[id]
        if (n == null) {
            // Gone since Android asked. The helper demands a text and a size all the same.
            info.contentDescription = ""
            info.setBoundsInParent(Rect(0, 0, 1, 1))
            return
        }
        val page = if (n.page == 0L) null else nodes[numbers.of(n.page)]
        if (page != null) info.setParent(surface, numbers.of(n.page))
        val (x, y) = if (page == null) 0 to 0 else page.left to page.top
        info.setBoundsInParent(Rect(n.left - x, n.top - y, n.right - x, n.bottom - y))
        info.contentDescription = n.text
        info.isEnabled = !n.isDisabled
        info.isSelected = n.isSelected
        when (n.kind) {
            ReaderNode.TEXT -> info.className = "android.widget.TextView"
            ReaderNode.HEADING -> {
                info.className = "android.widget.TextView"
                info.isHeading = true
            }
            ReaderNode.PICTURE -> info.className = "android.widget.ImageView"
            ReaderNode.SWITCH -> {
                info.className = "android.widget.Switch"
                info.isCheckable = true
                info.isChecked = n.isOn
            }
            ReaderNode.SLIDER -> {
                info.className = "android.widget.SeekBar"
                info.setRangeInfo(
                    AccessibilityNodeInfoCompat.RangeInfoCompat.obtain(
                        AccessibilityNodeInfoCompat.RangeInfoCompat.RANGE_TYPE_FLOAT, n.min, n.max, n.value,
                    ),
                )
                info.addAction(AccessibilityActionCompat.ACTION_SCROLL_FORWARD)
                info.addAction(AccessibilityActionCompat.ACTION_SCROLL_BACKWARD)
            }
            ReaderNode.PAGE -> {
                // TalkBack scrolls by itself at the end of what is in sight, if it can go on.
                info.className = "android.widget.ScrollView"
                info.isFocusable = false
                info.isScrollable = true
                for ((child, c) in nodes) if (c.page == n.key) info.addChild(surface, child)
                if (n.value < n.max - 1) info.addAction(AccessibilityActionCompat.ACTION_SCROLL_FORWARD)
                if (n.value > 1) info.addAction(AccessibilityActionCompat.ACTION_SCROLL_BACKWARD)
            }
            ReaderNode.FIELD -> {
                info.className = "android.widget.EditText"
                info.isEditable = true
            }
            else -> info.className = "android.widget.Button"
        }
        if (n.kind in PRESSED && !n.isDisabled) {
            info.isClickable = true
            info.addAction(AccessibilityActionCompat.ACTION_CLICK)
        }
    }

    override fun onPerformActionForVirtualView(id: Int, action: Int, args: Bundle?): Boolean {
        val n = nodes[id] ?: return false
        if (n.kind == ReaderNode.PAGE) {
            val on = action == AccessibilityNodeInfoCompat.ACTION_SCROLL_FORWARD
            if (!on && action != AccessibilityNodeInfoCompat.ACTION_SCROLL_BACKWARD) return false
            if (if (on) n.value >= n.max - 1 else n.value <= 1) return false
            scrolled = id
            Native.readerScroll(n.key, on)
            return true
        }
        // The same numbers are in jni_boundary.rs.
        val what = when (action) {
            AccessibilityNodeInfoCompat.ACTION_CLICK -> if (n.kind == ReaderNode.FIELD) 1 else 0
            AccessibilityNodeInfoCompat.ACTION_SCROLL_FORWARD -> 2
            AccessibilityNodeInfoCompat.ACTION_SCROLL_BACKWARD -> 3
            else -> return false
        }
        Native.readerAct(n.key, what)
        return true
    }

    private companion object {
        val PRESSED = setOf(ReaderNode.BUTTON, ReaderNode.SWITCH, ReaderNode.FIELD)
    }
}
