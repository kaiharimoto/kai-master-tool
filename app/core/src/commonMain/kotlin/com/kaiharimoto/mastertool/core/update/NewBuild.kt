package com.kaiharimoto.mastertool.core.update

/** What this device is, as far as an update may ask: its system, that system's own version, and whether it runs 64-bit programs. */
data class Device(
    val os: DesktopOs,
    /** `System.getProperty("os.version")`; only a Mac's is read. */
    val osVersion: String = "",
    /** Android's `Build.SUPPORTED_64_BIT_ABIS` names one. */
    val has64Bit: Boolean = true,
)

/**
 * The new build of the same app, 2.0.0 and every version after it, which does not run everywhere this one does
 * (`docs/rust/R8.md`, "The last Kotlin release"). A device it cannot run on is never offered it, and is told why.
 */
object NewBuild {
    const val MAJOR = 2

    /** Whether [versionName] is the new build. */
    fun isIt(versionName: String): Boolean = (AppVersion.parse(versionName).numbers.firstOrNull() ?: 0) >= MAJOR

    /** Whether an update from [current] to [versionName] is the step onto it, for which the installer of [current] is kept. */
    fun begins(current: String, versionName: String): Boolean = isIt(versionName) && AppVersion.parse(current) != AppVersion.UNKNOWN && !isIt(current)

    /** What [versionName] needs that [device] has not; null when it runs there, or when nothing says that it does not. */
    fun missing(versionName: String, device: Device): String? = when {
        !isIt(versionName) -> null
        device.os == DesktopOs.ANDROID && !device.has64Bit -> "a 64-bit phone or tablet"
        device.os == DesktopOs.MAC && belowMac11(device.osVersion) -> "macOS 11"
        else -> null
    }

    /** `10.15.7`, and not `10.16`, which is what macOS 11 calls itself to a program built before it. */
    private fun belowMac11(osVersion: String): Boolean {
        val numbers = AppVersion.parse(osVersion).numbers
        val major = numbers.firstOrNull() ?: return false
        return major < 10 || (major == 10 && (numbers.getOrNull(1) ?: 0) < 16)
    }

    /** What the person reads in place of the offer. */
    fun words(versionName: String, needs: String, current: String, os: DesktopOs): String =
        "Neue $versionName needs $needs. This ${if (os == DesktopOs.MAC) "Mac" else "device"} stays on $current, which keeps working with your decks."
}
