package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.usage.Dollars
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.case
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.words
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonPrimitive

/*
 * `typed-dollars`: a sum of money as a person types it (`Dollars`, B1195): what each of a field's lines comes to in cents, what is
 * said of it, and every short line of a few characters, so that no two marks beside each other are left out.
 */
internal object ParityDollars {
    fun lane(): ParityLane = ParityLane("typed-dollars", "com.kaiharimoto.mastertool.core.ai.usage.Dollars", cases())

    private val lines = listOf(
        "", " ", "\u00a0", "2", "2.5", "2.50", "2,50", "2,5", "0,5", ",5", ".5", ".50", "2.", "2,", ".", ",", "$", " $ ", "$2,50", " $ 2.50 ", "$\$2", "2$",
        "1,000", "1.000", "1 000", "1'000", "1\u2019000", "1\u00a0000", "1\u2009000", "1\u202f000", "1_000", "1,250.50", "1.250,50", "1 250,50", "1'250.5", "1,250.", "1.250,", "1 250.",
        "12,3456", "12.3456", "12,345", "123,456", "1234,567", "0,500", "0.500", "00,500", "1,2,50", "1,250,50", "1.250.50", "1,250.500", "1.250,500", "1,250 500", "1 250'500", "1,250,500.5", "1.250.500", "1.250.500,5", "1.250.500.5",
        "1 25", "12 34", "1, 250", "1 ,250", "1,,250", "1,250,,5", "-3", "+3", "2-50", "2;50", "2 50", "two", "2x", "NaN", "Infinity", "1e3", "\u0662", "\u0662,50", "\uff12",
        "0", "0.00", "00", "007", "007,50", "0,00", "500", "500.01", "9999999.99", "9,999,999.99", "10000000", "10,000,000", "999999999999", "9999999999999", "0000000000000002", "9".repeat(400), "1" + ",000".repeat(30),
        "a line of more than sixteen characters", "1234567890123456", "12345678901234567", "123456789012345,6",
    )

    /** What a field is typed with, a few at a time and in every order. */
    private const val KEYS = "105,. '$"

    private fun short(): List<String> {
        val one = KEYS.map(Char::toString)
        val two = one.flatMap { a -> one.map { a + it } }
        val ends = listOf("", "0", "00", "000", ",0", ".00", ",000", ".000", " 000")
        return one + two + two.flatMap { a -> one.map { a + it } } + two.flatMap { a -> ends.flatMap { b -> ends.map { a + b + it } } }
    }

    private fun answer(typed: String) = JsonArray(
        listOf(
            when (val r = Dollars.read(typed)) {
                Dollars.Read.Nothing -> JsonPrimitive("nothing")
                Dollars.Read.Unclear -> JsonPrimitive("unclear")
                is Dollars.Read.Sum -> JsonPrimitive(r.cents)
            },
            Dollars.understood(typed)?.let(::JsonPrimitive) ?: JsonNull,
            Dollars.refusal(typed)?.let(::JsonPrimitive) ?: JsonNull,
        ),
    )

    private fun cases(): List<ParityCase> {
        val sums = listOf(0L, 5L, 10L, 99L, 100L, 250L, 123_456L, Dollars.MOST)
        val dollars = listOf(0.0, 2.0, 2.5, 0.125, 0.135, 0.004, 0.005, 0.015, 499.999, 1e3, -4.0, 1e300, Double.NaN, Double.POSITIVE_INFINITY, Double.NEGATIVE_INFINITY)
        return listOf(
            case("constants", "constants", expect = JsonArray(listOf(JsonPrimitive(Dollars.ROOM), JsonPrimitive(Dollars.MOST), JsonPrimitive(Dollars.TOO_MUCH), JsonPrimitive(Dollars.UNCLEAR)))),
            case("typed", "typed", "cents" to JsonArray(sums.map(::JsonPrimitive)), expect = words(sums.map { Dollars.typed(it) })),
            case("a sum from elsewhere", "sum", "dollars" to words(dollars.map(Double::toString)), expect = words(dollars.map { Dollars.typed(it) })),
            case("kept", "kept", "texts" to words(lines), expect = words(lines.map(Dollars::kept))),
        ) + (lines + short()).distinct().chunked(60).mapIndexed { i, some ->
            case("lines ${i + 1}", "read", "texts" to words(some), expect = JsonArray(some.map(::answer)))
        }
    }
}
