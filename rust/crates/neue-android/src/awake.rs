//! What keeps the app alive out of sight, said by one notification (`Platform.keepAwake`): a desk followed, a sign-in the
//! browser is out for. The service runs while anything holds it, and shows the words of whatever came last.

use std::sync::{Mutex, PoisonError};

/// The holds, and what starts, changes and stops the service.
pub struct Awake {
    says: fn(Option<(&str, &str)>),
    held: Mutex<Vec<(&'static str, String, String)>>,
}

impl Awake {
    /// Nothing held, over the service `says` speaks to.
    pub const fn by(says: fn(Option<(&str, &str)>)) -> Self {
        Awake { says, held: Mutex::new(Vec::new()) }
    }

    /// `keepAwake(key, on, title, line)`: held for `key` with these words from now on; or no longer.
    pub fn hold(&self, key: &'static str, words: Option<(&str, &str)>) {
        // Kept while it is said, so what two threads say arrives in the order it was held.
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        held.retain(|(of, ..)| *of != key);
        held.extend(words.map(|(title, line)| (key, title.to_string(), line.to_string())));
        (self.says)(held.last().map(|(_, title, line)| (&**title, &**line)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static SAID: Mutex<Vec<String>> = Mutex::new(Vec::new());

    #[test]
    fn one_let_go_of_leaves_the_other_held() {
        let awake =
            Awake::by(|words| SAID.lock().expect("a list").push(format!("{:?}", words.map(|(title, _)| title))));
        awake.hold("desk", Some(("Following", "a line")));
        awake.hold("sign-in", Some(("Signing in", "a line")));
        awake.hold("sign-in", None);
        awake.hold("sign-in", Some(("Signing in", "a line")));
        awake.hold("desk", Some(("Following", "again")));
        awake.hold("desk", None);
        awake.hold("sign-in", None);
        let (desk, sign_in, none) = (r#"Some("Following")"#, r#"Some("Signing in")"#, "None");
        assert_eq!(*SAID.lock().expect("a list"), [desk, sign_in, desk, sign_in, desk, sign_in, none]);
    }
}
