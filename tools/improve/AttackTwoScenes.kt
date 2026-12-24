package com.kaiharimoto.neue.tools

import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.prep.PrepDoc
import com.kaiharimoto.mastertool.core.prep.PrepEvent
import com.kaiharimoto.neue.tools.DeckToolScenes.BEGAN
import com.kaiharimoto.neue.tools.DeckToolScenes.banlists
import com.kaiharimoto.neue.tools.DeckToolScenes.call
import com.kaiharimoto.neue.tools.DeckToolScenes.chat
import com.kaiharimoto.neue.tools.DeckToolScenes.decks
import com.kaiharimoto.neue.tools.DeckToolScenes.webs

/** Odd things asked of the memory, the numbers, the meta and Prep: made by the reviewer. */
object AttackTwoScenes {
    private val odd = listOf("", " ", "\u0000", "\uD83C\uDFEE", "İstanbul ß ﬁ", "a\u2028b", "../../secrets/key", "[Tide] x", "- - -", "# head", "“”", "x".repeat(9_000))
    private val turns = listOf(ChatTurn.user("İİİİ Lantern İİİ \uD83C\uDFEE wins 12.5% of hands", at = BEGAN)) + listOf(
        ChatTurn(Role.ASSISTANT, listOf(Part.ToolUse("a", "calculate", input("expression" to "1/3"))), BEGAN),
        ChatTurn(Role.USER, listOf(Part.ToolResult("a", "calculate", "0.3333")), BEGAN),
    )
    private val broken = mapOf(
        "ai/USER.md" to "no title\n\n- One\n  carried on\n* Two\n\n- ",
        "ai/MEMORY.md" to "",
        "ai/guides/deck-lanterns.md" to "\uFEFF# Guide\r\n\r\n- Lines: 12.5% İ\r\n- Lines: 12.5% İ\r\n",
        "ai/evidence/deck-lanterns.json" to "{\"records\":",
        "ai/skills/Odd Name/SKILL.md" to "---\nname: \ndescription: x\n---\nbody",
        "ai/skills/plain/SKILL.md" to "no head at all",
        "ai/predictions.json" to "[1,2",
        "ai/guides/deck-tide.notes.json" to "nope",
    )
    private val memory = Scene(
        "memory attacked", decks, "deck-lanterns", session = chat(turns = turns), files = broken,
        calls = odd.flatMap { w ->
            listOf(
                call("memory", "action" to "add", "scope" to "user", "text" to w),
                call("memory", "action" to "replace", "scope" to "user", "old_text" to w, "text" to "z$w"),
                call("memory", "action" to "add", "scope" to "guide", "text" to w),
                call("memory_read", "scope" to "user", "query" to w),
                call("memory_read", "scope" to "guide", "label" to w),
                call("memory_read", "scope" to "deck", "id" to w),
                call("recall", "query" to w), call("recall", "query" to w, "scope" to "memory"), call("recall", "query" to w, "scope" to "all"),
                call("session_search", "query" to w), call("skill_view", "name" to w),
                call("skill_manage", "name" to w, "action" to "create", "body" to w, "description" to w),
                call("resolve_cards", "cards" to listOf(input("name" to w, "count" to -3))),
                call("calculate", "expression" to w), call("hand_odds", "cards" to listOf(w)), call("hand_odds", "condition" to w),
            )
        } + listOf(0, -1, 1, 3, Int.MAX_VALUE, Int.MIN_VALUE).flatMap { n ->
            listOf(
                call("memory_read", "scope" to "user", "from" to n, "count" to n), call("memory_read", "scope" to "user", "from" to 1, "count" to n),
                call("recall", "query" to "Lantern", "limit" to n), call("session_search", "query" to "İ", "limit" to n),
                call("express", "face" to "wink", "seconds" to n),
                call("hand_odds", "cards" to listOf("Lantern Warden"), "at_least" to n),
                call("hand_odds", "cards" to listOf("Lantern Warden"), "at_least" to 1, "and_cards" to listOf("Lantern Warden", "Lantern Keeper"), "and_at_least" to n),
                call("hand_odds", "condition" to "Lantern Warden>=$n"), call("hand_odds", "condition" to "Lantern Warden<$n"),
            )
        } + listOf(
            call("memory", "action" to "remove", "scope" to "guide", "old_text" to "12.5%"),
            call("memory", "action" to "add", "scope" to "guide", "text" to "Lines: 33.33% then 1 in 3, two thirds, 12.5% again and 99%."),
            call("memory", "action" to "add", "scope" to "guide", "text" to "Lines: one third, 33%."),
            call("skill_manage", "name" to "plain", "action" to "patch", "old_text" to "e", "new_text" to "EE"),
            call("skill_manage", "name" to "plain", "action" to "delete"),
            call("todo_write", "items" to listOf("[X] a", " [x]b", "[x", "é[x]", "ab", "\uD83C\uDFEE[x]", "")),
            call("calculate", "expression" to "(".repeat(300) + "1" + ")".repeat(300)), call("calculate", "expression" to "-".repeat(500) + "1"),
            call("calculate", "expression" to "2^2^2^2^2"), call("calculate", "expression" to "1e308*10"), call("calculate", "expression" to "choose(1000000,500000)"),
            call("hand_odds", "without" to List(9) { "Lantern Warden" }, "cards" to listOf("Lantern Keeper")),
            call("hand_odds", "with" to List(70) { "Lantern Warden" }, "cards" to listOf("Lantern Keeper")),
            call("hand_odds", "deck_size" to 5_000, "cards" to listOf("Lantern Keeper")), call("hand_odds", "deck_size" to -1, "cards" to listOf("Lantern Keeper")),
            call("hand_odds", "condition" to "any(any(Lantern Warden, Lantern Keeper), Tidecaller Nix)>=1 or Hollow Archive=0"),
            call("hand_odds", "condition" to "Lantern Warden>=1 & | Lantern Keeper>=1"), call("hand_odds", "condition" to "\"Lantern Warden>=1"),
            call("hand_odds", "condition" to "Lantern Warden>=99999999999"), call("hand_odds", "condition" to "(Lantern Warden>=1) & )("),
            call("context_status"), call("compact", "focus" to " "),
        ),
    )
    private val prep = Scene(
        "prep attacked", decks, "deck-lanterns", webs, session = chat(turns = turns), banlists = banlists, near = true, files = broken,
        prep = PrepDoc(events = listOf(PrepEvent("e", "E|vent\n", inDays(3), tier = 9, attendance = 2_000_000_000, webId = "web-1", deckId = "deck-lanterns", deadline = "x", checkIn = "", notes = "\n"), PrepEvent("e", "Twin", "2027-02-30", tier = 0, attendance = -4)), active = "gone"),
        calls = listOf(
            call("prep_state"), call("prep_state", "event_id" to "e"), call("prep_state", "event_id" to "gone"), call("expected_winrate", "event_id" to "e"), call("expected_winrate"),
            call("set_event", "name" to "|", "date" to "2028-02-29", "tier" to -9, "players" to -7, "decklist" to "Paper", "deadline" to "never", "notes" to "x\ny"),
            call("set_event", "date" to "2027-02-29"), call("set_event", "date" to "2027-2-9"), call("set_event", "date" to "+99999-01-01"), call("set_event", "event_id" to "e", "players" to Int.MAX_VALUE), call("prep_state"),
        ) + odd.filter { it.length < 100 }.flatMap { w -> listOf(call("log_game", "against" to w, "result" to w, "turn" to w, "reason" to w, "key_cards" to listOf(w, "Lantern Warden", "Lantern Warden"), "game" to 99, "minutes" to -5), call("matchup_matrix", "deck_id" to w), call("drill", "action" to "answer", "key" to w), call("predict", "about" to "round", "round" to 1, "chance" to 0.125, "words" to w, "event_id" to "e")) } +
            listOf(0.0, 1.0, 1.0000001, 100.0, 100.1, -0.0, -0.1, 0.005, 0.015, 0.145, 0.995).map { call("predict", "about" to "round", "round" to 2, "chance" to it, "event_id" to "e") } +
            listOf(call("matchup_matrix"), call("prep_state"), call("predict", "about" to "round", "round" to Int.MAX_VALUE, "chance" to 0.5, "event_id" to "e"), call("banlist", "date" to "0000-01-01"), call("banlist", "date" to "9999-12-31"), call("banlist", "date" to "2024-1-1"), call("banlist", "card" to "\uD83C\uDFEE"), call("banlist", "compare_to" to "9999-12-31"), call("analyze_deck"), call("analyze_deck", "deck_id" to "../x"), call("past_format", "date" to "0001-01-01"), call("past_format", "date" to "2021-02-29"), call("web_fetch", "url" to "http://127.0.0.1/"), call("web_fetch", "url" to "https://[::1]/"), call("web_fetch", "url" to "https://169.254.169.254/x"), call("web_fetch", "url" to "file:///etc/passwd")),
    )
    val all = listOf(memory, prep)
}
