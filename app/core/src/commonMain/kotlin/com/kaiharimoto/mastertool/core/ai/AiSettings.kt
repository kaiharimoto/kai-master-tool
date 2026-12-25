package com.kaiharimoto.mastertool.core.ai

import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.prefs.NeueTheme
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.put

/**
 * Every setting of the app, as Ai reads and changes it (`get_settings`,
 * `set_setting`): the [NeuePreferences] document by its JSON keys, `ai.…` for the
 * assistant's own, plus the two settings the builder keeps elsewhere ([FORMAT],
 * [SEARCH_EFFECTS]). A key is described here or listed in [INTERNAL]; the test
 * holds every field of the document to that, so a setting added later is either
 * reachable by Ai or deliberately not.
 */
object AiSettings {
    private val json = Json { encodeDefaults = true; ignoreUnknownKeys = true; explicitNulls = true }

    const val FORMAT = "format"
    const val SEARCH_EFFECTS = "searchEffects"

    /** What each setting does, in the words Ai reads. */
    val described: Map<String, String> = linkedMapOf(
        "theme" to "PAPER (light) or INK (dark).",
        "look" to "Neue UI's look beyond light and dark: null, or \"material\" (a coloured, slowly moving pixel ground between light and dark); light and dark are theme, and Material writes theme as INK for older builds.",
        "scale" to "Interface scale: 0.875, 1, 1.125, 1.25, 1.5, 1.75 or 2.",
        "textScale" to "Text size apart from the interface: 1, 1.15 or 1.3; null is the device's default.",
        "contrast" to "\"standard\" or \"high\" (darker greys and lines).",
        "materialMotion" to "Material moves on this device; off, its ground holds one still frame.",
        "poolVisible" to "The card pool beside the deck is shown.",
        "inspectorVisible" to "The inspector (the card read large) is shown.",
        "poolWidth" to "The pool's width in dp (280–960).",
        "inspectorWidth" to "The inspector's width in dp (320–640).",
        "poolColumns" to "Cards per row in the pool (2–12); 0 fits them to the pane.",
        "filtersOpen" to "The pool's filters are open.",
        "foil" to "The foil on card faces: \"holo\", \"classic\" or \"off\".",
        "foilNames" to "How card names are drawn: \"foil\", \"outline\" or \"printed\".",
        "limitMarks" to "The 1 and 2 squares on Limited and Semi-Limited cards; off by default. A Forbidden card's 0 always shows.",
        "foilTilt" to "On a phone or tablet, the foil follows the device's tilt.",
        "sound" to "Sounds on.",
        "railPinned" to "The page rail stays out instead of folding away.",
        "hdArt" to "Download every card's full-size artwork in the background (about 2 GB).",
        "groupsPanel" to "The Groups panel beside the deck is open.",
        "extraVisible" to "The extra deck is shown under the main deck.",
        "sideVisible" to "The side deck is shown under the main deck.",
        "groupPalette" to "The palette groups are coloured from: prism, bauhaus, pastel, earth, ocean, neon or vintage.",
        "deckZoom" to "How large the desktop deck is drawn, as a share of the size that fills its column (0.4–1).",
        "groupGap" to "Gap between groups, as a multiple of the standard gap (0.4–3).",
        "groupArrangement" to "How groups lay out: AS_IS, FITTED or SEPARATE.",
        "slidesAutoplay" to "The Groups column's slides turn by themselves.",
        "autoSaveOn" to "Save the deck by itself a moment after every change.",
        "shotStyle" to "The deck's screenshot: \"picture\" or \"list\".",
        "sidingExtra" to "Siding shows the Extra Deck to side out from (offered only when the Side Deck holds Extra Deck cards).",
        "sidingGroups" to "Siding shows the deck to side from by its groups, the Main Deck in pieces outlined in each group's colour.",
        "sidingArrangement" to "How Siding's Main Deck stands while its groups are on: AS_IS (the deck's order in pieces), FITTED (bands of group blocks) or SEPARATE (each group on rows of its own).",
        "sidingTheirs" to "Siding shows How they side against you, the opponent's own plan, beside the deck to side from.",
        "sidingView" to "How Siding and its PDF guide show the cards a plan moves: \"art\" (a picture per copy) or \"list\" (names and counts).",
        "autoZen" to "In immersive mode, zen comes by itself after idle seconds.",
        "zenLabels" to "Each group's name is written on its piece in zen.",
        "defaultDeckId" to "The deck the builder opens with, by id; null opens the last saved.",
        "covers" to "The cards each deck is shown by in the library: {deckId: [passcodes, up to 3]}.",
        "arts" to "The artwork chosen for a card: {passcode: alternate passcode}.",
        "poolToSide" to "Right-click and Enter in the pool add to the side deck instead of the main.",
        "cardLists" to "Lists of cards kept for consideration: [{id, name, ids: [passcodes]}].",
        "poolList" to "The list the pool shows instead of every card, by id; null shows every card.",
        "activeList" to "The list a card goes onto with L, by id.",
        "orientation" to "Which way a phone's or tablet's screen may turn: portrait, landscape or auto; null is the device's default.",
        "phoneDockStop" to "Where the phone's pool dock rests: PEEK, HALF or FULL.",
        "phoneOverview" to "Fit the full deck on screen on this phone. Turn off to use the last enlarged size.",
        "phoneCardSize" to "Select a scrolling phone grid and its pool size. Choose STANDARD, LARGE or COMPACT. Turn on phoneOverview to fit the entire deck.",
        "ai.enabled" to "The assistant is on. Off hides every trace of it (and ends this conversation).",
        "ai.name" to "The assistant's name.",
        "ai.active" to "The connection in use, by id (see ai.connections in get_settings).",
        "ai.effort" to "How hard the model thinks where it can be told: \"\", low, medium, high, xhigh, max.",
        "ai.alwaysAllow" to "Deleting decks and webs runs without asking the person first.",
        "ai.tiers" to "What Ai may do on its own, by tier: write (changing decks, notes, settings, the table), outward (the web, YGOPRODeck, Yugipedia, Gemini) and destructive (deleting), each allow, ask (the person is asked first) or off. Reading the app is always allowed. The person sets it, never Ai.",
        "ai.panelOpen" to "The assistant's panel is open.",
        "ai.panelWidth" to "The assistant panel's width in dp (320–720).",
        "ai.tuneIntensity" to "How long and hard Fine Tuning goes: quick, standard or deep.",
        "ai.showReasoning" to "How the model's thinking shows in the chat: folded (first lines), open, or hidden.",
        "ai.voiceModel" to "The speech model the desktop transcribes the microphone with, on the computer: tiny.en (fast), base.en (standard), small.en (accurate) or base (any language).",
        "ai.speakReplies" to "Whether replies are spoken aloud: talk (in talk mode) or never.",
        "ai.speechRate" to "How fast replies are spoken aloud, 0.5 to 2; 1 is the voice's own pace.",
        "ai.persona" to "Who the assistant is: \"ai\", or \"chessy\" (the cat girl who took over, with her own face and voice).",
        "ai.catMode" to "Chessy's full cat voice in her replies (nya and all); off, only her greetings and reactions have it.",
        "ai.takeoverSound" to "Whether Chessy's takeover plays its sound (the horn, her chime, the glitches); off, it plays silent.",
        "ai.petSound" to "Whether Chessy's petting mode plays its sounds (her meows and purrs, the toys, the chimes); off, it is silent.",
        "ai.routes" to "Which model each kind of agent runs on — scouts and advisors: the panel's own (the default), Balanced, Best, Cheapest or the person's own routes, resolved against the provider's live list when a run starts. The person sets it, never Ai.",
        "ai.sleep" to "Sleep with Ai's own profile: the minutes it may run, a spending cap in dollars at list prices (0 none), its connection (\"\" the panel's), how hard it thinks, and whether it proposes merges and distils. The person sets it, never Ai; every op of a sleep still waits for the person's Keep.",
        "ai.sleepConnection" to "Sleep's connection on this device (\"\" the panel's): each device its own, never synced. The person sets it, never Ai.",
        "ai.routeConnections" to "Each kind of agent's connection on this device, by role: each device its own, never synced, while the routes' families and models travel. The person sets it, never Ai.",
        "ai.seminar" to "Seminars the person records on the desk: the language they speak in them (\"\" the speech model's own guess) and whether a seminar's sound is kept on this computer once it is written out (on by default).",
        "ai.factCheck" to "Whether each answer's claims about cards, rulings and numbers are checked against the card text once written, and corrected if wrong.",
        FORMAT to "What the builder plays, as its bar offers it: TCG, OCG or Genesys. Genesys turns genesys on and keeps the region TCG; TCG or OCG turns genesys off.",
        "legalAsOf" to "The day the builder checks legality on, yyyy-MM-dd: that day's Forbidden & Limited list and the cards released by then. \"\" is today.",
        "genesys" to "The builder checks Konami's Genesys format instead of the Forbidden & Limited list: points under a cap, TCG cards, no Link or Pendulum monsters.",
        "genesysCap" to "The Genesys points cap the builder checks against (10–1000); 100 unless an event sets another.",
        SEARCH_EFFECTS to "Card searches read the printed text as well as names.",
    )

    /**
     * Keys Ai may read but not set, or not see: where the window was, the tablet's
     * first-run note, fields read by nothing since older releases, and the saved
     * connections (Ai switches between them with ai.active, never edits them), and where
     * the device syncs to (set up by the person in Settings, never by Ai).
     */
    val INTERNAL = setOf(
        "window", "touchIntroSeen", "lensKeys", "extraSideVisible", "inspectorFolded",
        "ai.connections", "ai.introSeen",
        // Chessy (kai): how many replies have been finished, and whether her takeover has played, are the story's, not Ai's.
        "ai.uses", "ai.takeover", "ai.chessyGifts", "sync", "start", "present", "duel",
        // Ai World (1.0.97): whether Python runs on this computer is the person's decision alone, never Ai's.
        "world",
        // Recording (1.1.13): which camera and microphone open is the person's choice alone.
        "record",
        // The Lounge (docs/LOUNGE.md): opening this computer to friends over the internet is kai's decision alone, never Ai's.
        "lounge",
        // Gameplay Mapper's training (I.10, M.md §4.4): whether the helper runs the person's Python, which Python, and their own
        // plan are the person's alone — Ai reads the plan through train_status and never switches the helper on.
        "mapperTrain",
        // Material's tuning (MATERIAL.md §7, §11): its contrast is proved for kai's values; a change that spends the margin is kai's.
        "material",
        // The app's logo is no longer a setting (kai, 2026-12-08: the corner shows the page's title alone, and the app's icon
        // is Ai's): the stored field is kept and read, never offered or set.
        "logo",
        // Claude at your desk (Phase K, K.md §2 law 1): the operator's switches are the person's alone — Ai can neither set
        // nor read them as settings it may change, and no action or command turns them on.
        "operator",
        // The harness lab (docs/harness/LAB.md): its budget is kai's alone; Ai neither runs, reads nor grades a trial.
        "lab",
        // Study a course: which program the study runs as its browser is the person's alone — a page the study read must
        // never be able to name a program to run. The spending cap is gone (1.1.46); its field stays internal.
        "ai.courseBrowser", "ai.courseCap",
        // W.4d: whether Ai's own code may stand behind a number in the guide is the person's choice, never Ai's.
        "ai.codeProofs",
        // W.5a: whether the brain mines and tests patterns is the person's, never Ai's.
        "ai.brainInsights",
        "ai.brainRetrieval",
        // h2b: whether a study runs as a crew is the person's, never Ai's.
        "ai.studyAsCrew",
        // Cue cooling: whether the table reads Sleep's cold marks is the person's, never Ai's.
        "ai.sleepCueCooling",
        // Heavy Swarm (Phase X): whether a standing study runs on this desk is the person's alone, never Ai's.
        "ai.heavySwarm", "ai.swarmKeepAwake", "ai.swarmLoginStart",
        // What draws the window (docs/PERFORMANCE.md §1): one that cannot draw on this computer is a window that never
        // opens, so it is the person's alone (Settings › Diagnostics, or Claude at your desk for them), never Ai's.
        "renderer",
        // Giving memory back at rest (docs/PERFORMANCE.md §2.2j): measured on this computer and switched by the person in
        // Settings › Diagnostics (or Claude at your desk for them), never by Ai.
        "restGiveBack",
    )

    /**
     * Safeguards on Ai itself (1.0.97, the red team): Ai reads them but never sets them, or a page it read could talk
     * it into deleting without asking, or into no longer being checked. The person sets them in Settings.
     */
    val GUARDS = setOf("ai.alwaysAllow", "ai.factCheck", "ai.tiers", "ai.routes", "ai.sleep", "ai.sleepConnection", "ai.routeConnections",
        // Whether a seminar's sound is kept once written out (2026-12, the review): off, the next transcription deletes it.
        "ai.seminar")

    /** The settings as Ai reads them: each key's value, then what it does. */
    fun describe(prefs: NeuePreferences, format: String, searchEffects: Boolean): JsonObject {
        val flat = flatten(prefs)
        return buildJsonObject {
            described.forEach { (key, words) ->
                val value = when (key) {
                    FORMAT -> JsonPrimitive(format)
                    SEARCH_EFFECTS -> JsonPrimitive(searchEffects)
                    else -> flat[key] ?: return@forEach
                }
                put(key, buildJsonObject {
                    put("value", value)
                    put("means", words)
                })
            }
            // The connections by id and provider, never more, so ai.active can name one.
            put("ai.connections", JsonPrimitive(prefs.ai.connections.joinToString { "${it.id} (${it.provider}${it.model.takeIf(String::isNotBlank)?.let { m -> ", $m" } ?: ""})" }))
        }
    }

    /** The document's keys as `a` and `a.b`, values as JSON. */
    fun flatten(prefs: NeuePreferences): Map<String, JsonElement> {
        val root = json.encodeToJsonElement(NeuePreferences.serializer(), prefs).jsonObject
        return buildMap {
            root.forEach { (k, v) ->
                if (k == "ai" && v is JsonObject) v.forEach { (k2, v2) -> put("ai.$k2", v2) } else put(k, v)
            }
        }
    }

    /**
     * [prefs] with [key] set to [value], sanitised, or why not. [FORMAT] and
     * [SEARCH_EFFECTS] are not in the document; the app sets those itself.
     */
    fun set(prefs: NeuePreferences, key: String, value: JsonElement): Result<NeuePreferences> = runCatching {
        require(key in described && key != FORMAT && key != SEARCH_EFFECTS) {
            if (key in INTERNAL) "$key is not a setting Ai changes." else "There is no setting $key. get_settings lists them."
        }
        require(key !in GUARDS) { "$key is a safeguard on Ai itself: only the person changes it, in Settings." }
        val root = json.encodeToJsonElement(NeuePreferences.serializer(), prefs).jsonObject.toMutableMap()
        val coerced = coerce(root, key, value)
        if (key.startsWith("ai.")) {
            val ai = (root["ai"] as JsonObject).toMutableMap()
            ai[key.removePrefix("ai.")] = coerced
            root["ai"] = JsonObject(ai)
        } else {
            root[key] = coerced
        }
        val next = json.decodeFromJsonElement(NeuePreferences.serializer(), JsonObject(root)).sanitised()
        if (key == "phoneCardSize") return@runCatching next.copy(phoneOverview = false)
        // Material is written with the theme Dark, as Settings writes it, so a build from before it reads its nearest flat look.
        if (key == "look" && next.look == NeuePreferences.LOOK_MATERIAL) next.copy(theme = NeueTheme.INK) else next
    }.recoverCatching { e ->
        throw IllegalArgumentException(e.message?.takeIf { it.length < 300 } ?: "That value does not fit $key.")
    }

    /** A value in the shape the key already has: "true" for true, "1.25" for 1.25. */
    private fun coerce(root: Map<String, JsonElement>, key: String, value: JsonElement): JsonElement {
        val current = if (key.startsWith("ai.")) (root["ai"] as? JsonObject)?.get(key.removePrefix("ai.")) else root[key]
        val p = value as? JsonPrimitive ?: return value
        val cur = current as? JsonPrimitive ?: return value
        if (p.isString && !cur.isString) {
            val s = p.contentOrNull?.trim() ?: return value
            s.toBooleanStrictOrNull()?.let { return JsonPrimitive(it) }
            // In plain digits: another script's are no number a setting is written in (B50).
            if (s.all { it.code < 128 }) {
                s.toLongOrNull()?.let { return JsonPrimitive(it) }
                s.toDoubleOrNull()?.let { return JsonPrimitive(it) }
            }
            if (s == "null") return kotlinx.serialization.json.JsonNull
        }
        if (!p.isString && cur.isString && p !is kotlinx.serialization.json.JsonNull) return JsonPrimitive(p.content)
        return value
    }
}
