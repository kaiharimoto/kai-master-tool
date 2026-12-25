package com.kaiharimoto.neue.start

import com.kaiharimoto.neue.builder.GenesysCapField
import com.kaiharimoto.neue.Drawer
import com.kaiharimoto.mastertool.core.deck.PlayChoice
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.prefs.NeueTheme
import com.kaiharimoto.mastertool.core.start.StartState
import com.kaiharimoto.mastertool.core.start.StartStep
import com.kaiharimoto.mastertool.core.start.StartSteps
import com.kaiharimoto.mastertool.core.update.DesktopOs
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.ai.VoiceModelChoice
import com.kaiharimoto.neue.ai.downloadForDuel
import com.kaiharimoto.neue.ai.voiceModel
import com.kaiharimoto.neue.cards.Foils
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.Space
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.platform.Voice
import com.kaiharimoto.neue.sync.SyncSection
import com.kaiharimoto.neue.theme.NuGrid
import com.kaiharimoto.neue.world.WorldPython
import com.kaiharimoto.neue.kit.hold

/**
 * The setup offered on opening (1.0.69): over the whole window, the steps still to do — all of them for
 * someone new, only what arrived since for someone updating — one at a time, each with its choice made
 * there and then. Skip never asks again; Later (and Esc, and Back) puts the whole of it away until
 * Settings › Setup shows it again.
 */
@Composable
fun StartScreen(h: NeueHolders, modifier: Modifier = Modifier) {
    val neue = h.neue
    val steps = neue.startSteps
    if (steps.isEmpty()) return
    var at by remember(steps) { mutableIntStateOf(StudioStart.at.coerceIn(0, steps.lastIndex)) }
    val step = steps[at.coerceIn(0, steps.lastIndex)]
    val fresh = remember(steps) { StartSteps.isNew(neue.prefs.start, startState(h)) }

    // What is typed in the Lounge's step, held here because Next keeps it too (B756); another step begins with nothing.
    val passcode = remember(steps, at) { PasscodeStep() }

    fun next(done: Boolean = true) {
        if (done) neue.update {
            val left = if (step == StartStep.ART) it.artPutOff() else it
            left.copy(start = left.start.copy(done = (left.start.done + step.id).distinct()))
        }
        if (at < steps.lastIndex) at++ else {
            neue.startEnded()
            neue.update { it.copy(start = it.start.copy(seen = StartSteps.seen(it.start.seen, Platform.version))) }
        }
    }

    BoxWithConstraints(
        modifier
            .hold()
            // The page under it hears nothing while it is up.
            .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null) {}
            .imePadding(),
    ) {
        val wide = maxWidth >= 840.dp
        Column(Modifier.fillMaxSize()) {
            Row(
                Modifier.fillMaxWidth().height(48.dp).padding(start = if (wide) 24.dp else 16.dp, end = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                // Weighted, so Later always has its width: unweighted it took a 360 dp phone's row (the red team, 2026-10).
                Label(if (fresh) "Welcome to Neue Master Tool" else "New since you last opened it · ${Platform.version}", Modifier.weight(1f))
                Action("Later", { neue.startLater() })
            }
            Row(Modifier.weight(1f).fillMaxWidth()) {
                if (wide) {
                    Column(Modifier.width(300.dp).fillMaxHeight().padding(24.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        Label(if (fresh) "Setting up" else "To set up", Modifier.padding(bottom = 8.dp), quiet = true)
                        // The step in hand in Medium, those done in ink, those to come quiet: where it stood inverted (§6.5).
                        steps.forEachIndexed { i, s ->
                            val current = i == at
                            val done = i < at
                            Row(
                                Modifier.fillMaxWidth().padding(vertical = NuGrid.unit),
                                horizontalArrangement = Arrangement.spacedBy(12.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Label((i + 1).toString().padStart(2, '0'), quiet = !current && !done)
                                Words(short(s, h), medium = current, quiet = !current && !done)
                            }
                        }
                    }
                    Space(width = NuGrid.gutter)
                }
                Box(Modifier.weight(1f).fillMaxHeight().verticalScroll(rememberScrollState()), contentAlignment = Alignment.TopCenter) {
                    Column(
                        Modifier.widthIn(max = 600.dp).fillMaxWidth().padding(horizontal = if (wide) 48.dp else 16.dp, vertical = if (wide) 48.dp else 24.dp),
                        verticalArrangement = Arrangement.spacedBy(20.dp),
                    ) {
                        Label("${at + 1} of ${steps.size}", quiet = true)
                        if (fresh && at == 0) {
                            Title("Welcome.")
                            Words("A few choices before you start. Each one can be changed later in Settings.")
                        }
                        Title(title(step, h), maxLines = 3)
                        Body(h, step, passcode) { next() }
                        Row(Modifier.padding(top = NuGrid.line / 2), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            if (at > 0) Action("Back", { at-- }, Modifier.flushStart())
                            Box(Modifier.weight(1f))
                            if (step != StartStep.LOOK) Action("Skip", { next() })
                            Action(if (at == steps.lastIndex) "Done" else "Next", { if (passcode.passes(h.lounge::setPasscode)) next() }, primary = true, goes = at < steps.lastIndex)
                        }
                    }
                }
            }
        }
    }
}

/**
 * The Lounge's passcode while its step is in hand. Next, the one bold word on the page, used to let go of a passcode that was
 * typed and not kept, without a word, and mark the step done (B756): it keeps it now, as "Keep this passcode" does, and stays
 * with the reason where it cannot be kept. Skip, Later and Back put it off, as they say.
 */
internal class PasscodeStep {
    var typed by mutableStateOf("")
        private set
    var said by mutableStateOf<String?>(null)
        private set

    fun type(text: String) {
        typed = text.take(128)
        said = null
    }

    /** What is typed handed to [keep], which says why it could not be kept: whether it was. */
    fun keeps(keep: (String) -> String?): Boolean {
        said = keep(typed)
        return said == null
    }

    /** Whether the step may be left by Next: with nothing typed, or once that is kept. */
    fun passes(keep: (String) -> String?): Boolean = typed.isEmpty() || keeps(keep)
}

/** The step the studio opens the setup on (`--start=new:2`); zero in the app. */
object StudioStart {
    var at = 0
}

/** What is set up here already: the steps that are done are never offered. */
fun startState(h: NeueHolders) = StartState(
    hasDecks = h.decksKnown,
    syncOn = h.sync.on,
    aiEnabled = h.neue.prefs.ai.enabled,
    aiConnected = h.neue.prefs.ai.connection != null,
    artSettled = !h.neue.prefs.hdArt || h.art.count.complete,
    voiceReady = !Voice.usesModels || !Voice.needsModel(h.ai.voiceModel),
    worldReady = !WorldPython.possible || h.neue.prefs.world.python,
    rulesChosen = h.neue.prefs.genesys || h.neue.prefs.legalAsOf.isNotBlank(),
    recordReady = !com.kaiharimoto.neue.platform.Capture.canRecord || h.neue.prefs.record.chosen,
    loungeReady = !h.lounge.available || h.lounge.hasPasscode,
    seminarReady = !h.seminars.canRecord || !Voice.usesModels || !Voice.needsModel(h.ai.voiceModel),
)

private fun short(step: StartStep, h: NeueHolders) = when (step) {
    StartStep.LOOK -> "Paper or ink"
    StartStep.PLAY -> "What you play"
    StartStep.DECKS -> "Your decks"
    StartStep.SYNC -> "Every device"
    StartStep.AI -> h.neue.prefs.ai.name
    StartStep.ART -> "Offline art"
    StartStep.VOICE -> "Keys and voice"
    StartStep.WORLD -> "Ai World"
    StartStep.RECORD -> "Camera"
    StartStep.LOUNGE -> "The Lounge"
    StartStep.SEMINAR -> "Seminars"
}

private fun title(step: StartStep, h: NeueHolders) = when (step) {
    StartStep.LOOK -> "Paper or ink"
    StartStep.PLAY -> "What do you play?"
    StartStep.DECKS -> "Bring your decks"
    StartStep.SYNC -> "Your decks on every device"
    StartStep.AI -> "Meet ${h.neue.prefs.ai.name}"
    StartStep.ART -> "Every card's picture, offline"
    StartStep.VOICE -> "Duel by keys and voice"
    StartStep.WORLD -> "${h.neue.prefs.ai.name}'s own computer"
    StartStep.RECORD -> "Record deck profiles with your camera"
    StartStep.LOUNGE -> "Duel friends from their browsers"
    StartStep.SEMINAR -> "Teach ${h.neue.prefs.ai.name} in a seminar"
}

@Composable
private fun Body(h: NeueHolders, step: StartStep, passcode: PasscodeStep, next: () -> Unit) {
    val neue = h.neue
    val prefs = neue.prefs
    val android = Platform.os == DesktopOs.ANDROID
    when (step) {
        StartStep.LOOK -> Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
            Words("Neue is drawn in two colours, ink on paper. Ink turns it over for a dark room.")
            Labelled("Theme") { Choice.row(prefs.theme, NeueTheme.entries, { if (it == NeueTheme.PAPER) "Paper" else "Ink" }, { t -> neue.update { it.copy(theme = t) } }) }
            Labelled("Foil") { Choice.row(prefs.foil, Foils.all.map { it.id }, Foils::label, { f -> neue.update { it.copy(foil = f) } }) }
            Words("The foil is the light on a card's face; it follows the pointer, or the tilt of a phone.", quiet = true)
        }
        // What do you play (1.1.8, the 1.1.2 design review, finding 15): the bar's own choice, so Genesys is found.
        StartStep.PLAY -> Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
            Words("The deck is checked against it as you build: which cards are out, and how many of each you may play.")
            val play = h.play
            Labelled("Play") { Choice.row(play, PlayChoice.entries, { it.label }, h::setPlay) }
            Words(
                when (play) {
                    PlayChoice.TCG -> "The TCG's Forbidden & Limited List, and the cards released in the TCG."
                    PlayChoice.OCG -> "The OCG's Forbidden & Limited List, and the cards released in the OCG."
                    PlayChoice.GENESYS -> "Konami's points format: no Forbidden & Limited List, TCG cards, no Link or Pendulum monsters, and the whole deck's points under a cap. Each card's points stand in its corner."
                },
                quiet = true,
            )
            if (play == PlayChoice.GENESYS) Column(verticalArrangement = Arrangement.spacedBy(6.dp)) { GenesysCapField(neue) }
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Action("Check against a past list", {
                    // Legality, opened on the builder once the setup is put away.
                    neue.afterStart = Drawer.ISSUES
                    next()
                }, Modifier.flushStart(), goes = true)
                Words(
                    "Any day's list since 2002 is in Legality: " +
                        (if (neue.phone) "the line under the deck's name, or More › Legality." else "“Legal in …” beside the deck's name, or I.") +
                        " It opens when you finish here.",
                    quiet = true,
                )
            }
        }
        StartStep.DECKS -> Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
            Words(
                "Open a .ydk or .ydkx file from EDOPro, Master Duel exporters or YGOPRODeck" + if (android) ", or scan a deck's QR code from Import." else ".",
            )
            Words("Coming from another device? Set up sync next, and your decks arrive by themselves.")
            Row(Modifier.flushStart(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Action("Import a deck file", { h.builder.importFromFile() })
            }
        }
        // The section says what sync is itself: the step adds nothing to it.
        StartStep.SYNC -> Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            SyncSection(h.sync) { label, help, _, control ->
                Column(Modifier.fillMaxWidth().padding(vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    Words(label, medium = true, maxLines = 1)
                    Words(help, quiet = true)
                    // The control scrolls sideways itself where it must: a second scroll round it cannot be measured.
                    Box(Modifier.fillMaxWidth()) { control() }
                }
            }
        }
        StartStep.AI -> Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
            Words(
                "An assistant in the app that can do what you can: build and tune decks, read the latest tournament results, plan your siding, " +
                    "write a guide to your deck. It thinks with a model you connect: your Claude or ChatGPT plan, an API key, or one on your own computer.",
            )
            Row(Modifier.flushStart(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Action("Set it up", {
                    next()
                    h.ai.setOpen(true)
                }, goes = true)
                Action("Turn it off", {
                    neue.update { it.copy(ai = it.ai.copy(enabled = false)) }
                    next()
                })
            }
            Words("Off hides every trace of it. Settings › Assistant turns it back on.", quiet = true)
        }
        // Command mode (1.0.87): only offered where a speech model is still to download, the desk.
        StartStep.VOICE -> Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
            Words(
                "Play a whole duel without the mouse. Type a move on the command line — \"summon h2 to m3\" — or hold M and say it, " +
                    "and let go: the move is shown on the table, and Enter (or saying \"yes\") makes it.",
            )
            Words("Your words are written out on this computer, never sent anywhere. That needs a speech model, downloaded once.")
            VoiceModelChoice(h.ai)
            Row(Modifier.flushStart(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Action("Download ${h.ai.voiceModel.megabytes} MB", {
                    h.ai.downloadForDuel()
                    next()
                })
                Action("Typing is enough", { next() })
            }
            Words("Fast is quickest for short commands. Holding M without the model asks again.", quiet = true)
        }
        StartStep.WORLD -> Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
            Words(
                "Ai World (Ctrl 8) is a small computer of ${prefs.ai.name}'s own: it writes code, runs it and pins what it finds — odds, " +
                    "simulations, card webs, charts — and you watch every keystroke, run and thought as it works.",
            )
            Words(
                "JavaScript always runs there, shut away from your files and the network. Python runs too if you allow it, with numpy " +
                    "and matplotlib if you have them — but Python runs as you, with your permissions, so only allow it if you are happy for " +
                    "${prefs.ai.name}'s code to run on this computer.",
            )
            Row(Modifier.flushStart(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Action("Allow Python", {
                    neue.update { it.copy(world = it.world.copy(python = true)) }
                    next()
                })
                Action("JavaScript is enough", { next() })
            }
            Words("Change it any time in Settings › Runs & usage.", quiet = true)
        }
        // Recording a take (1.1.13): the camera and microphone, chosen once; on a Mac the system asks the first time.
        StartStep.RECORD -> Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
            Words(
                "Present (Ctrl 6) records deck profiles for YouTube: present your slides, and your camera, your voice and every " +
                    "click are recorded; then the video is made from them, the slides drawn to the pixel with you in the camera's zone.",
            )
            com.kaiharimoto.neue.present.record.RecordDevices(h, preview = false)
            Row(Modifier.flushStart(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Action("These are the ones", {
                    neue.update { it.copy(record = it.record.copy(chosen = true)) }
                    next()
                })
                Action("Later", { next() })
            }
            Words("Change them any time: Ways to present… › Camera and microphone. Takes stay on this ${if (Platform.os == DesktopOs.ANDROID) "device" else "computer"}.", quiet = true)
        }
        // The Lounge (1.1.44, docs/LOUNGE.md): a passcode is all it needs to open; the address and tunnel are Settings'.
        StartStep.LOUNGE -> Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
            Words(
                "Friends open an address in their browser, type a passcode you give them, and sit down at your tables: rooms to " +
                    "play or watch in, their decks kept here, Neue's own duel table. Everything runs on this computer.",
            )
            Labelled("Passcode") {
                Field(passcode.typed, passcode::type, Modifier.widthIn(max = 280.dp), placeholder = "At least eight characters", secret = true)
            }
            passcode.said?.let { Words(it, medium = true) }
            Row(Modifier.flushStart(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Action("Keep this passcode", {
                    if (passcode.keeps(h.lounge::setPasscode)) next()
                }, enabled = passcode.typed.isNotEmpty(), reason = "Type a passcode first")
                Action("Later", { next() })
            }
            Words("The address friends open and Cloudflare's tunnel are in Settings › Lounge hosting; docs/LOUNGE.md walks through them. Open it from Duel › New duel › The Lounge.", quiet = true)
        }
        // Seminars (kai, 2026-12): only offered on the desk while the speech model is still to download.
        StartStep.SEMINAR -> Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
            Words(
                "Teach ${prefs.ai.name} a deck the way you would teach a friend: talk through your card choices in the builder, then " +
                    "play test hands on the Duel page. The app writes down everything you do and say on one clock, so " +
                    "${prefs.ai.name} can learn what the deck is trying to do from your own words.",
            )
            Words("Your voice is written out on this computer, never sent anywhere. That needs a speech model, downloaded once.")
            VoiceModelChoice(h.ai)
            Row(Modifier.flushStart(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Action("Download ${h.ai.voiceModel.megabytes} MB", {
                    h.ai.downloadForDuel()
                    next()
                })
                Action("Later", { next() })
            }
            Words("Record one from the palette or ${prefs.ai.name}'s panel; Settings › Assistant › Seminars has the rest.", quiet = true)
        }
        StartStep.ART -> Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
            Words(
                "Every card's full-size picture, about 2 GB, downloaded in the background while you work — so cards stay sharp at an event with no signal." +
                    if (android) " On a phone or tablet it waits for Wi-Fi." else "",
            )
            Row(Modifier.flushStart(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Action("Download them", {
                    neue.update { it.artAgreed() }
                    h.art.downloadAll()
                    next()
                })
                Action("Not on this device", {
                    neue.update { it.copy(hdArt = false) }
                    next()
                })
            }
        }
    }
}

@Composable
private fun Labelled(label: String, control: @Composable () -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Label(label)
        Box(Modifier.horizontalScroll(rememberScrollState())) { control() }
    }
}
