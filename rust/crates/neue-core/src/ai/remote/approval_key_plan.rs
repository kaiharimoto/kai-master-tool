//! `core/ai/remote/ApprovalKeyPlan.kt`: how the phone's approval key is guarded, by what the phone offers: never by nothing.
//!
//! Parity lane: `remote-door`.

/// `ApprovalKeyPlan`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApprovalKeyPlan {
    /// `PER_USE_ANY`: each use, by biometrics or the device's own credential.
    PerUseAny,
    /// `PER_USE_BIOMETRIC`.
    PerUseBiometric,
    /// `CREDENTIAL_WINDOW`: for a moment after the credential.
    CredentialWindow,
    /// `REFUSE`: no key at all.
    Refuse,
}

/// `ApprovalKeyPlan.VALIDITY_SECONDS`.
pub const VALIDITY_SECONDS: i32 = 60;
/// `ApprovalKeyPlan.NO_LOCK`.
pub const NO_LOCK: &str = "Set a screen lock on this phone first: approvals are signed only after you unlock it.";
/// `ApprovalKeyPlan.INVALIDATED`.
pub const INVALIDATED: &str =
    "This phone's fingerprints or face changed, so its approval key was wiped. Pair it with the desk again.";
/// `ApprovalKeyPlan.UNREADABLE`.
pub const UNREADABLE: &str = "This phone could not say how it locks: approvals are not possible here.";

impl ApprovalKeyPlan {
    /// `name`.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::PerUseAny => "PER_USE_ANY",
            Self::PerUseBiometric => "PER_USE_BIOMETRIC",
            Self::CredentialWindow => "CREDENTIAL_WINDOW",
            Self::Refuse => "REFUSE",
        }
    }
}

/// `ApprovalKeyPlan.of(api, screenLock, biometricEnrolled)`.
#[must_use]
pub fn of(api: i32, screen_lock: bool, biometric_enrolled: bool) -> ApprovalKeyPlan {
    if !screen_lock {
        ApprovalKeyPlan::Refuse
    } else if api >= 30 {
        ApprovalKeyPlan::PerUseAny
    } else if api >= 28 && biometric_enrolled {
        ApprovalKeyPlan::PerUseBiometric
    } else {
        ApprovalKeyPlan::CredentialWindow
    }
}

/// `ApprovalKeyPlan.read(api, screenLock, biometricEnrolled)`: the plan, and why there is none. Each asks the platform, and
/// none is one that could not say: a lock that cannot be read refuses, biometrics that cannot be read count as none.
#[must_use]
pub fn read(
    api: i32,
    screen_lock: impl FnOnce() -> Option<bool>,
    biometric_enrolled: impl FnOnce() -> Option<bool>,
) -> (ApprovalKeyPlan, Option<&'static str>) {
    match screen_lock() {
        None => (ApprovalKeyPlan::Refuse, Some(UNREADABLE)),
        Some(false) => (ApprovalKeyPlan::Refuse, Some(NO_LOCK)),
        Some(true) => (of(api, true, biometric_enrolled().unwrap_or(false)), None),
    }
}
