// Put this at the end of rust/crates/neue-net/tests/sign_in.rs. It fails at a44cd4230.

/// A server may write any letter of the state by its number: "~" comes back from many as "%7E", and it is the same state.
#[test]
fn a_state_that_comes_back_encoded_is_the_same() {
    let port = port();
    let waits = thread::spawn(move || come_back_at(port, Duration::from_secs(2), ("<p>Back</p>", "a~b"), &|| false));
    assert!(ask(port, "/?state=a%7Eb&code=c").starts_with("HTTP/1.1 200"));
    assert!(waits.join().expect("ended").is_ok());
}
