// Neue (Rust preview) on Android packed as an APK. The Rust library is built by cargo-ndk (one cdylib an ABI, Skia
// linked in from its prebuilt archive) into build/rustJniLibs/<abi>/libneue_android.so.
//
// Its identity is its own and never the Kotlin APK's: an application id with no kaiharimoto in it, which the data wall
// refuses for the preview's folder anyway (neue-profile's android_plan); version codes of R5's own range (60000 and up:
// the Kotlin APK's old scheme gave commit counts up to 281 and its current one 100000 and above, the trial 50001); and
// the Android Gradle plugin's own debug key, never the committed kai-master-tool.jks. Nothing here is released: no Rust
// app is until the rewrite is finished (kai, 2026-12-16).

import com.android.build.api.instrumentation.AsmClassVisitorFactory
import com.android.build.api.instrumentation.ClassContext
import com.android.build.api.instrumentation.ClassData
import com.android.build.api.instrumentation.InstrumentationParameters
import com.android.build.api.instrumentation.InstrumentationScope
import java.util.Properties
import org.objectweb.asm.ClassVisitor
import org.objectweb.asm.MethodVisitor
import org.objectweb.asm.Opcodes

plugins {
    id("com.android.application") version "8.13.0"
}

val abis = providers.gradleProperty("neueAbis").get().split(',').map { it.trim() }.filter { it.isNotEmpty() }
val crate = rootDir.parentFile
val workspace = crate.parentFile.parentFile
val repository = workspace.parentFile
val rustLibs = layout.buildDirectory.dir("rustJniLibs")
val sceneAssets = layout.buildDirectory.dir("sceneAssets")
val noticeAssets = layout.buildDirectory.dir("noticeAssets")

// The app in the Kotlin APK's place (docs/rust/R8.md, docs/release/INSTALLERS.md): `-PneueTakesOver=<version>` gives the APK the
// Kotlin one's id, its version codes' own rule and its key, and the `takesOver` build type its launcher's name. For the
// switch's trial on an emulator, and one day the release. Nothing else passes it: such a build
// opens the Kotlin app's own data (neue-profile's `switched`).
val takesOver = providers.gradleProperty("neueTakesOver").orNull
// The preview by another version, for the walk that puts one release over another (tools/rewrite/update-walk-android.py).
val previews = providers.gradleProperty("neuePreview").orNull
val kotlinKeys = Properties().apply { repository.resolve("app/gradle.properties").inputStream().use { load(it) } }

android {
    namespace = "rs.neue.preview"
    compileSdk = 36
    // r27d, the NDK the trial was built with; cargo-ndk is handed the same one.
    ndkVersion = "27.3.13750724"

    defaultConfig {
        applicationId = "rs.neue.preview"
        minSdk = 26
        targetSdk = 36
        versionCode = 60001
        versionName = "0.0.0-r5"
        if (previews != null) {
            val (major, minor, patch) = previews.split('.').map(String::toInt)
            check(takesOver == null && major == 0) { "neuePreview is for the preview alone, below 1.0.0" }
            versionCode = 60001 + minor * 100 + patch
            versionName = previews
        }
        ndk { abiFilters += abis }
        // Where the browser hands back to the app (neue_core::edition).
        manifestPlaceholders["backTo"] = if (takesOver != null) "neuemastertool" else "neue-rust-preview"
        if (takesOver != null) {
            applicationId = "com.kaiharimoto.mastertool"
            val (major, minor, patch) = takesOver.split('.').map(String::toInt)
            // release.yml's: it only ever rises.
            versionCode = 100000 + major * 10000 + minor * 100 + patch
            versionName = takesOver
        }
    }

    signingConfigs {
        create("kotlins") {
            // An update signed by another key is refused by every device that has the app.
            storeFile = repository.resolve("app/androidApp").resolve(kotlinKeys.getProperty("mastertool.storeFile"))
            storePassword = kotlinKeys.getProperty("mastertool.storePassword")
            keyAlias = kotlinKeys.getProperty("mastertool.keyAlias")
            keyPassword = kotlinKeys.getProperty("mastertool.keyPassword")
        }
    }

    buildTypes {
        if (takesOver != null) {
            create("takesOver") {
                isMinifyEnabled = false
                signingConfig = signingConfigs.getByName("kotlins")
            }
        }
        // Debug signs with the plugin's own key (~/.android/debug.keystore, made on each machine's first build).
        debug { isMinifyEnabled = false }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    // The Rust library keeps the names of the workspace's own functions, which `keepOwnNames` below left in it and which the
    // plugin's strip would take out: a crash's frames are named on the device by them.
    // Packed small: laid in whole, the two libraries made a download of 173 MB where the Kotlin APK's is 35 (docs/release/SLOW.md).
    // The phone unpacks its own as it installs, and takes less room in all than both laid in whole.
    packaging {
        jniLibs {
            useLegacyPackaging = true
            keepDebugSymbols += "**/libneue_android.so"
        }
    }

    sourceSets["main"].jniLibs.srcDir(rustLibs)
    // Who wrote what the APK is built with, and their licences, which go with it as with every installer.
    sourceSets["main"].assets.srcDir(noticeAssets)
    // The Kotlin APK's own icon, from its own resources.
    if (takesOver != null) sourceSets["takesOver"].res.srcDir(repository.resolve("app/androidApp/src/main/res"))
    // The made-up studio scene (fixtures/ui/builder/: sixty made-up cards, a deck of them and their pictures), in the
    // debug APK alone, for the walk to seed the preview's own store with (`--ez neue.seed true`).
    sourceSets["debug"].assets.srcDir(sceneAssets)
}

/**
 * The text input's own classes write what they are handed to the device's log, whole and in a release too: a field's words, and a key's
 * or a password's. Each such call is taken out as the APK is packed: its two words are dropped, and the 0 it would have answered stands
 * in its place. `walk.sh` looks that no line of theirs is in the log.
 */
abstract class SaysNothing : AsmClassVisitorFactory<InstrumentationParameters.None> {
    override fun isInstrumentable(classData: ClassData) = classData.className.startsWith("com.google.androidgamesdk.gametextinput.")

    override fun createClassVisitor(classContext: ClassContext, nextClassVisitor: ClassVisitor): ClassVisitor {
        val api = instrumentationContext.apiVersion.get()
        return object : ClassVisitor(api, nextClassVisitor) {
            override fun visitMethod(access: Int, name: String?, of: String?, signature: String?, throws: Array<out String>?): MethodVisitor? {
                val next = super.visitMethod(access, name, of, signature, throws) ?: return null
                return object : MethodVisitor(api, next) {
                    override fun visitMethodInsn(opcode: Int, owner: String?, name: String?, of: String?, isInterface: Boolean) {
                        if (owner == "android/util/Log" && of == "(Ljava/lang/String;Ljava/lang/String;)I") {
                            super.visitInsn(Opcodes.POP2)
                            super.visitInsn(Opcodes.ICONST_0)
                        } else {
                            super.visitMethodInsn(opcode, owner, name, of, isInterface)
                        }
                    }
                }
            }
        }
    }
}

androidComponents {
    onVariants { variant -> variant.instrumentation.transformClassesWith(SaysNothing::class.java, InstrumentationScope.ALL) {} }
}

/**
 * The platform verifier's Java component at the version the workspace's lock names for rustls-platform-verifier-android
 * (its README: a version not the lock's can crash at run time). Read from Cargo.lock, never written here.
 */
val verifierVersion: String = run {
    val lock = workspace.resolve("Cargo.lock").readLines()
    val at = lock.indexOfFirst { it.trim() == "name = \"rustls-platform-verifier-android\"" }
    require(at >= 0) { "Cargo.lock names no rustls-platform-verifier-android" }
    lock.drop(at + 1).first { it.trim().startsWith("version = ") }.substringAfter('"').substringBefore('"')
}

dependencies {
    // The version android-activity 0.6.1 is written against (its README). Its POM names no dependencies, though
    // GameActivity is an AppCompatActivity, so AppCompat is named here.
    implementation("androidx.games:games-activity:4.4.0")
    implementation("androidx.appcompat:appcompat:1.7.1")
    // Edge to edge by Kotlin's own androidx.activity (androidxActivity in app/gradle/libs.versions.toml), held there by
    // neue-lanes/tests/crash_pins.rs. AppCompat alone brings 1.8.0, whose edge to edge leaves the window beside the
    // camera's cutout on a phone lying down: a black strip where Kotlin's app has paper.
    implementation("androidx.activity:activity:1.10.1")
    // AppCompat brings Kotlin's standard library at 1.8 and its old jdk8 module at 1.6; the BOM puts them at one version.
    implementation(platform("org.jetbrains.kotlin:kotlin-bom:1.8.22"))
    // QR codes read with the camera and out of pictures (R5.2), by Kotlin's own ZXing: the versions of
    // app/gradle/libs.versions.toml (zxing, zxingAndroid), held there by neue-lanes/tests/crash_pins.rs. Apache 2.0.
    implementation("com.google.zxing:core:3.5.4")
    implementation("com.journeyapps:zxing-android-embedded:4.3.0")
    // A take's camera, by Kotlin's own CameraX (`camerax` in app/gradle/libs.versions.toml), held there by
    // neue-lanes/tests/crash_pins.rs. Apache 2.0.
    implementation("androidx.camera:camera-core:1.5.3")
    implementation("androidx.camera:camera-camera2:1.5.3")
    implementation("androidx.camera:camera-lifecycle:1.5.3")
    // Android's certificate verifier for rustls (R5.2): the Java half of rustls-platform-verifier. MIT or Apache 2.0.
    implementation("org.rustls:rustls-platform-verifier:$verifierVersion")
}

if (takesOver != null) {
    tasks.register("readyToSign") {
        description = "All of the APK in the Kotlin one's place but its packing and its signature: every library is fetched by then."
        dependsOn(
            "mergeTakesOverNativeLibs", "stripTakesOverDebugSymbols", "mergeDexTakesOver", "mergeTakesOverJavaResource",
            "optimizeTakesOverResources", "compressTakesOverAssets", "compileTakesOverArtProfile", "lintVitalTakesOver",
        )
    }
}

val cargoNdk by tasks.registering(Exec::class) {
    description = "Builds the Rust library for each ABI with cargo-ndk, in the workspace."
    workingDir = workspace
    val ndk = android.ndkDirectory.absolutePath
    environment("ANDROID_NDK_HOME", ndk)
    // skia-bindings reads ANDROID_NDK only to build Skia from source, which its prebuilt archive spares.
    environment("ANDROID_NDK", ndk)
    // The World's script engine has its C headers read as it is built for Android (neue-script), by the NDK's own libclang.
    android.ndkDirectory.resolve("toolchains/llvm/prebuilt").listFiles().orEmpty()
        .flatMap { listOf(it.resolve("musl/lib"), it.resolve("lib")) }
        .firstOrNull { dir -> dir.listFiles().orEmpty().any { it.name.startsWith("libclang.") } }
        ?.let { environment("LIBCLANG_PATH", it.absolutePath) }
    // What the app calls itself, and holds a newer version against.
    (takesOver ?: previews)?.let { environment("NEUE_VERSION", it) }
    commandLine(
        listOf("cargo", "ndk", "--platform", "26", "--output-dir", rustLibs.get().asFile.absolutePath) +
            abis.flatMap { listOf("--target", it) } +
            listOf("build", "--release", "--locked", "-p", "neue-android", "--lib") +
            // The app itself, by its own name and its own releases (neue_core::edition).
            (if (takesOver != null) listOf("--features", "switched") else emptyList()),
    )
    // Cargo decides what is fresh: the library depends on half the workspace.
    outputs.upToDateWhen { false }
    outputs.dir(rustLibs)
}

/**
 * The library the APK ships, stripped of every name but the workspace's own functions' (docs/rust/R5.md, R5.3): with them a
 * panic's backtrace and Android's trace of a native crash name those frames on the device, for a third of a megabyte an ABI
 * where every name is three. The library as it was linked stays in the workspace's target/ and is copied to
 * build/rustSymbols/<abi>/, with the build id a report's frames carry, for naming the rest (README.md).
 */
val keepOwnNames by tasks.registering {
    description = "Strips the Rust library of every name but the workspace's own."
    dependsOn(cargoNdk)
    val libs = rustLibs.get().asFile
    val symbols = layout.buildDirectory.dir("rustSymbols").get().asFile
    val prebuilt = android.ndkDirectory.resolve("toolchains/llvm/prebuilt")
    val built = abis
    outputs.upToDateWhen { false }
    doLast {
        val strip = prebuilt.listFiles().orEmpty().map { it.resolve("bin/llvm-strip") }.first { it.exists() }
        for (abi in built) {
            val whole = symbols.resolve("$abi/libneue_android.so")
            libs.resolve("$abi/libneue_android.so").copyTo(whole, overwrite = true)
            val command = listOf(
                strip.path, "--strip-unneeded", "--wildcard", "--keep-symbol=*neue_*",
                "-o", libs.resolve("$abi/libneue_android.so").path, whole.path,
            )
            val ended = ProcessBuilder(command).inheritIO().start().waitFor()
            require(ended == 0) { "llvm-strip ended with $ended for $abi" }
        }
    }
}

val copyScene by tasks.registering(Sync::class) {
    description = "Copies the made-up studio scene into the debug APK's assets."
    from(repository.resolve("fixtures/ui/builder")) {
        include("pool.json", "deck.ydkx", "art/*.png")
    }
    into(sceneAssets.map { it.dir("scene") })
}

val copyNotices by tasks.registering(Sync::class) {
    description = "Copies the notices of everything the app is built with into the APK's assets."
    from(workspace.resolve("packaging/THIRD-PARTY.txt"))
    into(noticeAssets.map { it.dir("licences") })
}

tasks.named("preBuild") { dependsOn(keepOwnNames, copyScene, copyNotices) }
