// For the end of neue-pages/src/sync/tests/gone.rs, a reading of B1100 (b48b7e4ad): what damaged marks cost where nothing else is wrong.
// It prints a line for each case with the marks whole and damaged; the two halves should be the same. With b48b7e4ad laid on e00a76c82
// they are not: "desk edits" ends with the older text on both. With a folder lost only where it has no mark of its own, they are.

#[test]
fn mine_damaged_marks_alone() {
    const W: &str = "world/w/files/one.js";
    const P: &str = "ai/playbooks/a.json";
    const M: &str = "ai/MEMORY.md";
    let play = |id: &str, body: &str, at: i64| format!(r#"{{"id":"{id}","kind":"LINE","title":"{id}","body":"{body}","updatedAt":{at}}}"#);
    let book = |plays: &[String]| format!(r#"{{"deckId":"a","entries":[{}]}}"#, plays.join(","));
    type Does = fn(&Device, &str, &str);
    let write: Does = |d, at, text| d.write(at, text);
    let delete: Does = |d, at, _| d.root.remove_file(at).expect("there");
    let nothing: Does = |_, _, _| {};
    let base = |at: &str| match at { P => book(&[play("one", "first", 5), play("two", "first", 5)]), M => "- [2027-12-01] one\n- [2027-12-01] two\n".to_string(), _ => "base".to_string() };
    let desk_text = |at: &str| match at { P => book(&[play("one", "desk", 9)]), M => "- [2027-12-01] one\n- [2027-12-02] desk\n".to_string(), _ => "desk".to_string() };
    let phone_text = |at: &str| match at { P => book(&[play("one", "first", 5), play("two", "first", 5), play("three", "phone", 9)]), M => "- [2027-12-01] one\n- [2027-12-01] two\n- [2027-12-02] phone\n".to_string(), _ => "phone".to_string() };
    for damaged in [false, true] {
        for at in [W, P, M] {
            for (name, desk, phone) in [
                ("phone deletes", nothing, delete), ("desk deletes", delete, nothing), ("desk edits", write, nothing), ("phone edits", nothing, write),
                ("desk edits, phone later", write, write), ("desk edits, phone deletes", write, delete), ("phone edits, desk deletes", delete, write),
            ] {
              for phone_first in [true, false] {
                let pair = Pair::new();
                pair.desk.write(at, &base(at));
                pair.settle();
                pair.settle();
                NOW.set(NOW.get() + 60_000);
                desk(&pair.desk, at, &desk_text(at));
                NOW.set(NOW.get() + 60_000);
                phone(&pair.phone, at, &phone_text(at));
                NOW.set(NOW.get() + 60_000);
                if damaged { pair.desk.write("sync/folders.json", "\0\0\0"); }
                if phone_first { pair.sync(&pair.phone); }
                for _ in 0..3 { NOW.set(NOW.get() + 1_000); pair.sync(&pair.desk); pair.sync(&pair.phone); }
                let short = |t: Option<String>| t.map_or("gone".into(), |t| if at == P { ["desk","first","two","three"].iter().filter(|w| t.contains(&format!("\"{w}\""))).copied().collect::<Vec<_>>().join("+") } else { t.replace("- [2027-12-0", "").replace('\n', ";") });
                let aside: Vec<String> = [&pair.desk, &pair.phone].iter().flat_map(|d| d.root.files("sync/kept").unwrap_or_default().into_iter().map(|f| format!("{}:{}", d.name, f.rsplit('/').next().unwrap_or("").to_string()))).collect();
                println!("MINE {} {at:24} {name:26} phone first {phone_first:5}: desk [{}] phone [{}] {aside:?}", if damaged {"DAMAGED"} else {"whole  "}, short(pair.desk.read(at)), short(pair.phone.read(at)));
              }
            }
        }
    }
}
