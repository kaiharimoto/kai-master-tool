// Neue (Rust preview) on Android packed as an APK. The Rust library is built by cargo-ndk (one cdylib an ABI, Skia
// linked in from its prebuilt archive) into build/rustJniLibs/<abi>/libneue_android.so.
//
// Its identity is its own and never the Kotlin APK's: an application id with no kaiharimoto in it, which the data wall
// refuses for the preview's folder anyway (neue-profile's android_plan); version codes of R5's own range (60000 and up:
// the Kotlin APK's old scheme gave commit counts up to 281 and its current one 100000 and above, the trial 50001); and
// the Android Gradle plugin's own debug key, never the committed kai-master-tool.jks. Nothing here is released: no Rust
// app is until the rewrite is finished (kai, 2026-12-16).

plugins {
    id("com.android.application") version "8.13.0"
}

val abis = providers.gradleProperty("neueAbis").get().split(',').map { it.trim() }.filter { it.isNotEmpty() }
val crate = rootDir.parentFile
val workspace = crate.parentFile.parentFile
val repository = workspace.parentFile
val rustLibs = layout.buildDirectory.dir("rustJniLibs")
val sceneAssets = layout.buildDirectory.dir("sceneAssets")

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
        ndk { abiFilters += abis }
    }

    buildTypes {
        // Debug signs with the plugin's own key (~/.android/debug.keystore, made on each machine's first build).
        debug { isMinifyEnabled = false }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    sourceSets["main"].jniLibs.srcDir(rustLibs)
    // The made-up studio scene (fixtures/ui/builder/: sixty made-up cards, a deck of them and their pictures), in the
    // debug APK alone, for the walk to seed the preview's own store with (`--ez neue.seed true`).
    sourceSets["debug"].assets.srcDir(sceneAssets)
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
    // AppCompat brings Kotlin's standard library at 1.8 and its old jdk8 module at 1.6; the BOM puts them at one version.
    implementation(platform("org.jetbrains.kotlin:kotlin-bom:1.8.22"))
    // QR codes read with the camera and out of pictures (R5.2), by Kotlin's own ZXing: the versions of
    // app/gradle/libs.versions.toml (zxing, zxingAndroid), held there by neue-lanes/tests/crash_pins.rs. Apache 2.0.
    implementation("com.google.zxing:core:3.5.4")
    implementation("com.journeyapps:zxing-android-embedded:4.3.0")
    // Android's certificate verifier for rustls (R5.2): the Java half of rustls-platform-verifier. MIT or Apache 2.0.
    implementation("org.rustls:rustls-platform-verifier:$verifierVersion")
}

val cargoNdk by tasks.registering(Exec::class) {
    description = "Builds the Rust library for each ABI with cargo-ndk, in the workspace."
    workingDir = workspace
    val ndk = android.ndkDirectory.absolutePath
    environment("ANDROID_NDK_HOME", ndk)
    // skia-bindings reads ANDROID_NDK only to build Skia from source, which its prebuilt archive spares.
    environment("ANDROID_NDK", ndk)
    commandLine(
        listOf("cargo", "ndk", "--platform", "26", "--output-dir", rustLibs.get().asFile.absolutePath) +
            abis.flatMap { listOf("--target", it) } +
            listOf("build", "--release", "--locked", "-p", "neue-android", "--lib"),
    )
    // Cargo decides what is fresh: the library depends on half the workspace.
    outputs.upToDateWhen { false }
    outputs.dir(rustLibs)
}

val copyScene by tasks.registering(Sync::class) {
    description = "Copies the made-up studio scene into the debug APK's assets."
    from(repository.resolve("fixtures/ui/builder")) {
        include("pool.json", "deck.ydkx", "art/*.png")
    }
    into(sceneAssets.map { it.dir("scene") })
}

tasks.named("preBuild") { dependsOn(cargoNdk, copyScene) }
