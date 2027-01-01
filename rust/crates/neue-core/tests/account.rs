//! Who pays for what is asked through a plan's program is what the program says, and nothing where it does not say (B1834).

use neue_core::ai::cli::account::{self, Account, Pays};

#[test]
fn claude_code_says_who_it_is_and_who_pays() {
    let of = |text: &str| account::of_claude(text);
    let pro = of(
        r#"{"loggedIn":true,"authMethod":"claude.ai","apiProvider":"firstParty","email":"robin@example.com","subscriptionType":"pro"}"#,
    );
    let plan = Some("Claude Pro".to_string());
    assert_eq!(pro, Account { signed_in: Some(true), pays: Pays::Plan, who: Some("robin@example.com".into()), plan });
    for (text, pays) in [
        (r#"{"loggedIn":true,"authMethod":"api_key","apiKeySource":"ANTHROPIC_API_KEY"}"#, Pays::Key),
        (
            r#"{"loggedIn":true,"authMethod":"claude.ai","subscriptionType":"max","apiKeySource":"ANTHROPIC_API_KEY"}"#,
            Pays::Key,
        ),
        (r#"{"loggedIn":true,"authMethod":"claude.ai","apiKeySource":"none"}"#, Pays::Plan),
        (r#"{"loggedIn":true,"authMethod":"oauth_token"}"#, Pays::Plan),
        (r#"{"loggedIn":true,"authMethod":"third_party"}"#, Pays::Unknown),
        (r#"{"loggedIn":true}"#, Pays::Unknown),
        (r#"{"loggedIn":false,"authMethod":"claude.ai"}"#, Pays::Unknown),
        ("Signed in, I think", Pays::Unknown),
    ] {
        assert_eq!(of(text).pays, pays, "{text}");
    }
    assert_eq!(of("no such command").signed_in, None);
    let both = of(r#"{"loggedIn":true,"subscriptionType":"max","apiKeySource":"x"}"#);
    assert_eq!(both.plan, None, "a plan that does not pay is not named");
}

#[test]
fn codex_says_who_pays_and_its_key_is_not_kept() {
    let of = |exit, text: &str| account::of_codex(exit, text);
    assert_eq!(of(0, "Logged in using ChatGPT").pays, Pays::Plan);
    let key = of(0, "Logged in using an API key - sk-made***up");
    assert_eq!(key.pays, Pays::Key);
    assert!(!format!("{key:?}").contains("sk-"));
    assert_eq!(of(0, "Logged in").pays, Pays::Unknown);
    assert_eq!(of(1, "Not logged in"), Account { signed_in: Some(false), ..Account::default() });
}
