package com.kaiharimoto.mastertool.core.ai.remote

/**
 * How the phone's approval key is guarded, by what the phone offers (O.3e; the review of b68f50a8). The APK runs from API
 * 26, and per-use keys that a device credential may unlock exist only from API 30:
 *
 * - **API 30+**: per use, biometric or the device's own credential, through `BiometricPrompt`'s `CryptoObject`.
 * - **API 28–29 with biometrics enrolled**: per use, biometric only (the framework's `BiometricPrompt`, API 28; no
 *   androidx dependency, whose prompt would need the APK's activity to become a `FragmentActivity`).
 * - **API 26–27, or 28–29 without**: usable for [VALIDITY_SECONDS] after the device credential (`KeyguardManager`'s
 *   confirm screen).
 * - **No screen lock**: no key at all — pairing is refused with [NO_LOCK], never an unguarded key.
 *
 * A key a biometric enrolment invalidated is gone: the phone pairs again ([INVALIDATED]); the desk never accepts the old
 * approval key again, since it is no longer pinned.
 */
enum class ApprovalKeyPlan {
    PER_USE_ANY, PER_USE_BIOMETRIC, CREDENTIAL_WINDOW, REFUSE;

    /** A plan, and the words why there is none when it is [REFUSE]. */
    data class Reading(val plan: ApprovalKeyPlan, val why: String? = null)

    companion object {
        const val VALIDITY_SECONDS = 60
        const val NO_LOCK = "Set a screen lock on this phone first: approvals are signed only after you unlock it."
        const val INVALIDATED = "This phone's fingerprints or face changed, so its approval key was wiped. Pair it with the desk again."

        const val UNREADABLE = "This phone could not say how it locks: approvals are not possible here."

        /**
         * The plan read off the phone (a4b6f6fe's review): [screenLock] and [biometricEnrolled] ask the platform, and either
         * may throw (a missing permission, a vendor's service). A lock that cannot be read is [REFUSE] with [UNREADABLE];
         * biometrics that cannot be read count as none, which leaves the credential's own screen — still the owner's yes.
         * Never a throw into the screen that asked.
         */
        fun read(api: Int, screenLock: () -> Boolean, biometricEnrolled: () -> Boolean): Reading {
            val lock = runCatching(screenLock).getOrElse { return Reading(REFUSE, UNREADABLE) }
            if (!lock) return Reading(REFUSE, NO_LOCK)
            val plan = of(api, true, runCatching(biometricEnrolled).getOrDefault(false))
            return Reading(plan)
        }

        fun of(api: Int, screenLock: Boolean, biometricEnrolled: Boolean): ApprovalKeyPlan = when {
            !screenLock -> REFUSE
            api >= 30 -> PER_USE_ANY
            api >= 28 && biometricEnrolled -> PER_USE_BIOMETRIC
            else -> CREDENTIAL_WINDOW
        }
    }
}
