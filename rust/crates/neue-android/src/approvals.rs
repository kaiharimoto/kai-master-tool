//! How the phone's owner answered an approval's prompt (`ApprovalPrompt.kt`, `PhoneKeys.approvalSignature`), by the numbers
//! Java says it with (`apk/.../PhoneKeys.java`): the signature of a yes, and everything else a refusal in Kotlin's words.

use neue_core::ai::remote::approval_key_plan::{INVALIDATED, NO_LOCK};

/// Said, and signed.
pub const SIGNED: i32 = 0;
/// The owner said no, or the prompt went with its screen.
pub const SAID_NO: i32 = 1;
/// The system's prompt ended by itself, and says how.
pub const PROMPT_ERROR: i32 = 2;
/// There is no approval key.
pub const NOT_PAIRED: i32 = 3;
/// A new finger or face wiped the key.
pub const KEY_WIPED: i32 = 4;
/// The prompt gave no signature back.
pub const NO_SIGNATURE: i32 = 5;
/// The app is not on the screen, and a prompt is its own.
pub const NOT_OPEN: i32 = 6;
/// The phone has no screen lock any more.
pub const UNLOCKED: i32 = 7;

/// The signature of a yes; or why there is none. A yes with no signature is none.
///
/// # Errors
///
/// Whatever else was answered, and any number Java never says.
pub fn answer(outcome: i32, said: &str, signature: Option<Vec<u8>>) -> Result<Vec<u8>, String> {
    let none = "The phone could not sign: try again.".to_string();
    Err(match (outcome, signature) {
        (SIGNED, Some(signature)) if !signature.is_empty() => return Ok(signature),
        (SIGNED | NO_SIGNATURE, _) => none,
        (SAID_NO, _) => "Not approved.".to_string(),
        (PROMPT_ERROR, _) => format!("Not approved: {said}"),
        (NOT_PAIRED, _) => "This phone is not paired with a desk.".to_string(),
        (KEY_WIPED, _) => INVALIDATED.to_string(),
        (NOT_OPEN, _) => "Open Neue to approve.".to_string(),
        (UNLOCKED, _) => NO_LOCK.to_string(),
        _ if said.is_empty() || said == "null" => none,
        _ => said.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_yes_with_its_signature_is_one() {
        let signed = || Some(vec![1, 2, 3]);
        assert_eq!(answer(SIGNED, "", signed()), Ok(vec![1, 2, 3]));
        for outcome in (-1..=9).filter(|o| *o != SIGNED) {
            assert!(answer(outcome, "said", signed()).is_err(), "{outcome}");
        }
        for none in [None, Some(Vec::new())] {
            assert_eq!(answer(SIGNED, "", none), Err("The phone could not sign: try again.".into()));
        }
    }

    #[test]
    fn a_refusal_is_in_kotlins_words() {
        let why = |outcome, said| answer(outcome, said, None).expect_err("a refusal");
        assert_eq!(why(SAID_NO, ""), "Not approved.");
        assert_eq!(why(PROMPT_ERROR, "Too many attempts"), "Not approved: Too many attempts");
        assert_eq!(why(NOT_PAIRED, ""), "This phone is not paired with a desk.");
        assert_eq!((why(KEY_WIPED, ""), why(UNLOCKED, "")), (INVALIDATED.into(), NO_LOCK.into()));
        assert_eq!(why(NOT_OPEN, ""), "Open Neue to approve.");
        assert_eq!(why(8, "Key user not authenticated"), "Key user not authenticated");
        assert_eq!(why(8, "null"), "The phone could not sign: try again.");
    }

    /// The numbers and the plans' names are Java's too.
    #[test]
    fn java_says_the_same_numbers() {
        use neue_core::ai::remote::approval_key_plan::{ApprovalKeyPlan as Plan, VALIDITY_SECONDS};
        let java = include_str!("../apk/src/main/java/rs/neue/preview/PhoneKeys.java");
        let numbers = [
            ("SIGNED", SIGNED),
            ("SAID_NO", SAID_NO),
            ("PROMPT_ERROR", PROMPT_ERROR),
            ("NOT_PAIRED", NOT_PAIRED),
            ("INVALIDATED", KEY_WIPED),
            ("NO_SIGNATURE", NO_SIGNATURE),
            ("NOT_OPEN", NOT_OPEN),
            ("NO_LOCK", UNLOCKED),
        ];
        for (name, number) in numbers {
            assert!(java.contains(&format!("private static final int {name} = {number};")), "{name}");
        }
        for plan in [Plan::PerUseAny, Plan::PerUseBiometric, Plan::CredentialWindow] {
            let name = plan.name();
            assert!(java.contains(&format!("private static final String {name} = \"{name}\";")), "{name}");
        }
        assert!(java.contains(&format!("setUserAuthenticationValidityDurationSeconds({VALIDITY_SECONDS})")));
    }
}
