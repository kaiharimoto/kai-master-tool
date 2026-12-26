//! The Kotlin lines Ai at the duel's table is read from, held to the Kotlin source (R7.3f). They are in `:table` and `:neue`, where
//! no lane can call them: `neue_pages::pages::duel::{at_table, answering, log, seat_dialog}` and `neue_pages::ai::at_table` are the
//! port, held by `neue-app/src/table_tests.rs`, which plays a duel through the window over a made-up model. When one of these
//! lines changes, this fails, and the port, its tests and the pin change together.

use std::fs;
use std::path::PathBuf;

/// What was ported from it, a Kotlin file, and the lines of it the port depends on.
const PINS: &[(&str, &str, &[&str])] = &[
    (
        "neue_pages::pages::duel::at_table (what a cue is, what it tells Ai, and Ai woken on its watches)",
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/duel/DuelAi.kt",
        &[
            "if (cueAi(h, Cue.YOUR_MOVE)) h.duel.aiAskedTurn = g.state.turn",
            "SAY(\"\", \"They said this to you at the table. Answer briefly; move only if they ask you to.\"),",
            "YOUR_MOVE(\"Your move\", \"Your move: respond to what they did, or play your turn with duel_act. Stop where they could respond.\"),",
            "CATCH_UP(\"Catch up\", \"Read what they did. If a move of theirs is unclear, or could have been an activation you would answer, ask with ask_user. Move nothing yet.\"),",
            "NO_RESPONSE(\"No response\", \"They do not respond to your last move. Go on.\"),",
            "DONE(\"Done responding\", \"They responded on the table: their moves are above. Go on from there, resolving the chain as it now stands.\"),",
            "PASS(\"Over to you\", \"They activated something and pass priority to you: respond with a chain link, or say you do not and let them resolve it.\"),",
            "aiSeat = if (sits) (if (solo) 0 else d.aiSeat) else null,",
            "val sits = !net && h.neue.prefs.ai.enabled && (d.aiPlays || duels.aiSession != null || duels.aiActing)",
            "h.searchSeat.opponent?.takeIf { it.duel == g.header.id }?.let { return it.deckId }",
            "if (h.neue.prefs.duel.aiKnowledge != DuelBrief.FULL) return null",
            "val key = mine.deckId + (theirs?.let { \"+full:${it.deckId}\" } ?: \"\")",
            "val theirs = g.header.seats.getOrNull(1 - seat)?.takeIf { !g.state.solo && d.aiKnowledge == DuelBrief.FULL && it.deckId != null && it.deckId != mine.deckId }",
            "return MemoryBudget.pick(entries, DuelGuide.GUIDE_BUDGET, kind = MemoryKind.GUIDE, scope = \"guide\").lines()",
            "internal fun aiAtTable(h: NeueHolders): Boolean = h.neue.prefs.ai.enabled && h.duel.role == null && h.duel.game != null",
            "duels.queuedCue = cue.name to words",
            "h.neue.note = Note(\"${h.ai.name} will read that when it finishes.\")",
            "val said = words.ifBlank { cue.shown }.ifBlank { \"(the table)\" }",
            "duels.aiResponding = false",
            "val takenBack = (duels.aiRead ?: 0) > g.cursor",
            "val from = (duels.aiRead ?: g.floor).coerceIn(0, g.cursor)",
            ".filterNot { it.chat && it.text.endsWith(said) }",
            "DuelBrief.FULL -> \"full knowledge\"",
            "DuelBrief.AUTO -> \"auto knowledge (duel_peek only if a hidden card would change your play)\"",
            "else -> \"your seat's knowledge only\"",
            "add(\"At the duel table: you are ${DuelWords.seatLabel(s, seat)}, with $knows. Turn ${s.turn}, ${DuelWords.seatLabel(s, s.active)} to play, ${s.phase.label} Phase.\")",
            "add(TurnStart.FOR_AI)",
            "add(\"Your turn's draw is not made yet; the table makes it — wait for it, then move on through the phases yourself.\")",
            "if (takenBack || duels.aiTookBack) add(\"Moves were taken back since you last read: the table below is how it stands now.\")",
            "if (lines.isEmpty()) add(\"Nothing new on the table since you last read.\")",
            "add(\"What happened on the table since you last read (entries $from–${g.cursor - 1}), as your seat saw it:\")",
            "addAll(lines.takeLast(60))",
            "add(\"The table now, as your seat sees it (duel_state only if you need it again):\")",
            "DuelGuide.playbook(book, DuelPosition.of(s, seat, viewer, duels.catalog, against = knownOpponent(h, seat)), by = by).takeIf { it.isNotBlank() }?.let(::add)",
            "if (watches.isEmpty()) \"Your watches: none. Leave one with duel_watch for each response your hand or set cards hold.\"",
            "else \"Your watches (private):\\n\" + watches.joinToString(\"\\n\") { \"- \" + DuelTriggers.describe(it) },",
            "\"- watch #${hit.watch.id} (${hit.watch.on.joinToString(\", \")}${hit.watch.note.takeIf { it.isNotBlank() }?.let { \" — $it\" } ?: \"\"}) fired on: ${hit.happening.words}\"",
            "append(\"Your watches fired:\\n$what\\n\")",
            "if (held != null) append(\"They are about to leave the ${g.state.phase.label} Phase and wait on you; when you finish, the phase moves on. \")",
            "else append(\"They wait on you before their next move. \")",
            "\"Respond now only if it is worth it: your chain link or move with duel_act, your seat only. If you let it pass, write nothing \" +",
            "\"at all — no words — and end. Decide quickly. Then keep your watches true to your hand with duel_watch (clear the ones you spent).\",",
            "val said = \"(trigger) \" + hits.joinToString(\"; \") { it.happening.kind.words }",
            "duels.aiAnswering = true",
            "index.byName(name)?.let { c -> \"#\" + CardIdentity.canonical(c.id, index::byId).value } ?: name.trim().lowercase()",
            "val cold = if (h.ai.prefs.sleepCueCooling) SleepCodec.marks(h.ai.files.read(SleepPaths.marks(book.deckId)))?.cold.orEmpty() else emptySet()",
        ],
    ),
    (
        "neue_pages::pages::duel::seat_dialog (Ai's own rows)",
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/duel/DuelAi.kt",
        &[
            "Labelled(\"May move your cards too\") {",
            "Words(if (d.aiBothSeats) \"${h.ai.name} may move either seat's cards, when you ask it to.\" else \"${h.ai.name} moves only its own seat's cards; on your turn it asks you to move the phase on.\", quiet = true)",
            "Words(if (d.aiTriggers) \"${h.ai.name} leaves watches for what its hand could answer — a Summon, an activation, leaving a phase — and the table wakes it on those alone; your move waits for its answer.\"",
            "else \"${h.ai.name} reads the table only when you cue it.\", quiet = true)",
            "Words(\"Watching for ${com.kaiharimoto.mastertool.core.duel.ai.DuelTriggers.kindsWords(live).lowercase()}\", Modifier.weight(1f))",
            "Action(\"Clear\", { duels.unwatch(null) })",
            "else Action(\"Play this turn, ${h.ai.name}\", { duels.combosOpen = false; askAiToPlay(h) }, Modifier.flushStart(), primary = true)",
        ],
    ),
    (
        "neue_pages::pages::duel::log (the foot that hands Ai a cue) and at_table (what a key, a line and a digit do)",
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/duel/DuelAiCues.kt",
        &[
            "Box(Modifier.fillMaxWidth().padding(8.dp)) { QuestionCard(ai, q, numbered = true) }",
            "if (h.neue.prefs.duel.aiThinking && h.neue.prefs.duel.aiTriggers && live.isNotEmpty() && !duels.aiAnswering) {",
            "\"${ai.name} is watching for ${com.kaiharimoto.mastertool.core.duel.ai.DuelTriggers.kindsWords(live).lowercase()}\",",
            "if (duels.held != null) \"${ai.name} may respond before the phase moves on\" else \"${ai.name} may respond: your move waits\",",
            "Tip(\"Go on without ${ai.name}'s answer\", kbd = answer, above = true) {",
            "Words(ai.working ?: ai.status ?: \"${ai.name} is thinking\", Modifier.weight(1f), maxLines = 1)",
            "Tip(\"Stop ${ai.name} where it is\", kbd = cueKey(DeskAction.DISMISS), above = true) {",
            "Words(\"Respond on the table, then:\", Modifier.weight(1f), maxLines = 1)",
            "Tip(\"Tell ${ai.name} you have responded\", kbd = answer, above = true) {",
            "Tip(\"Let ${ai.name}'s link resolve\", kbd = answer, above = true) {",
            "Tip(\"Pass priority to ${ai.name}\", kbd = answer, above = true) {",
            "Words(\"or keep acting: you hold priority\", Modifier.weight(1f), quiet = true, maxLines = 1)",
            "Tip(\"${ai.name} responds, or plays its turn\", kbd = answer, above = true) {",
            "Tip(\"${ai.name} reads what you did and asks; it moves nothing\", kbd = cueKey(DeskAction.DUEL_AI_CATCH_UP), above = true) {",
            "return aiAtTable(h) && session.mode == AiSession.MODE_DUEL && session.id == h.duel.aiSession",
            "waiting = duels.aiAnswering || duels.held != null,",
            "running = h.ai.running && duelTalking(h),",
            "AiCue.DONE -> { duels.say(Cue.DONE.shown); cueAi(h, Cue.DONE) }",
            "AiCue.PASS -> { duels.say(Cue.PASS.shown); cueAi(h, Cue.PASS) }",
            "u.arg == DuelCommand.CUE_CATCH_UP -> catchUp(h)",
            "u.arg == DuelCommand.CUE_RESPOND -> h.duel.aiResponding = true",
            "val option = q.options.getOrNull(n - 1) ?: return false",
            "if (!duelTalking(h) || !q.multiple || q.picked.isEmpty()) return false",
        ],
    ),
    (
        "neue_pages::pages::duel::answering (the person's moves held to Ai's watches)",
        "app/table/src/commonMain/kotlin/com/kaiharimoto/neue/duel/DuelAiWatch.kt",
        &[
            "val alive = DuelTriggers.alive(watches, turn)",
            "val waitingOnAi: Boolean get() = aiAnswering || held != null || fired.isNotEmpty()",
            "val gone = hits.filter { it.watch.once }.map { it.watch }",
            "fired = fired + hits",
            "val moved = g.cursor < h.cursor || g.played.drop(h.cursor).any { !it.action.social }",
            "d.problem = \"Ai responded — move the phase on again once the chain is done.\"",
            "d.opener.autoTurn = null",
            "var aiActing = false",
            "if (h.spent.isNotEmpty()) watches = watches + h.spent.filter { w -> watches.none { it.id == w.id } }",
            "if (aiAnswering) stopAi?.invoke()",
        ],
    ),
    (
        "neue_pages::pages::duel::at_table::mind (the page's one ordered effect)",
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/duel/DuelPage.kt",
        &[
            "val watching = aiAtTable(h) && prefs.aiTriggers && live?.state?.solo == false && duels.replay == null && !search",
            "if (duels.watchSeat != null && duels.watchSeat != prefs.aiSeat) duels.forgetTriggers()",
            "val aiRolls = if (aiAtTable(h) && prefs.aiPlays && live?.state?.solo == false) prefs.aiSeat else null",
            "duels.aiEngaged = aiAtTable(h) && live?.state?.solo == false && (prefs.aiPlays || duels.aiSession != null)",
            "LaunchedEffect(duels.fired, duels.queuedCue, h.ai.running, watching, live?.state?.turn, live?.state?.active, prefs.aiPlays, duels.aiAnswering, duels.held, duels.spectating, duels.aiWatch.putBack) {",
            "if (h.ai.running) return@LaunchedEffect",
            "if (duels.spectating) return@LaunchedEffect",
            "if (duels.aiAnswering || (!watching && duels.held != null)) duels.dontWait()",
            "if (!watching && duels.fired.isNotEmpty()) duels.fired = emptyList()",
            "watching && duels.fired.isNotEmpty() -> cueTriggered(h)",
            "duels.queuedCue != null -> cueQueued(h)",
            "duels.aiAskedTurn != g.state.turn && duels.replay == null && !duels.waitingOnAi && !duels.opening &&",
        ],
    ),
    (
        "neue_pages::ai::state (a cue sent in the duel's own conversation)",
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/ai/AiState.kt",
        &[
            "val current = (if (fresh) null else session?.takeIf { it.connection == connection.id && it.mode == AiSession.MODE_DUEL && (sessionId == null || it.id == sessionId) })",
            "?: sessionId?.takeUnless { fresh }?.let { id -> stored(id)?.takeIf { it.connection == connection.id && it.mode == AiSession.MODE_DUEL } }?.also { session = it }",
            "?: begin(connection, AiSession.MODE_DUEL)",
            "val guideBlock = guide?.takeIf { it.first != current.guideShown }?.second?.invoke()?.takeIf { it.isNotBlank() }",
            "val block = PromptBuilder.context(listOfNotNull(guideBlock) + context + host.situation(duel = true), null, null, false)",
            "val next = current.copy(turns = current.turns + turn, updatedAt = System.currentTimeMillis(), guideShown = guide?.first ?: current.guideShown).titled()",
        ],
    ),
    (
        "neue_pages::pages::duel::log and neue_pages::ai::at_table (Ai's words in the duel's log)",
        "app/table/src/commonMain/kotlin/com/kaiharimoto/neue/duel/DuelLog.kt",
        &[
            "val spokenOf = (duels.game ?: game).state",
            "val secret = remember(spokenOf, aiSeat, duels.catalog) { Secrets.redactor(spokenOf, 1 - aiSeat, aiSeat, duels.catalog).let { it.names to it.over } }",
            "if (talk.isEmpty()) table else (table + talk).sortedBy { it.at }",
            "Action(\"Thinking\", { h.updateDuelPrefs { it.copy(aiThinking = !thinking) } }, toggled = thinking, caption = if (thinking) \"Hide its thinking\" else \"Show its thinking\")",
            "Action(\"New topic\", { duels.newTopic() }, caption = \"Start a new conversation with ${ai?.name}\")",
            "seated && ai != null -> \"Say something to ${ai.name} · / for a command · Enter\"",
            "if (r.changed && thinking) add(LogLine.AiThought(\"Private — as written: $text\", at))",
            "if (thinking) turn.toolResults.forEach { add(LogLine.AiDid(it.summary.ifBlank { it.name }, it.isError, at)) }",
            "turn.personWords.forEach { add(LogLine.Said(it, at)) }",
            "if (ai != null && live && ai.streaming.isNotEmpty()) item { Box(Modifier.padding(horizontal = 12.dp, vertical = 6.dp)) { ai.Reply(redactor.arriving(ai.streaming), live = true) } }",
        ],
    ),
    (
        "neue_pages::pages::duel::wiring (Y, Shift Y, Esc and the digits where Ai sits)",
        "app/table/src/commonMain/kotlin/com/kaiharimoto/neue/duel/DuelWiring.kt",
        &[
            "cue == AiCue.BUSY -> h.note(\"${ai.name} is thinking. Esc stops it.\")",
            "else -> h.note(\"Catch up is for when nothing is open: ${ai.name} waits on your answer first.\")",
            "if (digit != null && !placing && h.ai?.answerDigit(digit) == true) return",
            "h.ai?.stopAtTable() == true -> if (d.playing) d.stopRequested = true",
            "if (h.ai?.answerPicked() != true) h.duel.chatFocus++",
            "DeskAction.DUEL_ZONE_EMZ_LEFT to 6,",
        ],
    ),
    (
        "neue_pages::pages::duel::answering (another duel ends what was Ai's of the last)",
        "app/table/src/commonMain/kotlin/com/kaiharimoto/neue/duel/DuelAiWatch.kt",
        &["if (!byAi) endAnswer?.invoke()", "d.aiAskedTurn = -1"],
    ),
    (
        "neue_pages::pages::duel::at_table::mind (whose answer ends)",
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/NeueHolders.kt",
        &[
            "val answers = d.aiSession?.let { id -> ai.running && ai.session?.let { it.id == id && it.mode == AiSession.MODE_DUEL } == true } == true",
            "if (answers) ai.stop()",
        ],
    ),
    (
        "neue_pages::ai::state::checks_the_last, neue_ai::helper and neue-app's talk (an answer looked at, and put right once)",
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/ai/AiHelpers.kt",
        &[
            "if (correcting) {",
            "val table = s.mode == AiSession.MODE_DUEL && duelAsked",
            "if (s.mode != AiSession.MODE_CHAT && !table) return",
            "if (at < 0 || s.checks.any { it.turn == at }) return",
            "if (model.runsOwnLoop) return",
            "if (claims.isEmpty()) return@launch",
            "val now = session?.takeIf { it.id == s.id } ?: return@launch",
            "val next = now.copy(checks = now.checks + check, usage = now.usage + spent)",
            "if (check.wrong.isNotEmpty() && !running) {",
            "respond(corrected, connection, correction = true)",
        ],
    ),
    (
        "neue_pages::ai::state (when an answer is looked at)",
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/ai/AiRun.kt",
        &["} else if (problem == null && !wasStopped && pendingCompact == null) {"],
    ),
    (
        "neue_pages::ai::panel (what it says while it looks)",
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/ai/AiChat.kt",
        &["ai.checking && !ai.running -> \"Checking its answer against the card text\""],
    ),
    (
        "neue_core::duel::turn_start::FOR_AI (what every cue tells Ai while the table draws)",
        "app/core/src/commonMain/kotlin/com/kaiharimoto/mastertool/core/duel/TurnStart.kt",
        &[
            "\"The table draws for each turn's player at this table: after End Turn it draws one card for the player whose turn begins \" +",
            "\"(never on turn 1) and leaves the turn in the Draw Phase. On your turn your draw is done for you \u{2014} never `draw` for it \u{2014} \" +",
            "\"and you move on through the Standby Phase to Main Phase 1 yourself, as a player does.\"",
        ],
    ),
];

#[test]
fn the_kotlin_lines_ai_at_the_table_is_read_from_are_still_there() {
    let repository = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let mut held = 0;
    for (port, file, lines) in PINS {
        let source = fs::read_to_string(repository.join(file)).unwrap_or_else(|error| {
            panic!("{file} cannot be read ({error}). {port} was read from it: find where it went and pin it here.")
        });
        for line in *lines {
            assert!(
                source.contains(line),
                "{file} no longer holds\n    {line}\nChange {port} and its tests to match the new Kotlin, then pin the new line here."
            );
            held += 1;
        }
    }
    assert!(held >= 138, "pinned lines were lost: {held}");
}
