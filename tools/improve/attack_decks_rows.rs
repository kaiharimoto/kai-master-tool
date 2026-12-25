// Critic A on B958: paste at the end of rust/crates/neue-pages/tests/decks.rs. A row must stand where it stands however far the list is scrolled.

fn critic_many(form: Form, size: (i32, i32), density: f32, letters: f32) -> Shelf {
    let mut shelf = Shelf::with(form, size, density, |hands| {
        let (a, b, x) = (ids(hands, &[0]), ids(hands, &[1]), ids(hands, &[2, 3]));
        (0..60)
            .map(|n| {
                let deck = if n % 2 == 0 {
                    let main = a.iter().cycle().take(6).chain(b.iter().cycle().take(6)).copied().collect();
                    Deck { main, extra: vec![x[0], x[0], x[1], x[1]], ..Deck::default() }
                } else {
                    Deck { main: a.clone(), ..Deck::default() }
                };
                stored(&format!("d{n}"), &format!("Deck {n}"), deck, NOW - n)
            })
            .collect()
    });
    let mut cards = shelf.hands.app.builder.cards.cards().to_vec();
    cards[0].archetype = Some("Made-up archetype".into());
    cards[1].archetype = Some("Made-up others".into());
    cards[2].frame_type = "fusion".into();
    cards[3].frame_type = "xyz".into();
    shelf.hands.app.builder.renew_pool(neue_core::search::card_index::CardIndex::build(cards));
    neue_pages::library::reread(&mut shelf.hands.app);
    shelf.hands.app.font_scale = letters;
    shelf.hands.lay_out();
    shelf
}

#[test]
fn critic_a_row_stands_where_it_stands_however_far_the_list_is_scrolled() {
    let mut bad = Vec::new();
    for (form, size, density) in [
        (Form::Phone { tall: true }, (720, 1560), 2.0),
        (Form::Phone { tall: false }, (1560, 720), 2.0),
        (Form::Tablet, (2560, 1600), 2.0),
        (Form::Desk, (1000, 720), 1.0),
        (Form::Desk, (1300, 900), 1.0),
        (Form::Desk, (1920, 1080), 1.0),
    ] {
        for letters in [1.0_f32, 1.3] {
            let mut shelf = critic_many(form, size, density, letters);
            let (list, at0) = {
                let l = shelf.hands.page.targets("scroll:").into_iter().find(|(n, _)| n.contains("decks")).expect("a list").0;
                let m = shelf.hands.page.scroll(&l).expect("scrolls").1;
                (l, m)
            };
            let mut stood = std::collections::BTreeMap::new();
            let (mut worst, mut most_now, mut high) = (0, at0, std::collections::BTreeSet::new());
            for by in (0..=at0).step_by(300) {
                shelf.hands.app.scrolls.insert(list.clone(), by as f32);
                shelf.hands.lay_out();
                most_now = shelf.hands.page.scroll(&list).expect("scrolls").1;
                for n in 0..60 {
                    let name = format!("decks:row:d{n}");
                    if let Some(r) = shelf.hands.page.whole(&name) {
                        let y = r[1] as i32 + by.min(most_now);
                        high.insert((n % 2, (r[3] - r[1]) as i32));
                        worst = worst.max((y - *stood.entry(n).or_insert(y)).abs());
                    }
                }
            }
            println!("{form:?} {size:?} {letters}: jumps {worst} px; most {at0} then {most_now}; heights (0 tagged, 1 plain) {high:?}");
            if worst > 1 { bad.push((format!("{form:?} {size:?} {letters}"), worst)); }
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}
