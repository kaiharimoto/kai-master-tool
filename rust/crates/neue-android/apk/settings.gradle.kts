// Neue (Rust preview) on Android (docs/rust/R5.md): GameActivity from Google's Maven, the Rust library cargo-ndk builds
// from the workspace two folders up, and the made-up scene for the walk. Built with Gradle 8.14.3 itself
// (`gradle -p apk assembleDebug`), with no wrapper: the same Gradle as app/ and the trial.

pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        mavenCentral()
    }
}

rootProject.name = "neue-android"
