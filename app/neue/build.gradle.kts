import org.jetbrains.compose.desktop.application.dsl.TargetFormat

plugins {
    id("org.jetbrains.kotlin.multiplatform")
    id("com.android.library")
    id("org.jetbrains.compose")
    id("org.jetbrains.kotlin.plugin.compose")
    id("org.jetbrains.kotlin.plugin.serialization")
}

// Neue Master Tool, in Master UI: the app. Its own release track (`neue-v*`,
// release-neue.yml) and data directory; built on :core and :builder alone.
//
// Present's recording (1.1.13): the natives of FFmpeg and JavaCPP for the system this build runs on, and only
// those — release-neue.yml packages each installer on its own system (Windows x64, a Mac of each processor,
// Linux x64), so every installer carries one platform's ~21–31 MB and never the others'. -Pneue.javacppPlatform
// overrides it (e.g. `macosx-x86_64` for a cross-check).
val javacppPlatform: String = providers.gradleProperty("neue.javacppPlatform").orNull ?: run {
    val os = System.getProperty("os.name").lowercase()
    val arch = System.getProperty("os.arch").lowercase().let { if (it == "aarch64" || it == "arm64") "arm64" else "x86_64" }
    when {
        "mac" in os || "darwin" in os -> "macosx-$arch"
        "win" in os -> "windows-$arch"
        else -> "linux-$arch"
    }
}

// Gameplay Mapper's network on the desk (Phase I, I.10): ONNX Runtime's jar holds every platform's natives and macOS's debug
// symbols — 55 MB, most of it other computers'. As with JavaCPP's, each installer is given only its own platform's: the
// jar is unpacked and packed again with `ai/onnxruntime/native/<this platform>/` alone and no `.dSYM`. A platform ONNX
// Runtime has no build for (an Intel Mac, in the version named) gets none, and the app says the mapper keeps the
// hand-written order there.
val onnxPlatform: String = when (javacppPlatform) {
    "linux-x86_64" -> "linux-x64"
    "linux-arm64" -> "linux-aarch64"
    "macosx-arm64" -> "osx-aarch64"
    "macosx-x86_64" -> "osx-x64"
    "windows-x86_64" -> "win-x64"
    else -> javacppPlatform
}
val onnxRuntimeAll: Configuration by configurations.creating {
    isTransitive = false
    isCanBeConsumed = false
}
dependencies { onnxRuntimeAll(libs.onnxruntime) }
val onnxRuntimeHere = tasks.register<Jar>("onnxRuntimeForThisPlatform") {
    from({ zipTree(onnxRuntimeAll.singleFile) }) {
        val own = "ai/onnxruntime/native/$onnxPlatform"
        exclude { e -> e.path.startsWith("ai/onnxruntime/native/") && e.path != own && !e.path.startsWith("$own/") }
        exclude("**/*.dSYM/**")
        exclude("META-INF/MANIFEST.MF")
    }
    duplicatesStrategy = DuplicatesStrategy.EXCLUDE
    archiveFileName.set("onnxruntime-${libs.versions.onnxruntime.get()}-$onnxPlatform.jar")
    destinationDirectory.set(layout.buildDirectory.dir("onnxruntime"))
}

// Gameplay Mapper's trainer (I.10): `tools/mapper-train`'s Python package copied into the desk's resources at build time —
// never a second copy kept by hand — with an index, since a jar cannot be listed. The app lays it out under
// `<data>/effects/mapper/trainer/<hash>/` and runs it with the person's own Python.
val mapperTrainerInto = layout.buildDirectory.dir("mapperTrainer")
val gatherMapperTrainer = tasks.register<Sync>("gatherMapperTrainer") {
    from(rootProject.file("../tools/mapper-train/mapper_train")) {
        include("*.py")
        into("mapper-trainer/mapper_train")
    }
    into(mapperTrainerInto)
    doLast {
        val names = destinationDir.resolve("mapper-trainer/mapper_train").list()?.filter { it.endsWith(".py") }?.sorted().orEmpty()
        check(names.isNotEmpty()) { "tools/mapper-train/mapper_train has no Python files" }
        destinationDir.resolve("mapper-trainer/files.txt").writeText(names.joinToString("\n", postfix = "\n"))
    }
}

// Two targets. `jvm` is the desktop app (packaged below); `android` is the same
// app as a library the APK (`:androidApp`) hosts. Almost all of it lives in
// `sharedMain`, a source set between the two: both targets are JVM, so the JDK
// (java.io, java.time, String.format) is there, and only what is truly one
// platform's — a window, an AWT dialog, Skia, an Intent — is in `jvmMain` or
// `androidMain`.
kotlin {
    jvm()
    androidTarget()
    jvmToolchain(libs.versions.jdk.get().toInt())

    sourceSets {
        val sharedMain by creating {
            dependsOn(commonMain.get())
            dependencies {
                implementation(project(":builder"))
                implementation(project(":core"))
                // The table (duel, kit, theme, cards) is part of what Neue is: the studio and the APK see it through Neue.
                api(project(":table"))

                implementation(compose.foundation)
                implementation(compose.ui)
                implementation(compose.runtime)
                implementation(compose.components.resources)
                implementation(libs.kotlinx.coroutines.core)
                implementation(libs.kotlinx.serialization.json)
                implementation(libs.ktor.client.okhttp)
                implementation(libs.coil.compose)
                implementation(libs.coil.network.ktor)
                implementation(libs.zxing.core)
                // Ai's Anthropic connection (1.0.43): the official SDK, on both targets.
                implementation(libs.anthropic.java)
                implementation(project.dependencies.platform(libs.jackson.bom))
            }
        }
        jvmMain {
            dependsOn(sharedMain)
            dependencies {
                implementation(compose.desktop.currentOs)
                implementation(libs.kotlinx.coroutines.swing)
                implementation(libs.sqldelight.driver.jvm)
                implementation(libs.whisper.jni)
                // The Lounge's door (docs/LOUNGE.md): friends' browsers reach kai's computer through it. The desk only.
                implementation(libs.ktor.server.cio)
                implementation(libs.ktor.server.websockets)
                // Present's recording (1.1.13): the camera, and the video rendered from a take. JavaCV alone, without
                // the ~1 GB its POM pulls (OpenCV, OpenBLAS, librealsense…); JavaCPP and the LGPL FFmpeg named here,
                // with this platform's natives. Never an `-gpl` classifier. Never in the APK: jvmMain is the desk's.
                implementation("${libs.javacv.get().module}:${libs.versions.javacv.get()}") { isTransitive = false }
                implementation(libs.javacpp)
                implementation(libs.ffmpeg)
                implementation("${libs.javacpp.get().module}:${libs.versions.javacpp.get()}:$javacppPlatform")
                implementation("${libs.ffmpeg.get().module}:${libs.versions.ffmpeg.get()}:$javacppPlatform")
                // Gameplay Mapper's network (I.10): ONNX Runtime with this platform's natives alone (above).
                implementation(files(onnxRuntimeHere))
            }
            resources.srcDir(files(mapperTrainerInto).builtBy(gatherMapperTrainer))
        }
        androidMain {
            dependsOn(sharedMain)
            dependencies {
                implementation(libs.sqldelight.driver.android)
                implementation(libs.androidx.activity.compose)
                implementation(libs.androidx.core.ktx)
                // Present's recording (I.9): the camera through CameraX, bound to a lifecycle of its own.
                implementation(libs.androidx.camera.core)
                implementation(libs.androidx.camera.camera2)
                implementation(libs.androidx.camera.lifecycle)
            }
        }
        jvmTest.dependencies {
            implementation(kotlin("test"))
            // Ai's end-to-end test answers the card pool's network with a mock (1.0.43).
            implementation(libs.ktor.client.mock)
            // What a screen reader hears of the kit, read off its semantics headlessly (Phase I, I.3).
            @OptIn(org.jetbrains.compose.ExperimentalComposeLibrary::class)
            implementation(compose.uiTest)
        }
    }
}

android {
    namespace = "com.kaiharimoto.neue"
    compileSdk = libs.versions.compileSdk.get().toInt()

    defaultConfig {
        minSdk = libs.versions.minSdk.get().toInt()
    }

    compileOptions {
        val java = JavaVersion.toVersion(libs.versions.jdk.get())
        sourceCompatibility = java
        targetCompatibility = java
    }
}

// The Lounge's page (docs/LOUNGE.md): the `:guest` browser app, packed into the desktop's resources under `lounge/`
// so kai's computer serves friends the very version it runs. A release passes `-Pneue.loungePage=true`; everyday
// builds and tests leave it out (a minute of WebAssembly), and the door then says the page is not in this build.
val loungePage = providers.gradleProperty("neue.loungePage").orNull?.toBooleanStrictOrNull() == true
if (loungePage) {
    evaluationDependsOn(":guest")
    val guest = project(":guest")
    val pageInto = layout.buildDirectory.dir("loungePage")
    val gatherLoungePage = tasks.register<Sync>("gatherLoungePage") {
        from(guest.tasks.named("guestBundle"))
        into(pageInto.map { it.dir("lounge") })
    }
    kotlin.sourceSets.named("jvmMain") { resources.srcDir(files(pageInto).builtBy(gatherLoungePage)) }
}

// The fonts and the mark, for both targets (Compose resources, not the JVM
// classpath, which Android does not have).
compose.resources {
    publicResClass = false
    packageOfResClass = "com.kaiharimoto.neue.res"
    generateResClass = always
}

// One file, so the release workflow and a local build agree on what they are.
// The workflow overrides it with -Pneue.versionName.
val neueVersion: String = providers.gradleProperty("neue.versionName").orNull
    ?: file("VERSION").readText().trim()

compose.desktop {
    application {
        mainClass = "com.kaiharimoto.neue.MainKt"
        jvmArgs += listOf("-Dneue.version=$neueVersion", "-Dfile.encoding=UTF-8")

        nativeDistributions {
            targetFormats(TargetFormat.Msi, TargetFormat.Dmg, TargetFormat.Deb)
            // FFmpeg's licence and how to replace it travel with every installer (1.1.13, the LGPL's terms):
            // `packaged/common/licenses/`, in the app's resources folder.
            appResourcesRootDir.set(project.layout.projectDirectory.dir("packaged"))
            packageName = "NeueMasterTool"
            packageVersion = neueVersion
            description = "Neue Master Tool - a Yu-Gi-Oh! deck builder for the desktop"
            vendor = "kaiharimoto"
            copyright = "kaiharimoto"
            // SQLite over JDBC needs java.sql; the updater launches msiexec and
            // the file dialogs are Swing. Listing modules by hand is how an
            // installed build dies on a class the IDE run always had.
            // jdk.httpserver is Ai's own MCP server (1.0.43), which the Claude Code and
            // Codex CLIs reach the app's tools through, on 127.0.0.1 only.
            modules("java.sql", "java.naming", "java.desktop", "jdk.unsupported", "java.net.http", "jdk.crypto.ec", "jdk.httpserver", "jdk.management")

            windows {
                // PERMANENT. Windows Installer recognises an upgrade by this
                // UUID; a build with a different one installs *beside* the old
                // one instead of replacing it. Never change it.
                upgradeUuid = "4E7A1C52-9B3D-4F0E-8A6B-2D51C0E3F7A9"
                // Per-user, so an update installs without an administrator
                // prompt and the in-app updater can run it unattended.
                perUserInstall = true
                menu = true
                menuGroup = "Neue Master Tool"
                shortcut = true
                dirChooser = false
                // The installers' icons are Ai's (NEUE-UI §16), drawn by docs/neue-ui/mark/make_mark.py --app; the basic
                // ones (icons/neue.*, tools/neue/mark.py) stay for the window when the logo setting says basic.
                iconFile.set(project.file("icons/neue-ai.ico"))
            }
            macOS {
                bundleID = "com.kaiharimoto.neue"
                iconFile.set(project.file("icons/neue-ai.icns"))
                dockName = "Neue Master Tool"
                appCategory = "public.app-category.games"
                // Voice input (1.0.57): macOS asks the person before the microphone opens, in these words.
                // Recording a take (1.1.13): the camera, and the microphone's second use, in the same words.
                infoPlist {
                    extraKeysRawXml = """
                        <key>NSMicrophoneUsageDescription</key>
                        <string>Neue Master Tool listens while you speak to Ai, turning your words into text on this Mac, and records your voice when you record a take of a presentation.</string>
                        <key>NSCameraUsageDescription</key>
                        <string>Neue Master Tool shows your camera in a presentation's camera zone and records it when you record a take. The video stays on this Mac.</string>
                    """.trimIndent()
                }

                // The signing switch (Phase 4), off. release-neue.yml turns it on
                // only when the five Apple secrets are in the repository — see
                // docs/NEUE.md §5 — by importing the certificate and setting
                // MAC_SIGN_IDENTITY. Without them this block adds nothing and the
                // .dmg is built exactly as it always was: unsigned, and opened the
                // first time with right-click → Open.
                val identity = providers.environmentVariable("MAC_SIGN_IDENTITY").orNull
                if (!identity.isNullOrBlank()) {
                    signing {
                        sign.set(true)
                        this.identity.set(identity)
                        providers.environmentVariable("MAC_SIGN_KEYCHAIN").orNull?.let { keychain.set(it) }
                    }
                    notarization {
                        appleID.set(providers.environmentVariable("APPLE_ID"))
                        password.set(providers.environmentVariable("APPLE_APP_PASSWORD"))
                        teamID.set(providers.environmentVariable("APPLE_TEAM_ID"))
                    }
                    entitlementsFile.set(project.file("macos/entitlements.plist"))
                    runtimeEntitlementsFile.set(project.file("macos/entitlements.plist"))
                }
            }
            linux {
                packageName = "neue-master-tool"
                iconFile.set(project.file("icons/neue-ai.png"))
            }
        }
    }
}

// The class archive (docs/PERFORMANCE.md §2.5b): the JVM maps the app's classes from `neue-<version>.jsa` beside the app,
// written by the JVM itself as the first run of a version ends, under the runtime's own base archive; the app keeps it healthy
// at every start (`ClassArchiveCare`), and `<data>/class-archive-off` turns it off without a new build.
// **Off unless the build is asked for it (`-Pneue.classArchive=true`)**: its proof on Windows (48017205923) measured it working
// and costing more than it saves for kai: about 16.5 s on the first start of every version (the JVM's dynamic-dump mode) and
// about 140 MB private on every run, against about 2.5 s saved on an ordinary start. Rejected for checkpoint 3 (2026-12-08);
// the proof's workflow builds with it on. Asked for, the options go on any system's packaged launcher (to read the .cfg on
// Linux) and the base archive is dumped on a Windows build.
// What the camera's native library needs of the system (libavdevice): jpackage reads the runtime's own libraries for the .deb's
// Depends, and never the ones inside a jar.
tasks.withType<org.jetbrains.compose.desktop.application.tasks.AbstractJPackageTask>().configureEach {
    if (name == "packageDeb") freeArgs.addAll("--linux-package-deps", "libpulse0")
}

// The options go on the packaged launcher alone (the package tasks), never on `run`, where `$APPDIR` is no folder (Compose
// expands it only in the launcher's .cfg). Compose sets the package tasks' `launcherJvmArgs` with `set(…)` in each task's own
// configuration, which runs after any `configureEach`: an `addAll` there was replaced, and the first proof's installers
// carried no options at all (47994252740). So they are added once the task graph is ready, after every configuration, and
// each package task refuses to run without them.
val windowsBuild = System.getProperty("os.name").orEmpty().startsWith("Windows")
val classArchive = providers.gradleProperty("neue.classArchive").orNull == "true"
val classArchiveOptions = listOf("-XX:SharedArchiveFile=\$APPDIR/neue-$neueVersion.jsa", "-XX:+AutoCreateSharedArchive")
if (classArchive) {
    gradle.taskGraph.whenReady {
        allTasks.filterIsInstance<org.jetbrains.compose.desktop.application.tasks.AbstractJPackageTask>()
            .forEach { it.launcherJvmArgs.addAll(classArchiveOptions) }
    }
    tasks.withType<org.jetbrains.compose.desktop.application.tasks.AbstractJPackageTask>().configureEach {
        val options = launcherJvmArgs
        doFirst {
            val missing = classArchiveOptions - options.get().toSet()
            if (missing.isNotEmpty()) throw GradleException("The class archive's options did not reach the launcher: $missing")
        }
    }
}
if (classArchive && windowsBuild) {
    // The runtime's base archive, dumped into the image the installer carries. jlink's own --generate-cds-archive needs the
    // `java` launcher the image is stripped of, so the build JDK's launcher (the JDK the image was linked from) goes in for
    // the dump and comes out again. Without the base the app's archive is neither used nor written: the build stops.
    tasks.withType<org.jetbrains.compose.desktop.application.tasks.AbstractJLinkTask>().configureEach {
        doLast {
            val image = destinationDir.get().asFile
            val launcher = File(image, "bin/java.exe")
            File(javaHome.get(), "bin/java.exe").copyTo(launcher, overwrite = true)
            try {
                val dump = ProcessBuilder(launcher.path, "-Xshare:dump").redirectErrorStream(true)
                dump.environment().remove("JAVA_TOOL_OPTIONS")
                dump.environment().remove("_JAVA_OPTIONS")
                val p = dump.start()
                val said = p.inputStream.bufferedReader().readText()
                val code = p.waitFor()
                val base = File(image, "bin/server/classes.jsa")
                if (code != 0 || !base.isFile) throw GradleException("The runtime's base class archive was not written (code $code):\n$said")
                logger.lifecycle("class archive: the runtime's base archive, ${base.length() / (1024 * 1024)} MB, in ${base.path}")
            } finally {
                launcher.delete()
            }
        }
    }
}

// The app's tests keep their data in a folder of their own (Phase I, I.4): the desk's data folder is the person's real one
// (`Platform.dataDir`), and a test that backs up and restores, or writes Ai's notes, must never touch a real backup or note.
tasks.withType<Test>().configureEach {
    // As `:core`'s. Gradle gives 512 MB where nothing is said: twelve hundred tests in one program came to the end of it
    // (2026-12-25), and before that what a slow test was given ran out while the memory was swept.
    maxHeapSize = "2048m"
    val home = layout.buildDirectory.dir("test-home").get().asFile
    // Each run begins with an empty home, as CI's does (IMPROVEMENTS #77): a folder kept from earlier local runs carried
    // their traces and the operator channel's counts, and the channel's governor read a day of scripted runs as a spike.
    doFirst { home.deleteRecursively() }
    environment("XDG_DATA_HOME", File(home, "data").path)
    environment("APPDATA", File(home, "appdata").path)
    systemProperty("user.home", home.path)
    // A failure says what failed, with its message and stack (2026-12-08: the short form named only a test's first line,
    // and CI keeps no report of this module's tests).
    testLogging { exceptionFormat = org.gradle.api.tasks.testing.logging.TestExceptionFormat.FULL }
}

// UiTokensFixtureTest compares fixtures/ui/tokens.json (Neue UI's tokens as the Rust rewrite reads them, docs/rust/R0.md)
// with what this build's Kotlin answers, and writes it when its variable asks. Declared as inputs for the reason :core
// declares the parity fixtures: a jvmTest restored from the build cache would otherwise pass without looking at the file.
// With the variable set the test is asked to write, so then it always runs.
tasks.matching { it.name == "jvmTest" }.configureEach {
    inputs.files(rootProject.layout.projectDirectory.file("../fixtures/ui/tokens.json"))
        .withPropertyName("uiTokens")
        .withPathSensitivity(PathSensitivity.RELATIVE)
    // The same for what Ai's tools answer (ToolsFixtureTest) and for a course studied (StudyFixtureTest) and a trial run (LabFixtureTest) and Test scores (ScoreFixtureTest).
    inputs.files(fileTree(rootProject.layout.projectDirectory.dir("../fixtures/tools")), fileTree(rootProject.layout.projectDirectory.dir("../fixtures/study")), fileTree(rootProject.layout.projectDirectory.dir("../fixtures/lab")), fileTree(rootProject.layout.projectDirectory.dir("../fixtures/scores")), fileTree(rootProject.layout.projectDirectory.dir("../fixtures/seminars")))
        .withPropertyName("playedFixtures")
        .withPathSensitivity(PathSensitivity.RELATIVE)
    val uiTokensWrite = providers.environmentVariable("NEUE_UI_TOKENS_WRITE").orElse("")
    inputs.property("uiTokensWrite", uiTokensWrite)
    outputs.upToDateWhen { uiTokensWrite.get().isEmpty() }
    outputs.doNotCacheIf("the UI tokens are being written") { uiTokensWrite.get().isNotEmpty() }
}

// A local, offline check of an exported file using the same renderer as Present. No app library or sign-in.
tasks.register<JavaExec>("proofPresent") {
    group = "verification"
    description = "Render an editable travel copy or profile with explicit local fixtures. See docs/PRESENT-PROFILES.md."
    dependsOn("jvmTestClasses")
    // Consume the compiled test runtime, without starting the entire test suite for a local preview.
    classpath(tasks.named<Test>("jvmTest").get().classpath)
    mainClass.set("com.kaiharimoto.neue.present.ProfileProof")
    maxHeapSize = "2048m"
    systemProperty("java.awt.headless", "true")
}

// Same document, through an isolated editor and presenter console. Only the test holders run.
tasks.register<JavaExec>("proofStudio") {
    group = "verification"
    description = "Proof a travel file in the editor and private console at laptop widths."
    dependsOn("jvmTestClasses")
    classpath(tasks.named<Test>("jvmTest").get().classpath)
    mainClass.set("com.kaiharimoto.neue.present.ProfileStudioProof")
    maxHeapSize = "2048m"
    systemProperty("java.awt.headless", "true")
    val home = layout.buildDirectory.dir("profile-proof-home").get().asFile
    systemProperty("neue.proof.home", home.path)
    systemProperty("user.home", home.path)
    environment("APPDATA", File(home, "appdata").path)
    environment("XDG_DATA_HOME", File(home, "data").path)
}

// Once the Rust app is the app (`fixtures/SWITCHED`, docs/rust/start/switch.md), it writes the kept answers, and a feature of its own
// moves them. A release of this app made in need is not red for that: the tests that hold those files to what Kotlin answers stand
// aside, each said, and every other test runs as before.
val switched = rootProject.layout.projectDirectory.file("../fixtures/SWITCHED").asFile
val heldToKotlin = listOf(
    "ToolsFixtureTest",
    "StudyFixtureTest.aCourseIsStudiedAsItWas",
    "LabFixtureTest",
    "ScoreFixtureTest",
    "SeminarFixtureTest",
    "CrewFixtureTest",
    "PageFixtureTest",
    "BuilderFixtureTest",
    "WorldDeskFixtureTest",
    "SlideKindsPicturesTest",
    "UiTokensFixtureTest",
    "BadDaysTest.aProvidersBadDays",
)
tasks.withType<Test>().configureEach {
    inputs.property("switched", switched.isFile)
    if (switched.isFile) {
        heldToKotlin.forEach { filter.excludeTestsMatching("*.$it") }
        doFirst { heldToKotlin.forEach { println("$it stands aside: fixtures/SWITCHED is there, so the files it holds are the Rust app's to write") } }
    }
}
