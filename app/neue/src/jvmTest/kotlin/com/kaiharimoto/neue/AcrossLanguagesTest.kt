package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.web.DeckWeb
import com.kaiharimoto.mastertool.core.web.WebCodec
import com.kaiharimoto.mastertool.core.web.WebEntry
import com.kaiharimoto.mastertool.core.web.WebLibrary
import com.kaiharimoto.mastertool.core.ydk.YdkCodec
import com.kaiharimoto.neue.platform.EnglishFormats
import com.kaiharimoto.neue.platform.Platform
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.io.File
import java.util.Locale
import java.util.TimeZone
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull

/**
 * A deck's file, a web's and a backup made on a machine in one language and taken on one in another, whose numbers have a comma,
 * whose dates stand the other way round, or whose figures are others.
 */
class AcrossLanguagesTest {
    private val was = listOf(Locale.Category.DISPLAY, Locale.Category.FORMAT).associateWith(Locale::getDefault)
    private val zone = TimeZone.getDefault()

    @AfterTest
    fun back() {
        was.forEach(Locale::setDefault)
        TimeZone.setDefault(zone)
    }

    /** This machine is one in [language] at [place] now, and the app starts on it. */
    private fun on(language: String, place: String) {
        Locale.setDefault(Locale.forLanguageTag(language))
        TimeZone.setDefault(TimeZone.getTimeZone(place))
        EnglishFormats.keep()
    }

    private val machines = listOf("en-US" to "America/New_York", "de-DE" to "Europe/Berlin", "ar-EG" to "Africa/Cairo", "tr-TR" to "Europe/Istanbul", "th-TH-u-ca-buddhist" to "Asia/Bangkok")

    private val payload = buildJsonObject {
        put("aFutureKey", buildJsonObject { put("n", 1234.5) })
        put("words", JsonPrimitive("IĞDIR ığdır"))
    }

    @Test
    fun filesAndBackupsGoFromOneToTheOther() = runBlocking {
        if ("/build/test-home/" !in Platform.dataDir.invariantSeparatorsPath) return@runBlocking
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        suspend fun until(so: suspend () -> Boolean) = withTimeout(30_000) { while (!so()) delay(20) }
        val deck = Deck(listOf(900000001, 900000002).map(::CardId), listOf(900000003).map(::CardId), listOf(900000004).map(::CardId))
        val web = DeckWeb("across", "Işık İnci", "Notes", listOf(WebEntry("across-deck", mine = true, share = 25)))
        val made = mutableListOf<File>()
        val files = mutableSetOf<List<String>>()
        try {
            for ((i, from) in machines.withIndex()) {
                on(from.first, from.second)
                val h = TestHolders.make(scope)
                h.deps.deckRepository.save("across-deck", "Işık İnci", deck, payload, notes = "1,5")
                h.webs.restore(WebLibrary(listOf(web)))
                h.neue.update { it.copy(scale = 1.15f, foil = "across") }
                val kept = assertNotNull(h.deps.deckRepository.byId("across-deck"))
                files += listOf(YdkCodec.write(kept.toDocument()), h.webs.fileText(web))
                val before = h.backups.list().map { it.file }.toSet()
                h.backups.backUpNow()
                until { h.backups.working == null && h.backups.list().any { it.file !in before } }
                val backup = h.backups.list().single { it.file !in before }
                made += backup.file

                // Taken where the next one is.
                val to = machines[(i + 1) % machines.size]
                on(to.first, to.second)
                val how = "${from.first} to ${to.first}"
                val there = TestHolders.make(scope)
                there.backups.restore(there.backups.list().single { it.file == backup.file })
                until { there.neue.note?.message.orEmpty().startsWith("Restored ") }
                val came = assertNotNull(there.deps.deckRepository.byId("across-deck"), how)
                assertEquals(listOf("Işık İnci", deck, payload, "1,5"), listOf(came.entry.name, came.entry.deck, came.extended, came.entry.notes), how)
                assertEquals(listOf(web), there.webs.library.webs, how)
                assertEquals(1.15f to "across", there.neue.prefs.scale to there.neue.prefs.foil, how)
                made += there.backups.list().map { it.file }.filter { it !in before && it !in made }
                val (ydk, ydkw) = files.last()
                assertEquals(deck, YdkCodec.parse(ydk).document.deck, how)
                assertEquals(ydkw, WebCodec.write(assertNotNull(WebCodec.read(ydkw), how)), how)
            }
            assertEquals(1, files.size, "the same file, whatever machine wrote it")
            System.getenv("NEUE_ACROSS")?.let { out -> made.forEach { it.copyTo(File(out, "${made.indexOf(it)}-${it.name}"), overwrite = true) } }
        } finally {
            made.forEach { it.delete() }
            scope.cancel()
        }
    }

    /** The one the Rust app gives back (`neue-store/tests/across.rs`), taken on each of them. `NEUE_ACROSS` names the folder; without it there is none. */
    @Test
    fun oneTheRustAppGaveBackIsTakenOnEach() = runBlocking {
        val given = System.getenv("NEUE_ACROSS")?.let { File(it, "rust.nmtbackup") }?.takeIf { it.isFile } ?: return@runBlocking
        if ("/build/test-home/" !in Platform.dataDir.invariantSeparatorsPath) return@runBlocking
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        val folder = File(Platform.dataDir, "backups").apply { mkdirs() }
        val before = folder.listFiles().orEmpty().toSet()
        try {
            for ((language, place) in machines) {
                on(language, place)
                val here = given.copyTo(File(folder, "2026-12-26 0100 By hand.nmtbackup"), overwrite = true)
                val h = TestHolders.make(scope)
                h.backups.restore(h.backups.list().single { it.file == here })
                withTimeout(30_000) { while (!h.neue.note?.message.orEmpty().startsWith("Restored ")) delay(20) }
                val came = assertNotNull(h.deps.deckRepository.byId("across-deck"), language)
                assertEquals("Işık İnci" to "1,5", came.entry.name to came.entry.notes, language)
                assertEquals(payload, came.extended, language)
                assertEquals(25, h.webs.library.webs.single().entries.single().share, language)
                assertEquals(1.15f, h.neue.prefs.scale, language)
            }
        } finally {
            folder.listFiles().orEmpty().filter { it !in before }.forEach { it.delete() }
            scope.cancel()
        }
    }
}
