/// Whatever an app that knows every field writes, nothing in it is taken for left out: emptied, turned back or taken out, it is so.
#[test]
fn nothing_an_app_knows_is_a_strangers() {
    let subset = |whole: &Object, sent: &Object| {
        fn all(whole: &Element, sent: &Element, at: &str) {
            match (whole, sent) {
                (Element::Object(w), Element::Object(s)) => {
                    for (k, v) in w.entries() {
                        all(v, s.get(k).unwrap_or_else(|| panic!("{at}.{k} is taken for a stranger's")), &format!("{at}.{k}"));
                    }
                }
                (Element::Array(w), Element::Array(s)) if w.len() == s.len() => {
                    w.iter().zip(s).for_each(|(w, s)| all(w, s, &format!("{at}[]")));
                }
                _ => {}
            }
        }
        all(&Element::Object(whole.clone()), &Element::Object(sent.clone()), "");
    };
    let odd = ["null", "0", "-7", "99999", "true", "\"\"", "\"no such word\"", "[]", "{}", "[{}]"];
    let pair = Pair::new();
    let app = &mut *pair.desk.app.borrow_mut();
    let web = r#"{"id":"w","name":"A field","notes":"n","entries":[{"deckId":"a","share":50,"mine":true},{"deckId":"b"}],"updatedAtEpochMs":5}"#;
    let prep = app.with(|p: &mut crate::prep::Prep, _| neue_core::stored::documents::prep_text(p.doc())).expect("prep");
    let prep = known("", &prep);
    let settings = window::here(app).expect("here").settings;
    let web = {
        let whole = window::made_alone(WEB, web.as_bytes()).expect("asked").expect("a web");
        to_text(&Element::Object(whole))
    };
    let mut read_so_many = 0;
    for (path, text) in [(SETTINGS, settings), (PREP, prep), (WEB, web)] {
        let doc = read(&text);
        let mut tried = vec![doc.clone()];
        for (k, v) in doc.entries() {
            for odd in odd {
                let mut o = doc.clone();
                o.put(k, parse_strict(odd).expect("json"));
                tried.push(o);
                if let Element::Object(inner) = v {
                    for (deep, _) in inner.entries() {
                        let (mut o, mut inner) = (doc.clone(), inner.clone());
                        inner.put(deep, parse_strict(odd).expect("json"));
                        o.put(k, Element::Object(inner));
                        tried.push(o);
                    }
                }
            }
        }
        for sent in tried {
            // As that app writes what it read: its own words of it, in full.
            let Ok(Some(written)) = window::made_alone(path, to_text(&Element::Object(sent)).as_bytes()) else { continue };
            read_so_many += 1;
            let again = window::made_alone(path, to_text(&Element::Object(written.clone())).as_bytes());
            subset(&again.expect("asked").expect("it reads"), &written);
        }
    }
    assert!(read_so_many > 200, "{read_so_many}");
}
