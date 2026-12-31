plugins {
    id("org.jetbrains.kotlin.multiplatform")
    id("org.jetbrains.kotlin.plugin.serialization")
    id("app.cash.sqldelight")
}

// iOS needs the Kotlin/Native toolchain (a large download) and is only useful on
// a Mac, so it stays opt-in until there's an Xcode host to build it on.
val iosEnabled =
    providers.gradleProperty("mastertool.ios").orNull?.toBooleanStrictOrNull()
        ?: System.getProperty("os.name").startsWith("Mac")

// WebAssembly for the Lounge's browser table. On by default; `-Pmastertool.web=false` leaves it out.
val webEnabled = providers.gradleProperty("mastertool.web").orNull?.toBooleanStrictOrNull() ?: true

// The app's registration with Google, for Drive sync (1.0.69): put in at build time from the release
// workflows' secrets (GOOGLE_OAUTH_CLIENT_ID, GOOGLE_OAUTH_CLIENT_SECRET), never kept in the repository.
// Left blank — a local build, CI — and Google Drive is simply not offered.
val cloudKeys = tasks.register("generateCloudKeys") {
    val clean = { raw: String -> raw.filter { it.isLetterOrDigit() || it in "._-" } }
    val id = providers.environmentVariable("GOOGLE_OAUTH_CLIENT_ID").orElse("").map(clean)
    val secret = providers.environmentVariable("GOOGLE_OAUTH_CLIENT_SECRET").orElse("").map(clean)
    val out = layout.buildDirectory.dir("generated/cloudkeys/kotlin")
    inputs.property("id", id)
    inputs.property("secret", secret)
    outputs.dir(out)
    doLast {
        val file = out.get().file("com/kaiharimoto/mastertool/core/sync/CloudKeys.kt").asFile
        file.parentFile.mkdirs()
        file.writeText(
            "package com.kaiharimoto.mastertool.core.sync\n\n" +
                "/** Written by the build from the release secrets; never in the repository. */\n" +
                "internal object CloudKeys {\n" +
                "    const val GOOGLE_ID = \"${id.get()}\"\n" +
                "    const val GOOGLE_SECRET = \"${secret.get()}\"\n" +
                "}\n",
        )
    }
}

// The Rust rewrite's parity lanes `anthropic-request` and `anthropic-stream` (docs/rust/R0.md) ask Neue's own Anthropic
// backend what it sends and how it reads a stream, and only :neue has it, which needs Google's Maven. These two files
// lean on :core and the official library alone, so jvmTest compiles them as they stand: the same source, never a copy
// kept in the repository.
val anthropicWire = tasks.register<Sync>("anthropicWireForParity") {
    from(rootProject.layout.projectDirectory.dir("neue/src/sharedMain/kotlin")) {
        include("com/kaiharimoto/neue/ai/AnthropicBackend.kt", "com/kaiharimoto/neue/ai/AnthropicAdvisor.kt")
    }
    into(layout.buildDirectory.dir("generated/anthropicwire/kotlin"))
}

kotlin {
    // Deliberately no androidTarget(). Nothing here touches an Android API, and
    // Kotlin's jvm -> androidJvm compatibility rule lets the Android app consume
    // this module's JVM variant directly. That keeps :core free of the Android
    // Gradle Plugin, so the domain layer builds and tests anywhere.
    jvm()

    if (iosEnabled) {
        iosArm64()
        iosSimulatorArm64()
    }

    // The browser (the Lounge, `docs/LOUNGE.md`): the duel table compiled to WebAssembly for friends who join
    // from a browser. The rules stay one copy: the guest's page runs this module, as the desk and Android do.
    @OptIn(org.jetbrains.kotlin.gradle.ExperimentalWasmDsl::class)
    if (webEnabled) {
        wasmJs {
            browser()
            nodejs()
        }
    }

    jvmToolchain(libs.versions.jdk.get().toInt())

    sourceSets {
        commonMain {
            kotlin.srcDir(cloudKeys)
        }
        commonMain.dependencies {
            implementation(libs.kotlinx.coroutines.core)
            // `api`, not `implementation`: JsonObject appears in this module's
            // public surface (the preserved #ydkx-extended payload), so callers
            // must be able to see the type.
            api(libs.kotlinx.serialization.json)
            implementation(libs.ktor.client.core)
            implementation(libs.ktor.client.contentNegotiation)
            implementation(libs.ktor.serialization.json)
            api(libs.sqldelight.runtime)
            implementation(libs.sqldelight.coroutines)
        }

        // The sample guide: for the tests and the studio, and in nothing that is shipped.
        commonTest {
            kotlin.srcDir("src/samples/kotlin")
        }
        commonTest.dependencies {
            implementation(kotlin("test"))
            implementation(libs.kotlinx.coroutines.test)
            implementation(libs.ktor.client.mock)
        }

        // Ai World's scripts (1.0.97): the engine is plain Java, so it lives on the JVM side, which the APK shares.
        jvmMain.dependencies {
            implementation(libs.rhino)
        }

        // HTTP engines and SQL drivers are chosen by each application, not here,
        // so a JDBC driver never ends up inside the APK.
        jvmTest {
            kotlin.srcDir(anthropicWire)
        }
        jvmTest.dependencies {
            implementation(libs.sqldelight.driver.jvm)
            implementation(libs.anthropic.java)
            implementation(project.dependencies.platform(libs.jackson.bom))
        }
    }
}

sqldelight {
    databases {
        create("MasterToolDatabase") {
            packageName.set("com.kaiharimoto.mastertool.core.db")
            // `verifyMigrations` is deliberately left off: it requires a checked-in
            // .db snapshot of each old schema, and this plugin version registers no
            // task to produce one. `MigrationTest` makes the same assertion from
            // the test source set instead — it upgrades a real version 1 database
            // and compares the result against a freshly created one — which has the
            // advantage of running in the :core test job on every push.
        }
    }
}

// The parity suite answers for every lane of the Rust rewrite in the same process as the rest. In Gradle's own 512 MB it
// ran the heap out on CI (2026-12), and what failed was an app of the World's that had asked for almost nothing.
tasks.withType<Test>().configureEach {
    maxHeapSize = "2048m"
}

// WindowsScriptsExportTest writes this build's Windows scripts to build/windows-scripts for build-app.yml's "Windows
// scripts" job. Declared as an output, so a jvmTest restored from the build cache brings them back: without it a commit
// whose tests were already cached uploaded nothing and the job failed (run 48001060013, 2026-12-08).
tasks.matching { it.name == "jvmTest" }.configureEach {
    outputs.dir(layout.buildDirectory.dir("windows-scripts")).withPropertyName("windowsScripts")
}

// ParityFixturesTest compares fixtures/parity (the Rust rewrite's parity fixtures, docs/rust/R0.md) with what this build's
// Kotlin answers, and writes them when one of its two variables asks. Declared as inputs: with the build cache on, a
// jvmTest restored from it would otherwise pass without ever looking at the folder. With either variable set the test
// is asked to write, and a task that is up to date or restored from the cache writes nothing (a second NEUE_PARITY_OUT
// left its folder empty and said BUILD SUCCESSFUL), so then it always runs.
tasks.matching { it.name == "jvmTest" }.configureEach {
    inputs.dir(rootProject.layout.projectDirectory.dir("../fixtures/parity"))
        .withPropertyName("parityFixtures")
        .withPathSensitivity(PathSensitivity.RELATIVE)
    val parityWrite = providers.environmentVariable("NEUE_PARITY_WRITE").orElse("")
    val parityOut = providers.environmentVariable("NEUE_PARITY_OUT").orElse("")
    inputs.property("parityWrite", parityWrite)
    inputs.property("parityOut", parityOut)
    outputs.upToDateWhen { parityWrite.get().isEmpty() && parityOut.get().isEmpty() }
    outputs.doNotCacheIf("the parity fixtures are being written") { parityWrite.get().isNotEmpty() || parityOut.get().isNotEmpty() }
}

// Once the Rust app is the app (`fixtures/SWITCHED`, docs/rust/start/switch.md), it writes the kept answers, and a feature of its own
// moves them. A release of this app made in need is not red for that: the tests that hold those files to what Kotlin answers stand
// aside, each said, and every other test runs as before.
val switched = rootProject.layout.projectDirectory.file("../fixtures/SWITCHED").asFile
val heldToKotlin = listOf(
    "ParityFixturesTest",
    "OldDataFixtureTest",
    "WorldScriptsFixtureTest",
)
tasks.withType<Test>().configureEach {
    inputs.property("switched", switched.isFile)
    if (switched.isFile) {
        heldToKotlin.forEach { filter.excludeTestsMatching("*.$it") }
        doFirst { heldToKotlin.forEach { println("$it stands aside: fixtures/SWITCHED is there, so the files it holds are the Rust app's to write") } }
    }
}
