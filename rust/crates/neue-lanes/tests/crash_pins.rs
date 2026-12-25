//! The Kotlin lines the Android preview's crash reporter and scanner are read from, held to the Kotlin source (R5.2).
//!
//! The journal is written by `CrashJournalWriter` in `:neue`, which no lane can call: `neue_host::crash` ports it and its
//! tests transcribe `CrashJournalWriterTest`'s. The crash's handler and its theme-free screen are the APK's
//! (`MasterToolApplication`, `MainActivity`), the camera's scanner is `ScanActivity` on `ZXing`'s multi reader, a picture
//! is read as `QrReader.readAll` reads it, and the Java layer of `neue-android` is their port. When one of these lines
//! changes, this fails, and the port, its tests and the pin change together. `ZXing` is held to Kotlin's own versions, so
//! the decoder is the reference's.

use std::fs;
use std::path::PathBuf;

/// A Kotlin file, and the lines of it the port depends on.
const PINS: &[(&str, &[&str])] = &[
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/platform/CrashJournalWriter.kt",
        &[
            "const val WAIT_MS = 500L",
            "val p = runCatching { page() }.getOrDefault(\"\")",
            "val r = runCatching { running() }.getOrDefault(emptyList())",
            "thread = Thread.currentThread().name, headline = KeyScrub.whole(\"${error::class.qualifiedName}: ${error.message.orEmpty()}\").take(500),",
            "log = log.takeLast(CrashJournal.LOG_LINES),",
            "session = last.session, headline = \"The launch of ${last.session} ended without \\\"closed\\\": the system ended it, or it crashed in native code.\",",
            ".filter { \"hs_err_${it.name.removePrefix(\"hs_err_\")}\" !in known && it.name !in known }",
            "if (!text.contains(APP_MARK)) return@forEach",
            "headline = \"The Java runtime crashed in native code: its report is crashes/$name\", trace = clean.take(TRACE_CAP),",
            "lines.firstOrNull()?.let { Regex(\"Neue Master Tool (\\\\S+)\").find(it)?.groupValues?.get(1) }",
            "private const val APP_MARK = \"kaiharimoto\"",
            "private const val TRACE_CAP = 60_000",
            "private val stamp = DateTimeFormatter.ofPattern(\"yyyyMMdd-HHmmss\")",
            "out.append(\"Environment Variables: [taken out]\\n\")",
            "if (line.isBlank() || (!line.startsWith(\" \") && line.contains(\":\") && !line.contains(\"=\"))) skipping = false else continue",
        ],
    ),
    (
        "app/neue/src/jvmTest/kotlin/com/kaiharimoto/neue/platform/CrashJournalWriterTest.kt",
        &[
            "fun aCaughtCrashIsKeptWithWhatRanAndTheLog() {",
            "fun aSceneThatHangsOrThrowsNeverCostsTheEntry() {",
            "fun anUncleanEndIsWrittenOnceAtLaunch() {",
            "fun aNativeReportIsAdoptedWithoutItsEnvironment() {",
            "fun theNewest200AreKept() {",
        ],
    ),
    (
        "app/androidApp/src/main/kotlin/com/kaiharimoto/mastertool/MasterToolApplication.kt",
        &[
            "runCatching { crashFile.writeText(systemLine() + \"\\n\\n\" + KeyScrub.whole(error.stackTraceToString())) }",
            "CrashJournalWriter.caught(filesDir, error, version, systemLine(), \"\", emptyList())",
            "previousHandler?.uncaughtException(thread, error)",
            "const val CRASH_FILE = \"last-crash.txt\"",
        ],
    ),
    (
        "app/androidApp/src/main/kotlin/com/kaiharimoto/mastertool/MainActivity.kt",
        &[
            "\"Neue Master Tool crashed last time it ran\",",
            "\"Share this report so it can be fixed, then continue.\",",
            "\"SHARE REPORT\",",
            "\"CONTINUE\",",
            "putExtra(Intent.EXTRA_TEXT, pendingCrash)",
            "startActivity(Intent.createChooser(send, \"Share crash report\"))",
            "crashFile.delete()",
            "openDocument.launch(arrayOf(\"*/*\"))",
            "val name = displayName(uri) ?: \"deck.ydk\"",
            "contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)",
            "registerForActivityResult(ActivityResultContracts.CreateDocument(MIME_TYPE)) { uri ->",
            "FileProvider.getUriForFile(this@MainActivity, \"$packageName.fileprovider\", file)",
            "startActivity(Intent.createChooser(intent, \"Share deck\"))",
            "const val MIME_TYPE = \"text/plain\"",
        ],
    ),
    (
        "app/androidApp/src/main/kotlin/com/kaiharimoto/mastertool/ScanActivity.kt",
        &[
            "QRCodeMultiReader().decodeMultiple(bitmap, hints).map { it.text }",
            "listOf(QRCodeReader().decode(bitmap, hints).text)",
            "val hints = baseHints + (DecodeHintType.POSSIBLE_FORMATS to listOf(BarcodeFormat.QR_CODE))",
            "view.setStatusText(\"${offer.have} of ${offer.of} codes read. Keep the camera moving across them\")",
            "if (granted) view.resume() else finishWith(null, noCamera = true)",
            "private const val PROMPT = \"Hold the camera on the deck's QR code. A deck in several codes: move across them, in any order\"",
        ],
    ),
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/qr/Qr.kt",
        &[
            "DecodeHintType.TRY_HARDER to true,",
            "for (pixels in listOf(source, source.invert())) {",
            "for (bitmap in listOf(BinaryBitmap(HybridBinarizer(pixels)), BinaryBitmap(GlobalHistogramBinarizer(pixels)))) {",
            "QRCodeMultiReader().decodeMultiple(bitmap, hints).forEach { found += it.text }",
            "if (found.isEmpty()) read(source)?.let { found += it }",
        ],
    ),
    (
        "app/neue/src/androidMain/kotlin/com/kaiharimoto/neue/platform/Platform.android.kt",
        &[
            "val picture = pick(\"A picture of a QR code\", setOf(\"png\", \"jpg\", \"jpeg\", \"webp\"))",
            "while (maxOf(bounds.outWidth, bounds.outHeight) / sample > 3200) sample *= 2",
        ],
    ),
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/builder/CardActions.kt",
        &[
            "add(MenuEntry(\"A .ydk or .ydkx file\") { importFile(state, neue) })",
            "add(MenuEntry(\"Scan a QR code\", hint = \"Camera\", separatorBefore = true, enabled = QrSource.CAMERA in sources, reason = \"No camera\") {",
            "add(MenuEntry(\"A picture of a QR code\", enabled = QrSource.PICTURE in sources) { scan(QrSource.PICTURE, state, neue) })",
            "state.importFrom(\"Scanned deck\", JvmZlib, keepCovers) {",
            "neue.note = com.kaiharimoto.neue.Note(\"${parts.have} of ${parts.of} codes read. Pick a picture of the rest\", lastsMs = 12_000)",
            "if (parts.have > 0) neue.note = com.kaiharimoto.neue.Note(\"The deck needs all ${parts.of} codes: ${parts.have} were read\")",
            "neue.note = com.kaiharimoto.neue.Note(\"No QR code found in that picture\")",
            "neue.note = com.kaiharimoto.neue.Note(\"The camera could not be opened. Allow it in the app's settings\")",
        ],
    ),
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/NeuePalette.kt",
        &[
            "add(MenuEntry(\"Import\", hint = \"File, QR code\") { neue.menu = MenuSpec(at, CardActions.importMenu(builder, neue)) })",
        ],
    ),
    (
        "app/builder/src/commonMain/kotlin/com/kaiharimoto/mastertool/ui/deckbuilder/DeckBuilderState.kt",
        &[
            "val refusal = DeckFile.refusal(file.name, read)",
            "if (refusal != null) showToast(refusal) else adopt(read, file.name.substringBeforeLast('.').ifBlank { \"Imported Deck\" })",
            "showToast(\"That code holds no deck.\")",
            "adopt(found.parsed, found.name ?: fallbackName)",
            "?.let { \" ($it line${if (it == 1) \"\" else \"s\"} skipped)\" }",
            "showToast(\"Imported ${deck.totalCards} cards$warning.\", undo = { undoIfCurrent(token) })",
        ],
    ),
];

fn repository() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn read(file: &str) -> String {
    fs::read_to_string(repository().join(file)).unwrap_or_else(|error| {
        panic!("{file} cannot be read ({error}). The Android preview's port was read from it: find where the rule went and pin it here.")
    })
}

#[test]
fn the_kotlin_lines_the_crash_reporter_and_the_scanner_are_read_from_are_still_there() {
    let mut held = 0;
    for (file, lines) in PINS {
        let source = read(file);
        for line in *lines {
            assert!(
                source.contains(line),
                "{file} no longer holds\n    {line}\nChange the Android preview's port (neue_host::crash, the Java layer in rust/crates/neue-android/apk) to match the new Kotlin, then pin the new line here."
            );
            held += 1;
        }
    }
    assert!(held >= 60, "pinned lines were lost: {held}");
}

/// A version in `app/gradle/libs.versions.toml`'s `[versions]`.
fn kotlin_version(name: &str) -> String {
    let toml = read("app/gradle/libs.versions.toml");
    toml.lines()
        .find_map(|line| {
            let (key, value) = line.split_once('=')?;
            (key.trim_matches(' ') == name).then(|| value.trim_matches([' ', '"']).to_string())
        })
        .unwrap_or_else(|| panic!("libs.versions.toml names no {name}"))
}

#[test]
fn the_preview_lies_edge_to_edge_by_kotlins_own_library() {
    let wanted = format!("\"androidx.activity:activity:{}\"", kotlin_version("androidxActivity"));
    assert!(
        read("rust/crates/neue-android/apk/build.gradle.kts").contains(&wanted),
        "the preview's APK must use {wanted}, Kotlin's own (app/gradle/libs.versions.toml): what edge to edge covers is the library's"
    );
    let kotlin = read("app/androidApp/src/main/kotlin/com/kaiharimoto/mastertool/MainActivity.kt");
    assert!(kotlin.contains("        enableEdgeToEdge("), "the Kotlin APK lies edge to edge by androidx.activity");
}

#[test]
fn the_preview_reads_codes_with_kotlins_own_zxing() {
    let apk = read("rust/crates/neue-android/apk/build.gradle.kts");
    for (version, module) in
        [("zxing", "com.google.zxing:core"), ("zxingAndroid", "com.journeyapps:zxing-android-embedded")]
    {
        let wanted = format!("\"{module}:{}\"", kotlin_version(version));
        assert!(
            apk.contains(&wanted),
            "the preview's APK must use {wanted}, Kotlin's own (app/gradle/libs.versions.toml), so the decoder is the reference's"
        );
    }
    let kotlin = read("app/androidApp/build.gradle.kts");
    assert!(
        kotlin.contains("implementation(libs.zxing.android)"),
        "the Kotlin APK reads codes with ZXing's Android scanner"
    );
}

#[test]
fn a_takes_camera_is_kotlins_own_camerax() {
    let apk = read("rust/crates/neue-android/apk/build.gradle.kts");
    for module in ["camera-core", "camera-camera2", "camera-lifecycle"] {
        let wanted = format!("\"androidx.camera:{module}:{}\"", kotlin_version("camerax"));
        assert!(
            apk.contains(&wanted),
            "the preview's APK must use {wanted}, Kotlin's own (app/gradle/libs.versions.toml)"
        );
    }
}
