//! Google's free limit is said in a sentence, and no other failure is taken for it (B1839).

use neue_core::ai::wire::google_limit::said;

#[test]
fn the_free_limit_is_a_sentence_and_which_it_is_where_google_says() {
    let whole = |more: &str| {
        format!(
            "HTTP 429: You exceeded your current quota. Quota exceeded for metric: made.up/generate_content_free_tier_requests, limit: 20 {more}"
        )
    };
    let of = |message: &str| said(message, "gemini").unwrap_or_default();
    assert!(of(&whole("")).starts_with("Google's free limit is reached, for this minute or for today."));
    assert!(of(&whole("GenerateRequestsPerDayPerProject")).contains("for today is reached. Ask again tomorrow"));
    assert!(of(&whole("GenerateRequestsPerMinute")).contains("for this minute is reached. Ask again in a minute"));
    assert_eq!(said(&whole(""), "openrouter"), None);
    assert_eq!(said("HTTP 429: Too many requests", "gemini"), None, "a paid key's own limit");
    assert_eq!(said("HTTP 400: free_tier", "gemini"), None);
}
