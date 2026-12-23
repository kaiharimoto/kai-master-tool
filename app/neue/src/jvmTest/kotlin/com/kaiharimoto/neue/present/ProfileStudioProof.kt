package com.kaiharimoto.neue.present

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.present.ProfileReasons
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.search.CardIndex
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.kit.LocalOverlays
import com.kaiharimoto.neue.kit.LocalTextFocus
import com.kaiharimoto.neue.kit.OverlayLayer
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.present.play.PresenterConsole
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import java.io.File
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json

/** Review a real export on a disconnected computer, including the authoring screen. */
object ProfileStudioProof {
    @JvmStatic
    fun main(args: Array<String>) {
        val home = File(requireNotNull(System.getProperty("neue.proof.home"))).canonicalFile
        check(Platform.dataDir.canonicalFile.parentFile.toPath().startsWith(home.toPath()))
        require(args.size in 2..4) { "proofStudio travel.neuepresent output-directory [slide-number] [fixtures]" }
        val output = File(args[1])
        require(output.isDirectory || output.mkdirs())
        val errors = java.util.concurrent.ConcurrentLinkedQueue<Throwable>()
        val previousHandler = Thread.getDefaultUncaughtExceptionHandler()
        Thread.setDefaultUncaughtExceptionHandler { _, error ->
            errors.add(error)
            error.printStackTrace()
        }
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)
        try {
            val h = TestHolders.make(scope)
            val app = h.present
            runBlocking(Dispatchers.Main) {
                app.ensureLoaded()
                val profile = ProfileService(h).fromFile(File(args[0]).readBytes())
                val chosen = args.getOrNull(2)?.toInt()?.minus(1) ?: 0
                val deck = profile.deck
                val id = deck?.deckId
                if (args.size == 4 && deck != null && id != null) {
                    val fixtures = File(args[3])
                    val pool = Json.decodeFromString(ListSerializer(Card.serializer()), File(fixtures, "cards.json").readText())
                    h.builder.adoptIndex(CardIndex.build(pool))
                    h.deps.deckRepository.save(id, deck.name, Deck(deck.main.map(::CardId), deck.extra.map(::CardId), deck.side.map(::CardId)))
                    val guide = File(fixtures, "guide.json")
                    if (guide.isFile) h.ai.files.write(GuideBook.path(id), guide.readText())
                }
                app.create(profile)
                app.slideId = profile.slides[chosen].id
                suspend fun proof(name: String, width: Int, height: Int, console: Boolean = false) {
                    val scene = ImageComposeScene(width, height)
                    try {
                        scene.setContent {
                            CompositionLocalProvider(LocalOverlays provides h.overlays, LocalTextFocus provides h.textFocus) {
                                NuTheme(NuLook.LIGHT) {
                                    Box(Modifier.fillMaxSize().background(Nu.colors.paper)) {
                                        if (console) PresenterConsole(h, rememberSlideContext(h, profile))
                                        else {
                                            PresentPage(h)
                                            if (name == "reason") {
                                                val choices = ProfileReasons.choices(profile)
                                                CardReasonEditor(h, profile, choices.first(), choices.size > 1) {}
                                            }
                                        }
                                        OverlayLayer(h.overlays)
                                    }
                                }
                            }
                        }
                        repeat(24) { scene.render(System.nanoTime()).close(); delay(18) }
                        scene.render(System.nanoTime()).use { bitmap ->
                            val image = requireNotNull(bitmap.encodeToData()).use { it.bytes }
                            File(output, "$name-$width.png").writeBytes(image)
                        }
                    } finally {
                        scene.close()
                    }
                }
                proof("studio", 1440, 812)
                proof("studio", 1024, 590)
                app.reviewing = true
                proof("check", 1160, 682)
                app.reviewing = false
                if (ProfileReasons.choices(profile).isNotEmpty()) proof("reason", 1160, 682)
                app.composingProfile = true
                proof("compose", 1160, 682)
                app.composingProfile = false
                app.present(chosen, forObs = true)
                check(app.inSlidesWindow && !app.output.slidesWindow)
                if (requireNotNull(app.playing).show.builds[chosen].count > 1) app.next()
                proof("console", 1440, 812, true)
                proof("console", 1024, 590, true)
                proof("console", 880, 512, true)
                app.toggleOverview()
                proof("overview", 1280, 720, true)
                app.stop()
                check(!app.inSlidesWindow)
                val detail = profile.slides.firstOrNull { page -> page.elements.any { it.name == "Close-up" } }
                if (detail != null) {
                    app.slideId = detail.id
                    app.cropping = detail.elements.first { it.name == "Close-up" }.id
                    proof("crop", 1250, 735)
                    app.cropping = null
                }
                app.close()
                proof("library", 1136, 640)
                app.creating = true
                proof("new", 1280, 720)
            }
        } finally {
            scope.cancel()
            Thread.setDefaultUncaughtExceptionHandler(previousHandler)
        }
        errors.peek()?.let { throw IllegalStateException("Uncaught exception during desktop proof", it) }
    }
}
