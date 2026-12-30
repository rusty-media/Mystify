package io.github.thanhngochoang.mystify

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ReaderNodesTest {
    @Test
    fun `arrays from Rust become elements`() {
        val nodes = readerNodes(
            longArrayOf(-5, 9, 0, -5),
            intArrayOf(0, 10, 100, 60, 0, 60, 100, 110),
            intArrayOf(ReaderNode.SWITCH or 0x10, ReaderNode.SLIDER or 0x40),
            floatArrayOf(0f, 0f, 0f, 12f, 0f, 250f),
            "Đường về nhà\u0000".toByteArray(),
        )
        assertEquals(listOf("Đường về nhà", ""), nodes.map { it.text })
        assertTrue(nodes[0].isOn && nodes[0].kind == ReaderNode.SWITCH && nodes[0].key == -5L)
        assertTrue(nodes[1].isDisabled && !nodes[1].isOn && nodes[1].max == 250f)
        assertEquals(listOf(0L, -5L), nodes.map { it.page })
        assertTrue(nodes[0].contains(50f, 59f))
        assertFalse(nodes[0].contains(50f, 60f))
    }

    @Test
    fun `nothing on the screen is no element`() {
        assertTrue(readerNodes(LongArray(0), IntArray(0), IntArray(0), FloatArray(0), ByteArray(0)).isEmpty())
    }

    @Test
    fun `an element keeps its number`() {
        val numbers = ReaderNumbers()
        val first = numbers.of(1L shl 40)
        assertNotEquals(first, numbers.of(2))
        for (i in 10L..3000L) numbers.of(i)
        numbers.keep(setOf(1L shl 40))
        assertEquals(first, numbers.of(1L shl 40))
    }
}
