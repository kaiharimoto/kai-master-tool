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
        // The platform verifier's Java component (docs/rust/R5.md, R5.2), which rustls-platform-verifier publishes as a
        // Maven repository on its own GitHub branch and nowhere else; for it alone. A machine that cannot reach GitHub
        // passes a copy of that branch's folder: -PneueVerifierRepository=file:///…/android-release-support/maven/
        maven {
            url = uri(
                providers.gradleProperty("neueVerifierRepository").getOrElse(
                    "https://github.com/rustls/rustls-platform-verifier/raw/maven-archive/android-release-support/maven/",
                ),
            )
            content { includeGroup("org.rustls") }
        }
    }
}

rootProject.name = "neue-android"
