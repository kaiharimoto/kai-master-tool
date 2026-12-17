// R5's toolkit trial packed as an APK. The Rust library is built by cargo-ndk (one cdylib a target, Skia linked in from
// its prebuilt archive) into build/rustJniLibs/<abi>/libtrial.so, which the APK carries as its native libraries.
//
// Its identity is its own: an application id with no kaiharimoto in it, a version code neither scheme of the real APK
// ever made (the old one gave commit counts up to 281, the current one 100000 and above), and the Android Gradle
// plugin's own debug key, never the committed kai-master-tool.jks.

plugins {
    id("com.android.application") version "8.13.0"
}

val abis = providers.gradleProperty("trialAbis").get().split(',').map { it.trim() }.filter { it.isNotEmpty() }
val crate = rootDir.parentFile
val rustLibs = layout.buildDirectory.dir("rustJniLibs")

android {
    namespace = "trial.rustskia"
    compileSdk = 36
    // r27d, the NDK the trial was built with; cargo-ndk is handed the same one.
    ndkVersion = "27.3.13750724"

    defaultConfig {
        applicationId = "trial.rustskia.gameactivity"
        minSdk = 26
        targetSdk = 36
        versionCode = 50001
        versionName = "0.0.0-trial"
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
}

dependencies {
    // The version android-activity 0.6.1 is written against (its README). Its POM names no dependencies, though
    // GameActivity is an AppCompatActivity, so AppCompat is named here.
    implementation("androidx.games:games-activity:4.4.0")
    implementation("androidx.appcompat:appcompat:1.7.1")
    // AppCompat brings Kotlin's standard library at 1.8 and its old jdk8 module at 1.6; the BOM puts them at one version.
    implementation(platform("org.jetbrains.kotlin:kotlin-bom:1.8.22"))
}

val cargoNdk by tasks.registering(Exec::class) {
    description = "Builds the Rust library for each ABI with cargo-ndk."
    workingDir = crate
    val ndk = android.ndkDirectory.absolutePath
    environment("ANDROID_NDK_HOME", ndk)
    // skia-bindings reads ANDROID_NDK only to build Skia from source, which `no-compile` refuses; set for its sake.
    environment("ANDROID_NDK", ndk)
    commandLine(
        listOf("cargo", "ndk", "--platform", "26", "--output-dir", rustLibs.get().asFile.absolutePath) +
            abis.flatMap { listOf("--target", it) } +
            listOf("build", "--release", "--locked", "--lib"),
    )
    inputs.files(fileTree(crate.resolve("src")), crate.resolve("Cargo.toml"), crate.resolve("Cargo.lock"))
    inputs.property("abis", abis)
    outputs.dir(rustLibs)
}

tasks.named("preBuild") { dependsOn(cargoNdk) }
