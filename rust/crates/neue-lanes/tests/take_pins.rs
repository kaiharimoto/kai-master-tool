//! The Kotlin lines recording a take was read from (R7.7d), held to the Kotlin source.
//!
//! The devices, the dialogs and the render are `:neue`'s, which no lane can call: `neue-takes` and `neue-pages`' `present/takes` and
//! `present/render` follow them, and are tried on made-up devices, on Kotlin's own pictures (`fixtures/ui/takes/`) and on a take of
//! each app's (`fixtures/takes/`). When Kotlin's rules change, this fails: port the change, then pin the new line here.

use std::fs;
use std::path::PathBuf;

const NEUE: &str = "kotlin/com/kaiharimoto/neue";

/// A source set, a file of it, and the lines of it the port depends on.
#[rustfmt::skip]
const PINS: &[(&str, &str, &[&str])] = &[
    (
        "sharedMain",
        "present/record/Recording.kt",
        &[
            "private const val MIN_TAKE_MS = 1_000L",
            "if (++ticks % 25 == 0) {",
            "delay(200)",
            "if (!Capture.canRecord) {",
            r#"if (p.webcam.enabled) wantCamera("take", prefs.camera)"#,
            "val mic = if (prefs.muted) null else Capture.openMic(prefs.microphone)",
            "val cam = if (p.webcam.enabled) camera else null",
            r#"if (p.webcam.enabled && camera == null && cameraProblem != null) h.neue.note = Note("Recording without the camera: $cameraProblem")"#,
            "if (counting || length < MIN_TAKE_MS) {",
            r#"if (!counting) h.neue.note = Note("Too short to keep: a take is at least a second")"#,
            r#"h.neue.note = Note("$name kept: ${TakeNames.length(length)}. Render it from Takes", action = "Takes", lastsMs = 10_000) { show(p) }"#,
            r#"h.neue.note = Note("Chapter marked at ${TakeNames.length(at)}")"#,
            "} else if (madeThisShow > 0) {",
        ],
    ),
    (
        "sharedMain",
        "present/record/TakeLibrary.kt",
        &[
            "if (shownFor == take.presentationId) takes = (listOf(take) + takes.filterNot { it.id == take.id }).sortedByDescending { it.startedAt }",
            "val clean = name.trim().ifBlank { return }",
            "if (rendering?.take?.id == take.id) cancelRender()",
            r#"h.neue.note = Note("No chapters: YouTube needs at least three, each ten seconds or more. Slide titles and sections name them, and M marks one while recording.")"#,
            r#"h.neue.note = Note("Chapters copied: paste them into the video's description")"#,
            "if (camera != null && cameraName == name) return",
            "if (cameraUsers.isEmpty()) {",
            r#"cameraProblem = if (opened == null) Capture.lastError ?: "No camera was found" else null"#,
            r#"h.neue.note = Note("One take renders at a time: ${rendering?.take?.name} is rendering")"#,
            "before?.takeIf { it != new }?.delete()",
            "val done = task.take.copy(rendered = named.name, renderedCodec = result.codec, renderedAt = System.currentTimeMillis())",
            r#"h.neue.note = Note("${done.name} is a video: ${TakeNames.length(done.durationMs)}, ${EncoderPick.describe(result.codec)}$beside", action = "Play", lastsMs = 12_000) { h.neue.show(named) }"#,
            r#"is RenderResult.Failed -> h.neue.note = Note("${task.take.name} could not be rendered: ${result.reason}", lastsMs = 12_000)"#,
            r#"RenderResult.Cancelled -> h.neue.note = Note("Rendering ${task.take.name} stopped")"#,
        ],
    ),
    (
        "sharedMain",
        "present/record/TakesDialog.kt",
        &[
            "width = 720.dp,",
            r#"description = "A take is your show as you gave it: every click, your camera and your voice. Render one to make the video — " +"#,
            r#""the slides are drawn again, to the pixel, with your camera in its zone. Takes stay on this ${here()}: they are never synced or backed up.","#,
            r#"Words("No takes yet. Record presents from this slide and counts you in; R pauses and carries on, M marks a chapter, Shift R stops and keeps the take, and Esc ends the show.", quiet = true)"#,
            r#"description = "Its camera, its sound and its video go from this ${here()}. The presentation stays.","#,
            r#""${t.events.count { it.kind == "GO" }} clicks","#,
            r#"else -> "not rendered yet""#,
            r#"if (!t.finished) Words("The app closed while this take was recording: it renders up to the last moment it wrote down (every five seconds).", quiet = true)"#,
            r#"Action(if (video != null) "Render again" else "Render", { takes.render(h, t) }, primary = video == null, enabled = takes.rendering == null && t.durationMs >= 1_000, reason = if (t.durationMs < 1_000) "Nothing of this take was kept" else "One take renders at a time")"#,
            r#"Action(if (video != null) "Render again" else "Render", { takes.render(h, t) }, primary = video == null, enabled = takes.rendering == null && t.durationMs >= 1_000, reason = if (t.durationMs < 1_000) "Nothing of this take was kept" else "One take renders at a time")"#,
            "Box(Modifier.fillMaxWidth(0.45f).widthIn(max = 240.dp).aspectRatio(16f / 9f), contentAlignment = Alignment.Center) {",
            "if (pr != null && pr.total > 0 && pr.done > 30) {",
            "val left = spent * (pr.total - pr.done) / pr.done",
            r#"Words("${pr.done} of ${pr.total} frames · about ${TakeNames.length(left)} left", quiet = true)"#,
            "width = 560.dp,",
            "h.neue.update { it.copy(record = it.record.copy(chosen = true)) }",
            r#"cameras.isNullOrEmpty() -> Words("No camera was found. A take still records the slides and your voice.", quiet = true)"#,
            r#"takes.wantCamera("setup", prefs.camera)"#,
            r#"Words("No sound: a take records the slides and your camera.", quiet = true)"#,
            r#"Choice.row(prefs.countIn, listOf(0, 3, 5), { if (it == 0) "None" else "$it seconds" }, { v -> put { r -> r.copy(countdown = v) } }, Modifier.flushStart())"#,
            r#"Choice.row(prefs.renderFps, listOf(30, 60), { "$it" }, { v -> put { r -> r.copy(fps = v) } }, Modifier.flushStart())"#,
            r#"Words("Of the video. 30 is what most deck profiles need and renders twice as fast; 60 makes the cards glide smoother.", quiet = true)"#,
            r#"Words(if (mic == null) "Opening the microphone" else "Speak: the figure follows your voice", quiet = true)"#,
        ],
    ),
    (
        "sharedMain",
        "present/record/RecordViews.kt",
        &[
            "if (rec == null && idle) return",
            r#"Label("Recording in ${rec.countdown}", Modifier.padding(horizontal = NuGrid.unit * 2))"#,
            r#"soundStopped && cameraStopped -> "Recording the slides: the camera and the sound stopped""#,
            r#"soundStopped -> "Recording without sound · ${rec.mic?.error?.value}""#,
            r#"cameraStopped -> "Recording without the camera · ${rec.camera?.error?.value}""#,
            r#"!rec.hasSound -> "Recording, no sound""#,
            "PresentAction.RECORD -> takes.record(h)",
            "PresentAction.MARK -> takes.mark(h)",
            "if (rec.phase != Recording.Phase.COUNTING || rec.countdown <= 0) return",
            "if (pl == null) {",
        ],
    ),
    (
        "sharedMain",
        "platform/Capture.kt",
        &[
            "val width: Int = 1920,",
            "val height: Int = 1080,",
            "val fps: Int = take.fps,",
        ],
    ),
    (
        "jvmMain",
        "present/record/DeskMedia.kt",
        &[
            "videoQuality = 3.0",
            "val slot = CameraFrames.place(atMs, last, FPS) ?: return",
            "if (failures > 30) {",
            r#""WINDOWS" -> "dshow""#,
            r#""MAC" -> "avfoundation""#,
            r#"else -> "video4linux2""#,
            "val tries = listOf(Triple(1280, 720, 30.0), Triple(0, 0, 30.0), Triple(0, 0, 0.0))",
            r#"g.setOption("rw_timeout", "5000000")"#,
            "while (size == null && System.currentTimeMillis() < deadline && running) Thread.sleep(20)",
        ],
    ),
    (
        "jvmMain",
        "platform/Capture.jvm.kt",
        &[
            "if (os == EncoderPick.WINDOWS) CameraNames.dshow(log) else CameraNames.avfoundation(log)",
            r#"error = error ?: "No camera was found""#,
            r#"error = error ?: "${device.name} would not open${CameraInput.lastError?.let { ": $it" } ?: ""}" +"#,
            r#"if (os == EncoderPick.MAC) ". Is it allowed in System Settings › Privacy & Security › Camera?" else """#,
            r#"val chosen = SystemDialogs.save("Save $name", name) ?: return null"#,
            r#"return if (copied) "Saved ${target.name}" else "${target.name} could not be saved there""#,
        ],
    ),
    (
        "jvmMain",
        "present/record/TakeRenderer.kt",
        &[
            "private const val PER_SLIDE_MS = 10_000L",
            "Box(Modifier.fillMaxSize()) { StageView(pl, ctx, camera, final = true) }",
            "val camera: (@Composable () -> Unit)? = if (cameraFile != null) ({ CameraPicture({ cameraPicture.value }, take.mirror) }) else null",
            "pl.since = if (s.from == null && s.since == 0L) 0L else BASE + s.since * 1_000_000L",
            "pl.overviewSince = if (!s.overview && s.overviewSince == 0L) 0L else BASE + s.overviewSince * 1_000_000L",
            "frames = cameraFile?.takeIf { CameraFrames.isFrames(it) }?.let { CameraFrames.Reader(it) }",
            "sound?.let { s -> enc.sound(s.take(RenderPlan.samplesThrough(f.n, fps, s.rate)), s) }",
            "val showPreview = f.n % 15 == 0",
            r#"if (showPreview || f.n == total - 1) progress(RenderProgress(f.n + 1, total, preview, "Drawing and encoding · ${EncoderPick.describe(codec)}"))"#,
            "while (RenderPlan.advanceCamera(next?.let { nextMs }, atMs)) {",
            "out?.delete()",
            "if (codec in EncoderPick.NEVER) continue",
            r#"val file = File(dir, "rendering.${EncoderPick.container(codec)}")"#,
            "r.gopSize = fps * 2",
            "r.videoBitrate = EncoderPick.bitrate(width, height, fps)",
            "r.sampleRate = EncoderPick.AUDIO_RATE",
            "r.audioBitrate = EncoderPick.AUDIO_BITRATE",
            r#"error("No video encoder would open here: ${tried.joinToString("; ")}")"#,
        ],
    ),
    (
        "androidMain",
        "platform/Capture.android.kt",
        &[
            r#"error = "The camera was not allowed. Allow it in Settings › Apps › Neue Master Tool › Permissions to record yourself.""#,
            r#"error = "The microphone was not allowed: takes record without sound. Allow it in Settings › Apps › Neue Master Tool › Permissions.""#,
            "type = mime",
        ],
    ),
    (
        "androidMain",
        "present/record/AndroidCameras.kt",
        &[
            "const val QUALITY = 82",
            "val SIZE = Size(1280, 720)",
            ".setOutputImageFormat(ImageAnalysis.OUTPUT_IMAGE_FORMAT_RGBA_8888)",
            ".setOutputImageRotationEnabled(true)",
            ".setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)",
            ".setResolutionStrategy(ResolutionStrategy(SIZE, ResolutionStrategy.FALLBACK_RULE_CLOSEST_LOWER_THEN_HIGHER))",
            r#"CameraSelector.LENS_FACING_FRONT -> "Front camera""#,
            r#"CameraSelector.LENS_FACING_BACK -> "Back camera""#,
            r#"else -> "External camera""#,
            r#"(if (n == 1) base else "$base $n") to info"#,
            r#"CameraState.ERROR_CAMERA_IN_USE -> "Another app is using the camera""#,
            r#"CameraState.ERROR_MAX_CAMERAS_IN_USE -> "Too many cameras are open: close the other app using one""#,
            r#"CameraState.ERROR_CAMERA_DISABLED -> "The camera is turned off on this device (its privacy setting, or the device's policy)""#,
            r#"CameraState.ERROR_DO_NOT_DISTURB_MODE_ENABLED -> "Do Not Disturb keeps the camera closed""#,
            r#"CameraState.ERROR_STREAM_CONFIG -> "The camera could not give pictures of this size""#,
            r#"CameraState.ERROR_OTHER_RECOVERABLE_ERROR -> "The camera stopped for a moment; it comes back by itself""#,
        ],
    ),
    (
        "androidMain",
        "present/record/PhoneMic.kt",
        &[
            r#"const val BUILT_IN = "This device's microphone""#,
            "private val RATES = listOf(48_000, 44_100)",
            "private fun recordable(type: Int) = type == AudioDeviceInfo.TYPE_WIRED_HEADSET || type == AudioDeviceInfo.TYPE_USB_DEVICE ||",
            "AudioRecord(MediaRecorder.AudioSource.MIC, rate, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT, maxOf(least * 2, rate / 5 * 2))",
            "val buffer = ByteArray(rate / 25 * 2)",
            r#""${d.productName?.toString()?.trim().orEmpty().ifBlank { "Microphone" }} · $kind" to d"#,
        ],
    ),
    (
        "androidMain",
        "present/record/PhoneEncoder.kt",
        &[
            "val pts = n * 1_000_000L / fps",
            "val endUs = frames * 1_000_000L / fps",
            "private const val STALL_NS = 10_000_000_000L",
            "for ((w, h) in listOf(wanted, 1280 to 720, 960 to 540, 640 to 360)) {",
            ".sortedBy { info -> if (Build.VERSION.SDK_INT >= 29 && info.isHardwareAccelerated) 0 else 1 }",
            "setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, 2)",
            "setInteger(MediaFormat.KEY_COLOR_STANDARD, MediaFormat.COLOR_STANDARD_BT709)",
            "setInteger(MediaFormat.KEY_COLOR_RANGE, MediaFormat.COLOR_RANGE_LIMITED)",
            "setInteger(MediaFormat.KEY_COLOR_TRANSFER, MediaFormat.COLOR_TRANSFER_SDR_VIDEO)",
            "setInteger(MediaFormat.KEY_AAC_PROFILE, MediaCodecInfo.CodecProfileLevel.AACObjectLC)",
            "setInteger(MediaFormat.KEY_MAX_INPUT_SIZE, 16_384)",
            "codec.releaseOutputBuffer(index, false)",
        ],
    ),
    (
        "androidMain",
        "present/record/PhoneRender.kt",
        &[
            "val (w, h) = withContext(Dispatchers.Default) { PhoneEncoder.size(request.width, request.height) }",
            "request.take.camera?.let { File(request.dir, it) }?.takeIf { it.isFile && it.length() > 0 && CameraFrames.isFrames(it) }",
            "s?.let { enc.sound(it.take(RenderPlan.samplesThrough(f.n, fps, it.rate))) }",
            "e is MediaCodec.CodecException || e is IllegalStateException && TakeNames.words(e) == null -> TakeNames.ENCODER_STOPPED",
            "else -> TakeNames.words(e) ?: TakeNames.NOT_MADE",
        ],
    ),
];

#[test]
fn the_kotlin_lines_recording_follows_are_still_there() {
    let mut held = 0;
    for (set, file, lines) in PINS {
        let path =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../app/neue/src").join(set).join(NEUE).join(file);
        let source = fs::read_to_string(&path).unwrap_or_else(|why| panic!("{} cannot be read: {why}", path.display()));
        for line in *lines {
            assert!(
                source.contains(line),
                "{file} no longer holds\n    {line}\nPort the change, then pin the new line."
            );
            held += 1;
        }
    }
    assert!(held >= 134, "pinned lines were lost: {held}");
}
