package com.kaiharimoto.mastertool.core.ai

import com.kaiharimoto.mastertool.core.TestCards
import com.kaiharimoto.mastertool.core.ai.providers.ConnectKind
import com.kaiharimoto.mastertool.core.ai.providers.Providers
import com.kaiharimoto.mastertool.core.ai.providers.SetupStep
import com.kaiharimoto.mastertool.core.ai.providers.SetupSteps
import com.kaiharimoto.mastertool.core.ai.text.Block
import com.kaiharimoto.mastertool.core.ai.text.ChatMarkdown
import com.kaiharimoto.mastertool.core.ai.text.Inline
import com.kaiharimoto.mastertool.core.ai.wire.OpenAiWire
import com.kaiharimoto.mastertool.core.duel.text.DuelLetters
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.input.DeskContext
import com.kaiharimoto.mastertool.core.input.DeskMenuBar
import com.kaiharimoto.mastertool.core.input.DeskShortcuts
import com.kaiharimoto.mastertool.core.input.KeyChord
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.mastertool.core.prefs.AiPrefs
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.prefs.NeueTheme
import com.kaiharimoto.mastertool.core.search.CardIndex
import com.kaiharimoto.mastertool.core.update.DesktopOs
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonObject
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertIs
import kotlin.test.assertNull
import kotlin.test.assertTrue

class AiToolsTest {

    @Test
    fun namesAreUniqueAndEverySchemaIsAnObjectThatNamesItsRequiredFields() {
        assertEquals(AiTools.all.size, AiTools.all.map { it.name }.toSet().size)
        AiTools.all.forEach { tool ->
            assertTrue(tool.name.matches(Regex("[a-z_]{3,64}")), tool.name)
            assertEquals(JsonPrimitive("object"), tool.schema["type"], tool.name)
            val props = tool.schema["properties"] as JsonObject
            (tool.schema["required"] as? JsonArray)?.forEach { assertTrue((it as JsonPrimitive).content in props, "${tool.name} requires a field it lacks") }
            assertTrue(tool.description.length in 20..1200, tool.name)
        }
    }

    @Test
    fun everyDeskActionIsReachableThroughRunAction() {
        val offered = ((AiTools.runAction.schema["properties"] as JsonObject)["action"] as JsonObject)["enum"] as JsonArray
        val names = offered.map { (it as JsonPrimitive).content }.toSet()
        val missing = DeskAction.entries.filter { it !in DeskAction.AI && it !in DeskAction.HELD && it !in DeskAction.PERSON_ONLY && it.name !in names }
        assertTrue(missing.isEmpty(), "run_action cannot reach $missing")
    }

    @Test
    fun whatOnlyThePersonDoesIsNeverRunAction() {
        // The red team (2026-10): a Shootout answer through run_action was kept as the person's (judge: person), and a
        // move at the duel table was stamped as the person's.
        val offered = ((AiTools.runAction.schema["properties"] as JsonObject)["action"] as JsonObject)["enum"] as JsonArray
        val names = offered.map { (it as JsonPrimitive).content }.toSet()
        val reached = DeskAction.PERSON_ONLY.filter { it.name in names }
        assertTrue(reached.isEmpty(), "run_action reaches the person's own $reached")
        DeskAction.PERSON_ONLY.forEach { assertFalse(DeskAction.aiMayRun(it), it.name) }
        // Every answer, mark and session start of Shootout's, and card against card's (which shares its keys).
        val shootout = listOf(
            DeskAction.SHOOTOUT_ANSWER_1, DeskAction.SHOOTOUT_ANSWER_2, DeskAction.SHOOTOUT_ANSWER_3, DeskAction.SHOOTOUT_ANSWER_4,
            DeskAction.SHOOTOUT_ANSWER_5, DeskAction.SHOOTOUT_LEFT, DeskAction.SHOOTOUT_RIGHT, DeskAction.SHOOTOUT_START,
            DeskAction.SHOOTOUT_ACCEPT, DeskAction.SHOOTOUT_DECIDING, DeskAction.SHOOTOUT_DRAW_MINE, DeskAction.SHOOTOUT_DRAW_THEIRS,
        ) + DeskAction.entries.filter { it.name.startsWith("SHOOTOUT_TAG_") }
        // What records the person is theirs to start; stopping it and marking a chapter stay Ai's.
        assertTrue(DeskAction.PERSON_ONLY.containsAll(setOf(DeskAction.PRESENT_RECORD, DeskAction.SEMINAR_RECORD, DeskAction.SEMINAR_MARK)))
        assertTrue(DeskAction.aiMayRun(DeskAction.PRESENT_RECORD_STOP) && DeskAction.aiMayRun(DeskAction.PRESENT_MARK))
        assertTrue(DeskAction.PERSON_ONLY.containsAll(shootout), "${shootout - DeskAction.PERSON_ONLY}")
        // Every verb key of the duel table, every zone key, the Shortcut window's answers and the moves that are no verb.
        val verbs = DuelLetters.KEYS.values.toSet() + DeskAction.DUEL_DEFAULT
        assertTrue(DeskAction.PERSON_ONLY.containsAll(verbs), "a verb key Ai could press as the person: ${verbs - DeskAction.PERSON_ONLY}")
        val zones = DeskAction.entries.filter { it.name.startsWith("DUEL_ZONE_") || it.name.startsWith("SHORTCUT_") }
        assertTrue(DeskAction.PERSON_ONLY.containsAll(zones), "${zones - DeskAction.PERSON_ONLY}")
        val moves = listOf(
            DeskAction.DUEL_DRAW, DeskAction.DUEL_SHUFFLE, DeskAction.DUEL_NEXT_PHASE, DeskAction.DUEL_END_TURN, DeskAction.DUEL_RESOLVE,
            DeskAction.DUEL_RESOLVE_ALL, DeskAction.DUEL_PASS, DeskAction.DUEL_FOCUS_ACT, DeskAction.DUEL_ROLL, DeskAction.WORLD_RUN,
        )
        assertTrue(DeskAction.PERSON_ONLY.containsAll(moves), "${moves - DeskAction.PERSON_ONLY}")
        // What only looks or arranges stays Ai's to press.
        listOf(DeskAction.GO_SHOOTOUT, DeskAction.SHOOTOUT_RESULTS, DeskAction.GO_DUEL, DeskAction.DUEL_FACING, DeskAction.TOGGLE_THEME)
            .forEach { assertTrue(it.name in names, it.name) }
    }

    @Test
    fun onlyTheToolsThatDeleteAreDestructive() {
        assertEquals(setOf("delete_deck", "remove_from_web", "delete_web"), AiTools.all.filter { it.destructive }.map { it.name }.toSet())
    }

    @Test
    fun theDecksAreClosedWhileAiLearnsADeckOrThePerson() {
        val names = AiTools.all.map { it.name }.toSet()
        assertTrue(names.containsAll(AiTools.DECK_CHANGING), "every deck-changing name is a tool: ${AiTools.DECK_CHANGING - names}")
        val learning = listOf(AiSession.MODE_TUNE, AiSession.MODE_STUDY, AiSession.MODE_PRINCIPLES, AiSession.MODE_REFACTOR, AiSession.MODE_WRITE, AiSession.MODE_PROFILE, AiSession.MODE_SEMINAR)
        learning.forEach { mode ->
            assertTrue(AiTools.barredIn(mode).containsAll(AiTools.DECK_CHANGING), "$mode leaves a deck tool open")
            assertTrue("edit_deck" in AiTools.barredIn(mode) && "memory" !in AiTools.barredIn(mode), mode)
            assertTrue(AiTools.barredWhy(mode, "edit_deck")!!.contains("not changed"), mode)
            assertNull(AiTools.barredWhy(mode, "card_info"), "$mode: looking stays open")
        }
        // The guide follows the builder's deck: no other deck is opened while one is learned.
        listOf(AiSession.MODE_TUNE, AiSession.MODE_STUDY, AiSession.MODE_PRINCIPLES, AiSession.MODE_REFACTOR, AiSession.MODE_WRITE, AiSession.MODE_SEMINAR).forEach { mode ->
            assertTrue("open_deck" in AiTools.barredIn(mode), mode)
        }
        // Seminars (2026-12): read in their own mode, closed from the card text alone and wherever the person's answers are held out.
        assertTrue(SeminarTools.names.none { it in AiTools.barredIn(AiSession.MODE_SEMINAR) })
        assertTrue(AiTools.barredIn(AiSession.MODE_PRINCIPLES).containsAll(SeminarTools.names))
        assertTrue(AiTools.barredIn(AiSession.MODE_SHOOTOUT).containsAll(SeminarTools.names))
        assertTrue(AiTools.barredIn(AiSession.MODE_SLEEP).containsAll(SeminarTools.names))
        assertTrue(AiTools.readOnly.containsAll(SeminarTools.names), "seminars are only read")
        assertFalse("open_deck" in AiTools.barredIn(AiSession.MODE_PROFILE), "the person's profile follows no deck")
        // First principles keeps its own bar and its own words.
        assertTrue(AiTools.barredIn(AiSession.MODE_PRINCIPLES).containsAll(AiTools.FIRST_PRINCIPLES_BARRED))
        assertFalse("web_search" in AiTools.barredIn(AiSession.MODE_STUDY), "a study reads online")
        assertTrue(AiTools.barredWhy(AiSession.MODE_PRINCIPLES, "web_search")!!.contains("card text and the rules"))
        // A scout is offered the web and judged by its own mode: a run from the card text alone starts none (the O.1 review).
        assertTrue(AiTools.barredIn(AiSession.MODE_PRINCIPLES).containsAll(CrewTools.names))
        assertFalse("agent_spawn" in AiTools.barredIn(AiSession.MODE_STUDY), "a study may start scouts")
        // An ordinary conversation closes nothing here — but the course study's own browser and record, which answer in a
        // study alone; a presentation closes Ai's word to Claude too (opted into by a chat alone, the review of S5), and the
        // duel an advisor as well (O.3a: a seat never learns more than it sees).
        assertEquals(CourseTools.names, AiTools.barredIn(AiSession.MODE_CHAT))
        listOf(AiSession.MODE_PRESENT, AiSession.MODE_RESTYLE).forEach { mode ->
            assertEquals(CourseTools.names + ClaudeTools.names, AiTools.barredIn(mode), mode)
        }
        assertEquals(CourseTools.names + "consult" + ClaudeTools.names, AiTools.barredIn(AiSession.MODE_DUEL))
    }

    @Test
    fun theFirstReleaseOffersTheHarnessAndLaterPhasesAddToIt() {
        val first = AiTools.offered(1).map { it.name }
        assertTrue("edit_deck" in first && "set_setting" in first)
        assertFalse("ygopro_field_snapshot" in first)
        assertEquals(AiTools.all.size, AiTools.offered(3).size)
    }

    @Test
    fun aToolsInputIsCheckedBeforeItRuns() {
        assertNull(ToolArgs.problem(AiTools.renameDeck, JsonObject(mapOf("name" to JsonPrimitive("x")))))
        assertTrue(ToolArgs.problem(AiTools.renameDeck, JsonObject(emptyMap()))!!.contains("name"))
        assertTrue(ToolArgs.problem(AiTools.renameDeck, JsonObject(mapOf("name" to JsonPrimitive("x"), "nme" to JsonPrimitive(1))))!!.contains("nme"))
        // A name or a search of any length held the window for seconds, and a deck kept it (B828).
        fun long(n: Int) = JsonPrimitive("x".repeat(n))
        assertNull(ToolArgs.problem(AiTools.renameDeck, JsonObject(mapOf("name" to long(ToolArgs.NAME_MOST)))))
        assertTrue(ToolArgs.problem(AiTools.renameDeck, JsonObject(mapOf("name" to long(ToolArgs.NAME_MOST + 1))))!!.startsWith("name is too long"))
        assertTrue(ToolArgs.problem(AiTools.named("new_deck")!!, JsonObject(mapOf("name" to long(1), "main" to JsonArray(listOf(long(1), long(1_001))))))!!.startsWith("main is too long"))
        assertTrue(ToolArgs.problem(AiTools.named("get_deck")!!, JsonObject(mapOf("deck_id" to long(1_001))))!!.startsWith("deck_id is too long"))
        assertNull(ToolArgs.problem(AiTools.named("world_run")!!, JsonObject(mapOf("code" to long(50_000)))))
        val lenient = JsonObject(mapOf("n" to JsonPrimitive("3"), "b" to JsonPrimitive("yes"), "s" to JsonPrimitive("a\nb")))
        assertEquals(3, ToolArgs.int(lenient, "n"))
        assertEquals(true, ToolArgs.bool(lenient, "b"))
        assertEquals(listOf("a", "b"), ToolArgs.strings(lenient, "s"))
    }

    @Test
    fun aGoldfishTargetIsNamedByItsOwnToolAndTheGoldfishIsAnInstrument() {
        // Phase D step 4: fx_target writes a target (never read-only); the goldfish runs through world_tool.
        val target = AiTools.all.single { it.name == "fx_target" }
        assertFalse(target.name in AiTools.readOnly)
        assertEquals(3, target.phase)
        val props = target.schema["properties"] as JsonObject
        assertTrue(listOf("deck_id", "name", "all", "remove").all { it in props }, props.keys.toString())
        assertNull(ToolArgs.problem(target, JsonObject(mapOf("name" to JsonPrimitive("x"), "all" to JsonArray(emptyList())))))
        val instruments = ((AiTools.worldTool.schema["properties"] as JsonObject)["name"] as JsonObject)["enum"] as JsonArray
        assertTrue(JsonPrimitive("goldfish") in instruments)
        // An effects session may name targets; nothing about it changes a deck.
        assertFalse("fx_target" in AiTools.DECK_CHANGING)
    }

    @Test
    fun everySettingIsDescribedOrDeliberatelyInternal() {
        val keys = AiSettings.flatten(NeuePreferences()).keys
        val loose = keys.filter { it !in AiSettings.described && it !in AiSettings.INTERNAL }
        assertTrue(loose.isEmpty(), "Settings Ai cannot see or set: $loose — describe them in AiSettings or list them as internal")
    }

    @Test
    fun settingsAreSetByKeyInTheShapeTheyHave() {
        val prefs = NeuePreferences()
        val larger = AiSettings.set(prefs, "phoneCardSize", JsonPrimitive("LARGE")).getOrThrow()
        assertEquals("LARGE", larger.phoneCardSize)
        assertFalse(larger.phoneOverview)
        assertTrue(AiSettings.set(larger, "phoneOverview", JsonPrimitive(true)).getOrThrow().phoneOverview)
        assertEquals(prefs.deckZoom, larger.deckZoom)
        assertEquals("STANDARD", AiSettings.set(larger, "phoneCardSize", JsonPrimitive("unknown")).getOrThrow().phoneCardSize)
        assertEquals(1.25f, AiSettings.set(prefs, "scale", JsonPrimitive("1.25")).getOrThrow().scale)
        assertEquals("Roboppi", AiSettings.set(prefs, "ai.name", JsonPrimitive("Roboppi")).getOrThrow().ai.name)
        assertEquals(false, AiSettings.set(prefs, "ai.enabled", JsonPrimitive("false")).getOrThrow().ai.enabled)
        assertEquals(2f, AiSettings.set(prefs, "scale", JsonPrimitive(99)).getOrThrow().scale, "sanitised on the way in")
        assertTrue(AiSettings.set(prefs, "window", JsonPrimitive(1)).isFailure)
        assertTrue(AiSettings.set(prefs, "nonsense", JsonPrimitive(1)).isFailure)
        val described = AiSettings.describe(prefs, "TCG", true)
        assertEquals(JsonPrimitive("TCG"), described["format"]!!.jsonObject["value"])
    }

    @Test
    fun aiChoosesMaterialAsSettingsDoesAndNeverTheGiveBack() {
        // Material is offered to everyone (kai, 2026-12-09): Ai may choose it, written with the theme Dark as Settings writes it,
        // so a build from before Material reads its nearest flat look.
        val material = AiSettings.set(NeuePreferences(), "look", JsonPrimitive(NeuePreferences.LOOK_MATERIAL)).getOrThrow()
        assertEquals(NeuePreferences.LOOK_MATERIAL, material.look)
        assertEquals(NeueTheme.INK, material.theme)
        // Giving memory back at rest is measured on this computer and switched by the person alone.
        assertTrue("restGiveBack" in AiSettings.INTERNAL)
        assertTrue(AiSettings.set(NeuePreferences(), "restGiveBack", JsonPrimitive(false)).isFailure)
    }

    @Test
    fun theAiKeyIsDeadWhileAiIsOff() {
        val ctrlI = KeyChord("i", ctrl = true)
        assertEquals(DeskAction.AI_PANEL, DeskShortcuts.resolve(ctrlI, DeskContext()))
        assertNull(DeskShortcuts.resolve(ctrlI, DeskContext(ai = false)))
        assertFalse(DeskMenuBar.enabled(DeskAction.AI_PANEL, DeskContext(ai = false)))
        DeskMenuBar.aiShown = false
        try {
            assertTrue(DeskMenuBar.menus.flatMap { it.items }.none { it.action == DeskAction.AI_PANEL })
        } finally {
            DeskMenuBar.aiShown = true
        }
        assertTrue(DeskMenuBar.menus.flatMap { it.items }.any { it.action == DeskAction.AI_PANEL })
    }

    @Test
    fun aiPrefsAreSanitised() {
        val p = AiPrefs(name = "   ", panelWidth = 9999f, effort = "ludicrous", active = "gone").sanitised()
        assertEquals("Ai", p.name)
        assertEquals(AiPrefs.MAX_PANEL_WIDTH, p.panelWidth)
        assertEquals("", p.effort)
        assertNull(p.active)
    }

    private val index = CardIndex.build(TestCards.all)

    @Test
    fun cardsAreReadTheWayPlayersWriteThem() {
        assertEquals(3, (CardWords.resolve("3 Ash Blossom & Joyous Spring", index) as Resolved.Found).count)
        assertEquals(2, (CardWords.resolve("Ash Blossom & Joyous Spring x2", index) as Resolved.Found).count)
        assertEquals("Ash Blossom & Joyous Spring", (CardWords.resolve("14558127", index) as Resolved.Found).card.name)
        assertEquals("Ash Blossom & Joyous Spring", (CardWords.resolve("ash blossom & joyous spring", index) as Resolved.Found).card.name)
        val guess = CardWords.resolve("Ash Blossom", index)
        assertIs<Resolved.Found>(guess)
        assertTrue(guess.guessed)
        assertIs<Resolved.Unknown>(CardWords.resolve("Not A Real Card At All", index))
    }

    @Test
    fun aPostedDecklistIsRead() {
        val (deck, problems) = CardWords.deckList(
            "Main Deck (4)\n3 Ash Blossom & Joyous Spring\n1 Nibiru, the Primal Being\n\nExtra Deck (1)\n1 Accesscode Talker\nSide:\n2x Infinite Impermanence\nMystery Card",
            index,
        )
        assertEquals(4, deck.main.size)
        assertEquals(1, deck[DeckSection.EXTRA].size)
        assertEquals(2, deck.side.size)
        assertEquals(1, problems.size)
    }

    @Test
    fun aCardNamedLikeASectionIsACardAndAHeadingIsAHeading() {
        val names = listOf("Quiet Reed", "Extra Pond", "Sideways Heron", "Side Gate", "Mainsail Kite", "Main Street Lamp", "Extraordinary Moth")
        val pool = CardIndex.build(names.mapIndexed { i, n -> TestCards.all.first { !it.isExtraDeck }.copy(id = CardId(900_000_101 + i), name = n) })
        fun read(text: String) = CardWords.deckList(text, pool).let { (d, p) ->
            fun said(ids: List<CardId>) = ids.map { id -> names[id.value - 900_000_101] }
            listOf(said(d.main), said(d.extra), said(d.side), p)
        }
        // B410: each was taken for a section's heading, and what stood under it went to that section.
        assertEquals(
            listOf(listOf("Quiet Reed", "Quiet Reed", "Quiet Reed", "Extra Pond", "Extra Pond", "Quiet Reed"), emptyList<String>(), emptyList<String>(), emptyList<String>()),
            read("Quiet Reed x3\nExtra Pond x2\nQuiet Reed"),
        )
        assertEquals(
            listOf(listOf("Mainsail Kite", "Main Street Lamp", "Extraordinary Moth"), emptyList(), listOf("Sideways Heron", "Sideways Heron", "Side Gate"), emptyList<String>()),
            read("Mainsail Kite\nMain Street Lamp\nExtraordinary Moth\nSide Deck\nSideways Heron x2\nSide Gate"),
        )
        // The ways a heading is written.
        for (head in listOf("Side", "side:", "Side Deck", "Side Deck (15)", "Side (15 cards):", "SIDE DECK - 15", "Side Deck: 15", "Sideboard", "Sidedeck x15", "Side deck for game 2", "!side", "## Side Deck", "**Side Deck**", "__Side__ (15)", "== Side Deck ==", "**Side:**")) {
            assertEquals(listOf(listOf("Quiet Reed"), emptyList(), listOf("Quiet Reed"), emptyList<String>()), read("Quiet Reed\n$head\nQuiet Reed"), head)
        }
        // A card on the heading's own line is read too, and what is neither is said.
        assertEquals(listOf(emptyList(), emptyList(), listOf("Quiet Reed", "Quiet Reed", "Side Gate"), emptyList<String>()), read("Side: 2 Quiet Reed\nSide Gate"))
        assertEquals(listOf("Quiet Reed"), read("**Side Deck:** 1 Quiet Reed")[2])
        assertEquals(1, CardWords.deckList("Extra Nothing Such\nQuiet Reed", pool).second.size)
    }

    @Test
    fun markdownIsReadIntoBlocksAndCardsBecomeChips() {
        val blocks = ChatMarkdown.parse("## Plan\n\nAdd **three** [[Ash Blossom & Joyous Spring]].\n\n- one\n- two\n\n1. first\n2. second\n\n```\ncode\n```\n\n| a | b |\n|---|---|\n| 1 | 2 |")
        assertIs<Block.Heading>(blocks[0])
        val para = blocks[1] as Block.Paragraph
        assertTrue(para.inlines.contains(Inline.Bold("three")))
        assertTrue(para.inlines.contains(Inline.Card("Ash Blossom & Joyous Spring")))
        assertEquals(2, (blocks[2] as Block.Bullets).items.size)
        assertEquals(2, (blocks[3] as Block.Numbered).items.size)
        assertEquals("code", (blocks[4] as Block.Code).text)
        assertEquals(1, (blocks[5] as Block.Table).rows.size)
        assertEquals(listOf(Inline.Text("an ** unclosed")), ChatMarkdown.inline("an ** unclosed"))
        assertEquals(listOf("A", "B"), ChatMarkdown.cards("[[A]] and [[B]] and [[A]]"))
    }

    @Test
    fun providersAreStepByStepAndTheCliOnesNeedADesk() {
        assertEquals(
            listOf(SetupStep.NAME, SetupStep.CONNECT, SetupStep.PROVIDER, SetupStep.INSTALL, SetupStep.SIGN_IN, SetupStep.MODEL, SetupStep.PERMISSIONS, SetupStep.DONE),
            SetupSteps.of(Providers.claudeCode),
        )
        assertEquals(SetupStep.KEY, SetupSteps.next(SetupStep.PROVIDER, Providers.anthropic))
        assertEquals(SetupStep.SERVER, SetupSteps.next(SetupStep.PROVIDER, Providers.ollama))
        assertFalse(Providers.available(Providers.codex, DesktopOs.ANDROID))
        assertTrue(Providers.available(Providers.anthropic, DesktopOs.ANDROID))
        assertEquals(3, ConnectKind.entries.size)
        assertEquals("claude-opus-5-5", Providers.recommended(Providers.anthropic, listOf("claude-haiku-4-5", "claude-opus-5-5", "claude-sonnet-5-5")))
        assertEquals("gpt-5.1", Providers.recommended(Providers.openai, listOf("text-embedding-3", "gpt-4o", "gpt-5.1", "whisper-1")))
        assertEquals(listOf("gpt-4o"), Providers.chatModels(listOf("gpt-4o", "text-embedding-3-small", "tts-1")))
    }

    @Test
    fun aModelThatOnlyTalksAloudIsNeverRecommended() {
        val listed = listOf("gemini-2.5-flash", "gemini-2.5-flash-live-preview", "gemini-3-pro-preview", "gemini-3.1-flash-live-preview", "gemini-live-9")
        assertEquals("gemini-3-pro-preview", Providers.recommended(Providers.gemini, listed))
        assertEquals(listOf("gemini-2.5-flash", "gemini-3-pro-preview"), Providers.chatModels(listed))
        assertEquals(listOf("olive-7b"), Providers.chatModels(listOf("olive-7b")), "a name that only holds the letters")
    }

    @Test
    fun aFamilyNotYetNamedComesBeforeAModelThatIsNotForWords() {
        val listed = listOf("aqa", "veo-3", "paper-lamp", "gemini-9-robotics-er", "gemini-9-pro")
        assertEquals("gemini-9-pro", Providers.recommended(Providers.gemini, listed))
        assertEquals(listOf("paper-lamp", "gemini-9-pro"), Providers.chatModels(listed))
        assertEquals("paper-lamp", Providers.recommended(Providers.gemini, listOf("aqa", "paper-lamp")))
    }

    @Test
    fun aRefusalSentInAListIsStillSaidInWords() {
        val google = """[{"error":{"code":400,"message":"API key not valid.","status":"INVALID_ARGUMENT"}}]"""
        assertEquals("HTTP 400: API key not valid.", OpenAiWire.errorMessage(400, google))
        assertEquals("HTTP 500: []", OpenAiWire.errorMessage(500, "[]"))
        assertEquals("HTTP 500: [1]", OpenAiWire.errorMessage(500, "[1]"))
    }

    @Test
    fun plainHttpOnlyOnThisMachineOrTheLocalNetwork() {
        assertTrue(Providers.plainHttpAllowed("http://localhost:11434/v1"))
        assertTrue(Providers.plainHttpAllowed("http://192.168.1.20:1234/v1"))
        assertTrue(Providers.plainHttpAllowed("https://api.example.com/v1"))
        assertFalse(Providers.plainHttpAllowed("http://api.example.com/v1"))
        assertFalse(Providers.plainHttpAllowed("http://8.8.8.8/v1"))
        assertTrue(Providers.plainHttpAllowed("http://[::1]:8080/v1"))
        // The host is the one a client connects to, however the address is written.
        listOf(
            "http://localhost@example.com/v1", "http://localhost:1@example.com/v1", "http://example.com?.local", "http://example.com#.lan", "http://example.com\\.local/v1",
            "http://10.1.1.1.example.com/v1", "http://10.0.0.1.5.example/v1", "http://010.0.0.1/v1", "http://10.0.0.256/v1", "http://[10.0.0.1]/v1", "http://[::1]x.example.com/v1", "http://[::1", "http://example.com%2f.local/v1",
        ).forEach { assertFalse(Providers.plainHttpAllowed(it), it) }
        assertTrue(Providers.isThisDevice("http://127.0.0.1:11434/v1") && Providers.isThisDevice("http://[::1]/v1"))
        listOf("http://127.example.com/v1", "http://localhost@example.com/v1").forEach { assertFalse(Providers.isThisDevice(it), it) }
        assertTrue(Providers.keyProblem(Providers.anthropic, "sk-proj-abc")!!.contains("sk-ant-"))
        assertNull(Providers.keyProblem(Providers.anthropic, "sk-ant-abc"))
    }

    @Test
    fun aiNeverLoosensItsOwnSafeguards() {
        val prefs = NeuePreferences()
        AiSettings.GUARDS.forEach { key ->
            assertTrue(key in AiSettings.described, key)
            assertTrue(AiSettings.set(prefs, key, JsonPrimitive(!key.endsWith("factCheck"))).isFailure, key)
        }
    }
}
