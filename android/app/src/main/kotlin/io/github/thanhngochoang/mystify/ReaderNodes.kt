package io.github.thanhngochoang.mystify

/** One element of the Rust interface, as `rust_glass::reader` describes it. */
data class ReaderNode(
    val key: Long,
    /** The key of the page that it scrolls with, or 0. */
    val page: Long,
    val left: Int,
    val top: Int,
    val right: Int,
    val bottom: Int,
    private val look: Int,
    val text: String,
    val value: Float,
    val min: Float,
    val max: Float,
) {
    // The numbers are those of `look` in jni_boundary.rs.
    val kind get() = look and 0xf
    val isOn get() = look and (1 shl 4) != 0
    val isSelected get() = look and (1 shl 5) != 0
    val isDisabled get() = look and (1 shl 6) != 0
    val isNews get() = look and (1 shl 7) != 0

    fun contains(x: Float, y: Float) = x >= left && x < right && y >= top && y < bottom

    companion object {
        const val TEXT = 0
        const val HEADING = 1
        const val BUTTON = 2
        const val SWITCH = 3
        const val SLIDER = 4
        const val FIELD = 5
        const val PICTURE = 6
        const val PAGE = 7
    }
}

/** Puts the arrays that come from Rust together. [keys] has those of the pages after its own. The texts are one, with a zero between them. */
fun readerNodes(keys: LongArray, boxes: IntArray, looks: IntArray, numbers: FloatArray, texts: ByteArray): List<ReaderNode> {
    if (keys.isEmpty()) return emptyList()
    val n = looks.size
    val words = String(texts, Charsets.UTF_8).split('\u0000')
    require(keys.size == 2 * n && boxes.size == 4 * n && looks.size == n && numbers.size == 3 * n && words.size == n)
    return looks.indices.map { i ->
        ReaderNode(
            keys[i], keys[n + i],
            boxes[4 * i], boxes[4 * i + 1], boxes[4 * i + 2], boxes[4 * i + 3],
            looks[i], words[i],
            numbers[3 * i], numbers[3 * i + 1], numbers[3 * i + 2],
        )
    }
}

/** Android names elements with an `Int`, Rust with a `Long`. An element keeps its number while it is there. */
class ReaderNumbers {
    private val numbers = HashMap<Long, Int>()
    private var next = 0

    fun of(key: Long): Int = numbers.getOrPut(key) { next++ }

    /** Forgets elements that are gone, once there are many. */
    fun keep(keys: Set<Long>) {
        if (numbers.size > 4 * keys.size + 1000) numbers.keys.retainAll(keys)
    }
}
