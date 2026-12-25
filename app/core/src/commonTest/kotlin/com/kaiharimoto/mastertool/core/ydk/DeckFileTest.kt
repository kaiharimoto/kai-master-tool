package com.kaiharimoto.mastertool.core.ydk

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

/** A deck file's bytes read as words (B873), and one with no deck in it refused (B870). */
class DeckFileTest {
    private val deck = "#created by R\u00E9n\u00E9 \u6C7A\u95D8 \uD83C\uDCCF\n#main\n900000001\r\n900000002\n#extra\n!side\n900000003\n"

    private fun utf16(text: String, big: Boolean) = ByteArray(text.length * 2) { i ->
        val unit = text[i / 2].code
        (if ((i % 2 == 0) == big) unit shr 8 else unit).toByte()
    }

    private val little = byteArrayOf(0xFF.toByte(), 0xFE.toByte())
    private val big = byteArrayOf(0xFE.toByte(), 0xFF.toByte())

    @Test
    fun utf8IsReadAsItWas() {
        assertEquals(deck, DeckFile.text(deck.encodeToByteArray()))
        assertEquals("", DeckFile.text(ByteArray(0)))
        // A letter of an old encoding costs its own line at the most, never the deck.
        val old = "#created by Ren".encodeToByteArray() + 0xE9.toByte() + "\n#main\n900000001\n".encodeToByteArray()
        assertEquals(1, YdkCodec.parse(DeckFile.text(old)).document.deck.totalCards)
    }

    @Test
    fun utf16IsReadByItsMarkAndByItsZeros() {
        assertEquals(deck, DeckFile.text(little + utf16(deck, big = false)))
        assertEquals(deck, DeckFile.text(big + utf16(deck, big = true)))
        assertEquals(deck, DeckFile.text(utf16(deck, big = false)))
        assertEquals(deck, DeckFile.text(utf16(deck, big = true)))
        assertEquals(3, YdkCodec.parse(DeckFile.text(little + utf16(deck, big = false))).document.deck.totalCards)
        // A zero here and there is no UTF-16, half a pair is no letter, and a last odd byte is nothing.
        assertEquals("#main\u0000\n1\n", DeckFile.text("#main\u0000\n1\n".encodeToByteArray()))
        assertEquals("1\uFFFD2\uFFFD", DeckFile.text(little + utf16("1\uD83C2\uDCCF", big = false) + 0x31))
    }

    @Test
    fun aFileWithNoDeckInItIsRefusedAndSaysWhy() {
        fun refusal(text: String) = DeckFile.refusal("page.ydk", YdkCodec.parse(text))
        assertEquals("\u201Cpage.ydk\u201D holds no cards. Your deck is as it was.", refusal(""))
        assertEquals("\u201Cpage.ydk\u201D holds no cards. Your deck is as it was.", refusal("#main\n#extra\n!side\n"))
        assertEquals("\u201Cpage.ydk\u201D holds no cards: its one line could not be read. Your deck is as it was.", refusal("ydke://!!!"))
        assertEquals("\u201Cpage.ydk\u201D holds no cards: 2 lines in it could not be read. Your deck is as it was.", refusal("<!DOCTYPE html>\n<html>\n"))
        assertNull(refusal("!side\n900000001\n"))
        assertNull(refusal("#main\n#ydkx-extended\n{\"notes\":\"later\"}"))
    }
}
