package com.kaiharimoto.neue.tools

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.mastertool.core.duel.effects.CardScript
import com.kaiharimoto.mastertool.core.duel.effects.FxAsk
import com.kaiharimoto.mastertool.core.duel.effects.FxAsked
import com.kaiharimoto.mastertool.core.duel.effects.FxAsks
import com.kaiharimoto.mastertool.core.duel.effects.FxCodec
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.EndBoard
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishCodec
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishDoc
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.prefs.TierCeiling
import com.kaiharimoto.mastertool.core.prefs.TierPrefs
import com.kaiharimoto.mastertool.core.world.World
import com.kaiharimoto.mastertool.core.world.WorldCodec
import com.kaiharimoto.neue.tools.DeckToolScenes.BEGAN
import com.kaiharimoto.neue.tools.DeckToolScenes.badly
import com.kaiharimoto.neue.tools.DeckToolScenes.call
import com.kaiharimoto.neue.tools.DeckToolScenes.chat
import com.kaiharimoto.neue.tools.DeckToolScenes.id

/** What the effects' tools are asked: the library read, scripts written in a World and checked, cards offered, and targets named. */
object EffectsToolScenes {
    private val every = arrayOf("fx_state", "fx_check", "fx_request", "fx_target")
    private val allowed = NeuePreferences().let { it.copy(ai = it.ai.copy(alwaysAllow = true, tiers = TierPrefs(write = TierPrefs.ALLOW, outward = TierPrefs.ALLOW, destructive = TierPrefs.ALLOW))) }

    private fun path(n: Int) = "lib/effects/${id(n).value}.js"
    private val searches = """
        fx.card(${id(1).value}, {
          effects: [
            fx.trigger('e1', { label: 'Search', on: fx.on.normalSummoned(), opt: fx.opt.byName(),
              does: [ fx.add({ from: 'your deck', where: fx.all(fx.nameHas('Lantern'), fx.monster()) }) ] }),
          ],
        })
    """.trimIndent()
    private fun plain(n: Int, name: String) = "effects/${id(n).value}.json" to FxCodec.encode(CardScript(id(n).value, name = name))
    private fun ask(n: Int) = FxAsk(id(n).value, BEGAN, "effects", "fxr-old", "Lanterns' Starters", "deck-lanterns")
    private val asked = "effects/asked.json" to FxAsks.encode(FxAsked(asks = listOf(ask(1), ask(2), ask(4), ask(103))))
    private val kept = mapOf(plain(2, "Lantern Keeper"), plain(7, "Snare of Echoes"), asked)
    private val world = mapOf("world/w-fx/world.json" to WorldCodec.encode(World("w-fx", "Effects", null, BEGAN, BEGAN)))
    private val combos = "duel/combos/deck-lanterns.json" to """{"deckId":"deck-lanterns","combos":[{"name":"First light","needs":["Tidecaller Nix"],"steps":["Discard Tidecaller Nix","ns Lantern Warden"]},{"name":"Second light","needs":["Gate Runner"],"steps":[]}]}"""

    private fun on(name: String, files: Map<String, String> = kept, open: String? = "deck-lanterns", settings: NeuePreferences = allowed, session: AiSession = chat(), profile: RunProfile? = null, calls: List<Call>) =
        Scene(name, DeckToolScenes.decks, open, settings = settings, session = session, files = files, profile = profile, calls = calls)

    private fun inWorld() = allowed.let { it.copy(world = it.world.copy(open = "w-fx", typing = 100_000)) }
    private val warden = arrayOf<Pair<String, Any?>>("path" to path(1))
    private fun write(n: Int, text: String) = call("world_write", "path" to path(n), "text" to text)

    private val none = on("words that are none", emptyMap(), calls = misshapen(*every) + every.flatMap { badly(it) } + listOf(
        call("fx_state", "card" to "Lantern Warden"), call("fx_state", "deck_id" to "open"), call("fx_state", "deck_id" to "deck-none"), call("fx_state", "card" to "Lantrn Wardn"), call("fx_check", "card" to "Lantern Warden"), call("fx_check", "card" to "nobody at all"),
    ))
    private val reading = on("a library read", kept + ("effects/${id(6).value}.json" to "{") + ("effects/${id(14).value}.js" to "throw new Error('Not finished yet')"), calls = listOf(
        call("fx_state"), call("fx_state", "card" to "Lantern Keeper"), call("fx_state", "card" to "Snare of Echoes"), call("fx_state", "card" to "Quiet Harbour"), call("fx_state", "card" to "Ash of Lanterns"), call("fx_state", "card" to "Dawn Token"), call("fx_state", "card" to "${id(103).value}"),
        call("fx_state", "deck_id" to "deck-lanterns"), call("fx_state", "deck_id" to "OPEN"), call("fx_state", "deck_id" to "deck-tide"), call("fx_check", "card" to "Ash of Lanterns"), call("fx_check", "card" to "Lantern Keeper"), call("fx_state"),
    ))
    private val writing = listOf(
        write(1, searches), call("fx_check", "card" to "Lantern Warden"), call("fx_state", "card" to "Lantern Warden"), call("world_read", *warden), call("fx_check", "card" to "${id(1).value}"),
        write(6, "fx.card(${id(6).value}, {})"), write(103, "fx.card(${id(103).value}, {})"), write(4, "fx.card(${id(4).value}, { effects: [ fx.trigger('e1', {}) ] }); throw new Error('Later')"), call("fx_check", "card" to "Tidecaller Nix"), write(4, "fx.card(${id(1).value}, {})"), write(4, "fx.card(${id(4).value}, {})"),
        call("world_write", *warden, "edits" to listOf(input("find" to "Search", "replace" to "Seek"))), call("world_write", "path" to "lib/effects/asked.json", "text" to "{}"), call("world_write", "path" to "lib/effects/_shared.js", "text" to "// shared"),
        call("world_state"), call("fx_state"), call("world_write", *warden, "delete" to true), call("fx_state", "card" to "Lantern Warden"), call("fx_check", "card" to "Lantern Warden"),
    )
    private val offering = on("cards offered", kept + combos, calls = listOf(
        call("fx_request", "cards" to listOf("Lantern Warden")), call("fx_request", "cards" to listOf("Lantern Warden", "Lantern Keeper", "nobody at all", "${id(103).value}", "Dawn Token")), call("fx_request", "cards" to listOf("nobody at all", "Lantrn Wardn")), call("fx_request", "cards" to listOf("Lantern Keeper")),
        call("fx_request", "deck_id" to "open"), call("fx_request", "deck_id" to "deck-lanterns", "scope" to "engine"), call("fx_request", "scope" to "group", "name" to "starters"), call("fx_request", "scope" to "group", "name" to "all"), call("fx_request", "scope" to "group"), call("fx_request", "scope" to "group", "name" to "none"),
        call("fx_request", "scope" to "combo", "name" to "FIRST LIGHT"), call("fx_request", "scope" to "combo", "name" to "second"), call("fx_request", "scope" to "combo", "name" to "third"), call("fx_request", "scope" to "suggested"), call("fx_request", "scope" to "Suggested", "deck_id" to "deck-tide"),
        call("fx_request", "deck_id" to "deck-tide"), call("fx_request", "deck_id" to "deck-tide", "scope" to "group", "name" to "x"), call("fx_request", "deck_id" to "deck-tide", "scope" to "combo", "name" to "x"), call("fx_request", "deck_id" to "deck-tide", "cards" to listOf("Quiet Harbour")), call("fx_request", "deck_id" to "deck-none"),
        call("fx_request", "scope" to "something else"), call("fx_request", "cards" to listOf("Quiet Harbour"), "scope" to "group", "name" to "Walls"), call("fx_request", "cards" to listOf("Quiet Harbour"), "deck_id" to "open", "scope" to "group", "name" to "Starters"),
    ))
    private val controls = listOf(input("t" to "controls", "where" to input("t" to "name", "card" to id(8).value), "n" to 1))
    private val targets = listOf(
        call("fx_target"), call("fx_target", "name" to "Colossus", "all" to controls), call("fx_target", "name" to " colossus ", "all" to controls + input("t" to "set", "n" to 2)), call("fx_target"), call("fx_target", "name" to "Warden", "all" to listOf(input("t" to "gy", "where" to input("t" to "name", "card" to id(1).value)))),
        call("fx_target", "name" to "By text", "all" to """[{"t":"interruptions","n":2},{"t":"holds","where":{"t":"name-has","word":"Lantern"}}]"""), call("fx_target", "name" to "Bad", "all" to "[{"), call("fx_target", "name" to "Bad", "all" to emptyList<Any>()), call("fx_target", "name" to "Bad"), call("fx_target", "all" to controls),
        call("fx_target", "name" to "Newer", "all" to listOf(input("t" to "hologram", "n" to 1))), call("fx_target", "name" to "Odd", "all" to 7), call("fx_target", "name" to "mine", "all" to controls), call("fx_target", "remove" to "Mine"), call("fx_target", "remove" to "nothing"), call("fx_target", "remove" to "COLOSSUS"), call("fx_target", "remove" to "Colossus"),
        call("fx_target", "deck_id" to "deck-tide"), call("fx_target", "deck_id" to "deck-tide", "remove" to "x"), call("fx_target", "deck_id" to "deck-tide", "name" to "Runner", "all" to listOf(input("t" to "any-of", "any" to listOf(input("t" to "set"), input("t" to "banished", "n" to 3))))), call("fx_target", "deck_id" to "deck-none"), call("fx_target"),
    )
    private val gold = "effects/${GoldfishCodec.path("deck-lanterns")}" to GoldfishCodec.encode(GoldfishDoc(deck = "deck-lanterns", targets = listOf(EndBoard("t-1", "Mine", "deck-lanterns"))))

    private fun profile(write: String, budget: Int = 0, asks: String = RunProfile.WAIT) =
        RunProfile(tiers = TierCeiling(write = TierPrefs.ALLOW, outward = TierPrefs.ALLOW, destructive = TierPrefs.ALLOW), scope = listOf("*"), writeEffects = write, effectsBudget = budget, asks = asks)
    private fun crew(name: String, profile: RunProfile?, calls: List<Call>) = on("a crew: $name", profile = profile, calls = calls)
    private val agent = By.Agent("worker", crew = "conv-1")
    private val twice = listOf(call("fx_request", "cards" to listOf("Quiet Harbour", "Tidecaller Nix"), by = agent), call("fx_request", "cards" to listOf("Quiet Harbour", "Ash of Lanterns", "Hollow Archive"), by = agent), call("fx_request", "cards" to listOf("Lantern Keeper"), by = agent), call("fx_request", "cards" to listOf("nobody at all"), by = agent))

    val scenes = listOf(
        none, reading, offering,
        on("scripts written", kept + world, settings = inWorld(), calls = writing),
        on("scripts written in an effects session", kept + world, settings = inWorld(), session = chat(AiSession.MODE_EFFECTS), calls = writing.take(6)),
        on("targets named", kept + gold, calls = targets), on("no deck saved", open = null, calls = listOf(call("fx_target"), call("fx_target", "deck_id" to "open"), call("fx_request", "deck_id" to "open"), call("fx_request", "scope" to "suggested"), call("fx_state", "deck_id" to "open"))),
        crew("effects off", profile(TierPrefs.OFF), twice), crew("effects within a budget", profile(TierPrefs.ALLOW, 2), twice), crew("no budget", profile(TierPrefs.ALLOW), twice), crew("no profile", null, twice),
    )
}
