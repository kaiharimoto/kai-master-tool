package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.data.CardRepository
import com.kaiharimoto.mastertool.core.data.PoolFreshness
import com.kaiharimoto.mastertool.core.data.PoolProgress
import com.kaiharimoto.mastertool.core.data.PoolRecord
import com.kaiharimoto.mastertool.core.data.PoolVersion
import com.kaiharimoto.mastertool.core.data.Sizes
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlin.math.sign

/**
 * The card pool's own arithmetic (R3, `core/data/PoolSync.kt`): whether a pool is current, how far an update has got
 * and the sizes it says. The preview fetches its own pool (`docs/rust/R3.md`, "The card pool") and decides when, and
 * how it reports it, by these.
 *
 * Versions are dotted parts compared as numbers or as text; timestamps are found anywhere in the text and read as UTC
 * with no check of the month or day; the progress's fractions are Floats, given as their bits; sizes are Longs, at
 * their ends too, where Kotlin's arithmetic wraps.
 */
internal object ParityPool {
    fun lanes(): List<ParityLane> = listOf(poolSync())

    private fun floatBits(f: Float): String = java.lang.Integer.toHexString(f.toRawBits()).padStart(8, '0')

    private fun nullable(text: String?) = text?.let { JsonPrimitive(it) } ?: JsonNull

    private fun nullable(n: Long?) = n?.let { JsonPrimitive(it) } ?: JsonNull

    private fun poolSync(): ParityLane {
        val random = SplitMix(0x9001)
        val versions = listOf(
            "147.20" to "147.20", "147.9" to "147.20", "147.20" to "147.9", "148" to "147.99", "147.20" to "147.20.0",
            "147.20.1" to "147.20", " 147.20 " to "147.20", "147.20" to "\t147.20\n", "147. 20" to "147.20",
            "147..20" to "147.0.20", "" to "", "" to "0", "0" to "", "." to "", "a" to "b", "b" to "a", "1.x" to "1.y",
            "1.10" to "1.9", "1.010" to "1.10", "+1" to "1", "-1" to "0", "-1" to "-2", "1.-1" to "1.0",
            "99999999999999999999" to "1", "9223372036854775807" to "9223372036854775808", "1.a" to "1.10",
            "1.a" to "1.B", "\u0661\u0664\u0667.20" to "147.20", "147.\u0662\u0660" to "147.20", "\u00e9" to "e",
            "\ue000" to "\ud83d\ude00", "147.20a" to "147.20", "147.2" to "147.20", "1.0.0" to "1", "0.0" to "",
            "\u00a0147" to "147", "\u2003147.20" to "147.20",
        ) + List(12) { "${random.below(300)}.${random.below(40)}" to "${random.below(300)}.${random.below(40)}" }
        val stamps = listOf(
            "2026-09-28 00:05:08", "2026-09-28T00:05:08", "2026-09-28 00:05", "2026-09-28 00:05:8", "2026-09-28 00:05:",
            "  2026-09-28 00:05:08  ", "updated 2026-09-28 00:05:08 UTC", "2026-09-28  00:05:08", "2026-9-28 00:05:08",
            "1970-01-01 00:00:00", "1969-12-31 23:59:59", "0000-01-01 00:00:00", "0000-03-01 00:00:00", "9999-12-31 23:59:59",
            "2026-02-29 12:00:00", "2024-02-29 12:00:00", "2026-13-45 99:99:99", "2026-00-00 00:00:00", "2026-01-01 24:00",
            "", " ", "not a date", "2026-09-28", "2026-09-28 0:05:08", "x2026-09-28 00:05:08y", "12026-09-28 00:05:08",
            "2026-09-28 00:05:08:09", "2026-09-28t00:05:08", "\u0662\u0660\u0662\u0666-09-28 00:05:08", "2026-09-28 00:05:08.123",
            "1600-02-28 00:00:00", "1600-03-01 00:00:00", "1900-03-01 00:00:00", "2000-03-01 00:00:00", "2100-03-01 00:00:00",
            "aa 2026-09-28 00:05 bb 2027-01-01 00:00:00", "2026-09-28\u00a000:05:08", "\u20032026-09-28 00:05:08",
        ) + List(12) {
            val pad = { n: Int, width: Int -> n.toString().padStart(width, '0') }
            pad(random.below(10_000), 4) + "-" + pad(random.below(100), 2) + "-" + pad(random.below(100), 2) + " " +
                pad(random.below(100), 2) + ":" + pad(random.below(100), 2) + ":" + pad(random.below(100), 2)
        }
        val changed = PoolFreshness.parseUtc("2026-09-28 00:05:08")!!
        val day = 24L * 60 * 60 * 1000
        val syncs = listOf(null, Long.MIN_VALUE, 0L, changed, changed + day - 1, changed + day, changed + day + 1, Long.MAX_VALUE)
        val currents = buildList {
            for (local in listOf(null, "147.20", "147.19", "147.21", "148", "")) {
                for (synced in syncs) {
                    for (updated in listOf("2026-09-28 00:05:08", "not a date", "")) add(Triple(local, synced, updated))
                }
            }
        }
        val longs = listOf(
            Long.MIN_VALUE, Long.MIN_VALUE + 1, -1_000_000_000L, -100_000L, -1L, 0L, 1L, 12L, 123L, 999L, 1_000L, 1_234L,
            12_345L, 99_999L, 100_000L, 123_456L, 999_999L, 1_000_000L, 9_999_999L, 9_999_999L + 1, 99_999_999L, 21_000_000L,
            1L shl 20, (1L shl 30) - 1, 1L shl 30, (1L shl 30) + (1L shl 29), 10L shl 30, Long.MAX_VALUE / 10,
            Long.MAX_VALUE / 10 + 1, Long.MAX_VALUE - 1, Long.MAX_VALUE,
        ) + List(12) { random.next() } + List(12) { random.next() ushr random.between(1, 62) }
        val downloads = listOf(
            0L to 0L, 0L to 21_000_000L, 1L to 21_000_000L, 10_500_000L to 21_000_000L, 20_370_000L to 21_000_000L,
            20_370_001L to 21_000_000L, 21_000_000L to 21_000_000L, 42_000_000L to 21_000_000L, -5L to 21_000_000L,
            5L to -1L, 5L to 0L, Long.MAX_VALUE to 1L, 1L to Long.MAX_VALUE, Long.MIN_VALUE to 3L, 16_777_217L to 16_777_219L,
            // Below the cap, where dividing the Floats and dividing the Longs as Doubles round apart.
            16_777_217L to 33_554_435L, 33_554_435L to 67_108_867L,
        ) + List(12) { random.next() ushr random.between(30, 62) to (random.next() ushr random.between(30, 62)) }
        val savings = listOf(
            0 to 0, 0 to 14_590, 500 to 14_590, 14_590 to 14_590, 20_000 to 14_590, -1 to 14_590, 3 to -1, Int.MAX_VALUE to 1,
            1 to Int.MAX_VALUE, Int.MIN_VALUE to 7, 16_777_217 to 16_777_219, 16_777_217 to 33_554_435,
        ) + List(12) { random.below(20_000) to random.below(20_000) }
        val expecteds = listOf(
            null to 0, null to 1, null to 14_590, null to -3, null to Int.MAX_VALUE, 0L to 0, 0L to 14_590, -1L to 14_590,
            1L to 0, 20_900_000L to 14_590, Long.MAX_VALUE to 0, Long.MIN_VALUE to 10,
        )
        return ParityLane(
            "pool-sync",
            "com.kaiharimoto.mastertool.core.data.PoolSync: PoolFreshness (isCurrent, compare, parseUtc), PoolProgress " +
                "(fraction, words, expected and its constants), Sizes (grouped, megabytes, disk), PoolRecord.KEY, " +
                "CardRepository.DEFAULT_MAX_AGE_MS",
            buildList {
                add(ParityCase("constants", buildJsonObject { put("op", "constants") }, buildJsonObject {
                    put("key", PoolRecord.KEY); put("bytesPerCard", PoolProgress.BYTES_PER_CARD)
                    put("firstGuess", PoolProgress.FIRST_GUESS); put("maxAgeMs", CardRepository.DEFAULT_MAX_AGE_MS)
                }))
                versions.forEachIndexed { i, (a, b) ->
                    add(ParityCase("compare $i", buildJsonObject { put("op", "compare"); put("a", a); put("b", b) },
                        buildJsonObject { put("sign", PoolFreshness.compare(a, b).sign) }))
                }
                stamps.forEachIndexed { i, text ->
                    add(ParityCase("parseUtc $i", buildJsonObject { put("op", "parseUtc"); put("text", text) },
                        buildJsonObject { put("at", nullable(PoolFreshness.parseUtc(text))) }))
                }
                currents.forEachIndexed { i, (local, synced, updated) ->
                    val input = buildJsonObject {
                        put("op", "isCurrent"); put("local", nullable(local)); put("syncedAt", nullable(synced))
                        put("database", "147.20"); put("updated", updated)
                    }
                    val current = PoolFreshness.isCurrent(local, synced, PoolVersion("147.20", updated))
                    add(ParityCase("isCurrent $i", input, buildJsonObject { put("current", current) }))
                }
                val steps: List<Pair<String, PoolProgress>> = listOf("asking" to PoolProgress.Asking, "reading" to PoolProgress.Reading) +
                    downloads.map { (bytes, expected) -> "downloading" to PoolProgress.Downloading(bytes, expected) } +
                    savings.map { (done, total) -> "saving" to PoolProgress.Saving(done, total) }
                steps.forEachIndexed { i, (kind, step) ->
                    val input = buildJsonObject {
                        put("op", "progress"); put("kind", kind)
                        when (step) {
                            is PoolProgress.Downloading -> { put("bytes", step.bytes); put("expected", step.expected) }
                            is PoolProgress.Saving -> { put("done", step.done); put("total", step.total) }
                            else -> {}
                        }
                    }
                    add(ParityCase("progress $i", input, buildJsonObject { put("fraction", floatBits(step.fraction)); put("words", step.words) }))
                }
                expecteds.forEachIndexed { i, (bytes, cards) ->
                    val record = bytes?.let { PoolRecord(version = "made-up", bytes = it, misc = true) }
                    add(ParityCase("expected $i", buildJsonObject { put("op", "expected"); put("bytes", nullable(bytes)); put("cards", cards) },
                        buildJsonObject { put("expected", PoolProgress.expected(record, cards)) }))
                }
                longs.forEachIndexed { i, n ->
                    add(ParityCase("sizes $i", buildJsonObject { put("op", "sizes"); put("n", n) }, buildJsonObject {
                        put("grouped", Sizes.grouped(n)); put("megabytes", Sizes.megabytes(n)); put("disk", Sizes.disk(n))
                    }))
                }
            },
        )
    }
}
