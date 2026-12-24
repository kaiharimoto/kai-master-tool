//! The Kotlin lines hearing and sounding were read from (R7.12), held to the Kotlin source.
//!
//! The devices are `:neue`'s, which no lane can call: `neue-sound`, `neue-devices` and `neue-android` follow `Voice`, `Mic` and
//! `Speaker` there and are tried on made-up devices. When Kotlin's rules change, this fails: port the change, then pin the new
//! line here.

use std::fs;
use std::path::PathBuf;

const PLATFORM: &str = "kotlin/com/kaiharimoto/neue/platform";

/// A source set, a file of it, and the lines of it the port depends on.
const PINS: &[(&str, &str, &[&str])] = &[
    (
        "sharedMain",
        "Mic.kt",
        &[
            "if (before != null && before.owner == SEMINAR && owner != SEMINAR) {",
            "if (before != null && before.owner != owner) before.onLost()",
            "withTimeoutOrNull(WAIT_MS) { before.job.cancelAndJoin() } ?: before.job.cancel()",
            "private const val WAIT_MS = 400L",
        ],
    ),
    (
        "sharedMain",
        "Voice.kt",
        &[
            "data class Level(val rms: Float) : Heard",
            "data class Partial(val text: String) : Heard",
            "data object Transcribing : Heard",
            "data class Final(val text: String) : Heard",
            "data class Failed(val reason: String) : Heard",
            "fun listen(model: VoiceModel, hints: String, command: Boolean = false): Flow<Heard>",
        ],
    ),
    (
        "sharedMain",
        "Speaker.kt",
        &[
            "fun play(pcm: ShortArray, rate: Int, from: Int): Playing?",
            "fun stream(rate: Int, fill: (ShortArray) -> Unit): Playing?",
        ],
    ),
    (
        "jvmMain",
        "Voice.jvm.kt",
        &[
            r#"private fun fileOf(model: VoiceModel) = File(Platform.dataDir, "voice/${model.file}")"#,
            "fileOf(model).let { !it.isFile || it.length() != model.bytes }",
            r#"error("The download was refused (${response.statusCode()}).")"#,
            r#"error("The download came out damaged; try again.")"#,
            r#"error("The model could not be put in place.")"#,
            "transcribe(fileOf(model), model == VoiceModel.BASE, samples, hints, command)",
            "nThreads = Runtime.getRuntime().availableProcessors().coerceIn(1, 8)",
            "nThreads = (Runtime.getRuntime().availableProcessors() / 2).coerceIn(1, 4)",
            "if (hints.isNotBlank()) initialPrompt = hints",
            "if (anyLanguage) language = code.ifBlank { \"auto\" }",
            "speaks(anyLanguage, language)",
            "suppressNonSpeechTokens = true",
            "singleSegment = true",
            "audioCtx = CommandTuning.audioCtx(seconds)",
            "Heard.Failed(\"No microphone could be opened. Check that one is plugged in, and that this app may use it.\")",
            "val gate = if (command) SpeechGate.pushToTalk() else SpeechGate()",
            "val slice = ByteArray(Pcm.RATE / 10 * 2) // 100 ms",
            "if (gate.state == SpeechGate.State.DONE_NOTHING || loudest < SpeechGate.FLOOR) {",
            "if (loudest < 0.002f) \"The microphone heard nothing at all. It may be muted, or the system may not let this app use it (on Windows: Settings → Privacy → Microphone; on a Mac: System Settings → Privacy & Security → Microphone).\"",
            "if (voiced < CommandClip.VOICED_LEAST) {",
            r#"emit(Heard.Failed("The speech model failed: ${it.message ?: it::class.simpleName}"))"#,
            "val text = if (command) CommandClip.unrepeat(written) else written",
            "CommandClip.isNothing(text) || CommandClip.echoes(text, hints, voiced, DuelSpeech.WORDS) else Hints.isNothing(text)",
            "transcribe(fileOf(model), model == VoiceModel.BASE, FloatArray(Pcm.RATE / 2), \"\", command = true)",
            r#"listOf("say", "-r", (185 * rate).toInt().toString(), text)"#,
            "val speed = ((rate - 1f) * 10f).toInt().coerceIn(-10, 10)",
            r#"listOf("spd-say", "--wait", "-r", ((rate - 1f) * 60).toInt().coerceIn(-100, 100).toString(), text)"#,
            r#"listOf("espeak-ng", "-s", (175 * rate).toInt().toString(), text)"#,
            r#"listOf("espeak", "-s", (175 * rate).toInt().toString(), text)"#,
        ],
    ),
    ("jvmMain", "Speaker.jvm.kt", &["if (from >= pcm.size) return null", "val chunk = ShortArray(256)"]),
    (
        "androidMain",
        "Voice.android.kt",
        &[
            r#""The microphone was not allowed. Allow it in the app's settings to speak " + (if (command) "commands." else "to Ai.")"#,
            "trySend(Heard.Level(((rmsdB + 2f) / 12f).coerceIn(0f, 1f) * 0.3f))",
            "SpeechRecognizer.ERROR_NO_MATCH, SpeechRecognizer.ERROR_SPEECH_TIMEOUT -> \"Nothing was said.\"",
            "\"The recogniser needs the network, and could not reach it.\"",
            "\"The recogniser is busy; try again.\"",
            r#"else -> "The recogniser stopped ($error).""#,
            "val nothing = if (command) CommandClip.isNothing(text) else Hints.isNothing(text)",
            r#"ArrayList(hints.split(", ").take(100))"#,
            "putExtra(RecognizerIntent.EXTRA_SPEECH_INPUT_COMPLETE_SILENCE_LENGTH_MILLIS, 6_000L)",
            "putExtra(RecognizerIntent.EXTRA_PREFER_OFFLINE, true)",
            "engine.speak(text, TextToSpeech.QUEUE_FLUSH, null, id)",
        ],
    ),
];

/// What a page does with them: a file of the app's, and the lines of it the port depends on.
const PAGES: &[(&str, &[&str])] = &[
    (
        "ai/AiVoice.kt",
        &[
            r#"if (hearing || transcribing) Voice.stopListening() else listen(send = false)"#,
            r#"if (hearing || transcribing || voiceJob?.isActive == true) return"#,
            r#"h.neue.note = com.kaiharimoto.neue.Note("No microphone could be found")"#,
            r#"h.neue.note = com.kaiharimoto.neue.Note("A seminar is recording: the microphone is its until it stops")"#,
            r#"val before = draft.trimEnd()"#,
            r#"fun joined(words: String) = if (before.isEmpty()) words.trim() else "$before ${words.trim()}""#,
            r#"voiceJob = Mic.listen(scope, "ai", onLost = { micTaken() }) {"#,
            r#"if (send) send(draft) else focusTick++"#,
            r#"notice = "Talk mode ended: ${heard.reason.replaceFirstChar { it.lowercase() }}""#,
            r#"h.neue.note = com.kaiharimoto.neue.Note(heard.reason.removeSuffix("."))"#,
            r#"notice = if (Mic.seminar) "Talk mode ended: a seminar is recording." else "Talk mode ended: the duel's microphone is in use.""#,
            r#"h.neue.note = com.kaiharimoto.neue.Note("Voice is ready. Hold M, or the microphone, to speak a command")"#,
            r#"listen(send = talkMode)"#,
            r#"h.neue.note = com.kaiharimoto.neue.Note("The speech model could not be downloaded: ${it.message ?: "try again"}")"#,
            r#"notice = if (Voice.canSpeak || prefs.speakReplies == AiPrefs.SPEAK_NEVER) null"#,
            r#"val reply = session?.turns?.lastOrNull { it.role == Role.ASSISTANT && it.text.isNotBlank() }?.text"#,
            r#"voice.speak(com.kaiharimoto.mastertool.core.ai.voice.Spoken.of(reply), prefs.speechRate)"#,
            r#"if (talkMode) listen(send = true)"#,
        ],
    ),
    (
        "duel/DuelVoice.kt",
        &[
            r#"h.ai.askVoiceModel(forDuel = true)"#,
            r#"h.ai.micTaken()"#,
            r#"job = Mic.listen(scope, OWNER, onLost = { if (mine()) lost() }) {"#,
            r#"val heardFlow = Voice.listen(model, hints(), command = true)"#,
            r#"if (!Voice.usesModels || warmed == m || Voice.needsModel(m)) return"#,
            r#"downloading != null -> "Downloading the speech model · ${(downloading * 100).toInt()}%""#,
        ],
    ),
    ("ai/AiRun.kt", &[r#"if (problem == null && !wasStopped) answerAloud() else endTalk()"#]),
    (
        "start/StartScreen.kt",
        &[
            r#"voiceReady = !Voice.usesModels || !Voice.needsModel(h.ai.voiceModel),"#,
            r#"Action("Typing is enough", { next() })"#,
        ],
    ),
];

#[test]
fn the_kotlin_lines_hearing_and_sounding_follow_are_still_there() {
    let mut held = 0;
    for (set, file, lines) in PINS {
        let path =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../app/neue/src").join(set).join(PLATFORM).join(file);
        let source = fs::read_to_string(&path).unwrap_or_else(|why| panic!("{} cannot be read: {why}", path.display()));
        for line in *lines {
            assert!(
                source.contains(line),
                "{file} no longer holds\n    {line}\nPort the change, then pin the new line."
            );
            held += 1;
        }
    }
    assert!(held >= 50, "pinned lines were lost: {held}");
}

#[test]
fn the_kotlin_lines_speaking_to_ai_and_to_the_table_follows_are_still_there() {
    let pages =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue");
    for (file, lines) in PAGES {
        let source = fs::read_to_string(pages.join(file)).unwrap_or_else(|why| panic!("{file} cannot be read: {why}"));
        for line in *lines {
            assert!(
                source.contains(line),
                "{file} no longer holds\n    {line}\nChange neue_pages::ai::hearing, or pages::duel::ear, then pin the new line."
            );
        }
    }
}
