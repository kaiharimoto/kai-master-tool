// The trial's APK: GameActivity from Google's Maven, and the Rust library cargo-ndk builds from the crate one folder up.
// Built with Gradle 8.14.3 itself (`gradle -p apk assembleDebug`), with no wrapper: the same Gradle as app/.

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

rootProject.name = "trial-android"
