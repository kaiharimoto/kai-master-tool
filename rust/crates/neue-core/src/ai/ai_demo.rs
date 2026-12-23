//! `core/ai/AiDemo.kt`: the "What can you do?" demo: scripted scenes the chat plays like a conversation, with no model asked.
//! Every card named is a printed one, so the lane holds the words by their SHA-256.
//!
//! Parity lane: `ai-eval-sets`.

/// `AiDemo.Scene`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scene {
    /// Its title.
    pub title: &'static str,
    /// What it shows.
    pub caption: &'static str,
    /// The person's message.
    pub person: &'static str,
    /// What Ai does, a line each.
    pub activity: &'static [&'static str],
    /// Its reply, in the chat's own markdown.
    pub reply: &'static str,
}

/// `AiDemo.scenes`.
pub static SCENES: [Scene; 7] = [
    Scene {
        title: "Build a deck",
        caption: "Ask for a deck and Ai builds it in the builder, grouped by role.",
        person: "Build me a Snake-Eye deck for my locals. Forty cards, and I own every hand trap.",
        activity: &[
            "Searched 14 cards for \u{201c}Snake-Eye\u{201d}",
            "Read 6 recent Snake-Eye lists on YGOPRODeck",
            "Created \u{201c}Snake-Eye 40\u{201d}",
            "Added 3 \u{d7} Snake-Eye Ash",
            "Added 3 \u{d7} Ash Blossom & Joyous Spring",
            "Set 5 groups: Starters, Extenders, Engine, Hand traps, Board breakers",
        ],
        reply: "Done, and it's open in the builder. **\u{201c}Snake-Eye 40\u{201d}** is built the way the recent tops play it:\n\n- **Starters**: [[Snake-Eye Ash]], [[Snake-Eye Oak]] and [[Diabellstar the Black Witch]] each start the combo alone.\n- **Extenders**: a light [[Fiendsmith Engraver]] package, so one hand trap doesn't end your turn.\n- **Hand traps**: [[Ash Blossom & Joyous Spring]], [[Infinite Impermanence]], [[Called by the Grave]] and [[Effect Veiler]].\n- **Board breakers**: [[Triple Tactics Talent]] and [[Harpie's Feather Duster]] for the games you go second.\n\nI grouped it by role, so press Groups to see the shape. Want me to check the odds before you sleeve it?",
    },
    Scene {
        title: "Assess it with odds",
        caption: "Ai counts roles and works out how often a hand opens them.",
        person: "How often do I actually open a starter?",
        activity: &[
            "Read \u{201c}Snake-Eye 40\u{201d}",
            "Counted 13 starters, 9 hand traps, 2 bricks",
            "Calculated opening odds for 5 and 6 cards",
        ],
        reply: "Good news, genius-approved: you open a starter **87.7%** of the time going first.\n\n| Role | In deck | Going first | Going second |\n|---|---|---|---|\n| Starter | 13 | 87.7% | 92.3% |\n| Hand trap | 9 | 74.2% | 80.8% |\n| Brick | 2 | 23.7% | 28.1% |\n\n```chart\n{\"type\":\"bar\",\"title\":\"Opening at least one\",\"labels\":[\"Starter\",\"Hand trap\",\"Brick\"],\"series\":[{\"name\":\"Going first\",\"values\":[87.7,74.2,23.7]},{\"name\":\"Going second\",\"values\":[92.3,80.8,28.1]}],\"unit\":\"%\"}\n```\n\nThe two bricks show up in almost a quarter of your hands. Cut one for a 14th starter and the brick rate drops to 12.5%.",
    },
    Scene {
        title: "Read the meta",
        caption: "Ai reads recent tournament decklists and groups them into strategies.",
        person: "What's been topping lately?",
        activity: &[
            "Read 60 tournament decks from YGOPRODeck (TCG, regionals and up, last 30 days)",
            "Grouped them into 7 strategies by the cards they play",
        ],
        reply: "Here's what has been topping, from 60 lists at regionals and up over the last 30 days (demo numbers here; ask me and I'll read the live ones). These are shares of top cuts, so strong decks look bigger than they are at the tables:\n\n```chart\n{\"type\":\"hbar\",\"title\":\"Share of top results\",\"labels\":[\"Snake-Eye\",\"Fiendsmith\",\"Yubel\",\"Tenpai Dragon\",\"Branded\",\"Other\"],\"series\":[{\"name\":\"Share\",\"values\":[24,19,14,11,9,23]}],\"unit\":\"%\"}\n```\n\nTwo decks make up over 40%, and both lean on searches from the Deck, so [[Ash Blossom & Joyous Spring]] stays a three-of. The \"Other\" slice is wide, which is why a flexible hand trap like [[Infinite Impermanence]] beats a narrow tech. Shall I turn this into a web for your event?",
    },
    Scene {
        title: "Build a web of the field",
        caption: "The expected field becomes a web on the Format page, your deck starred.",
        person: "Yes. Make a web for my regional on October 18.",
        activity: &[
            "Read the tops: 7 strategies, 86% of top cuts",
            "Created web \u{201c}Regional, Oct 18\u{201d}",
            "Imported 6 decks with their shares",
            "Starred \u{201c}Snake-Eye 40\u{201d} as yours",
            "Wrote the web's notes",
        ],
        reply: "Your web **\u{201c}Regional, Oct 18\u{201d}** is on the Format page: six strategies covering 86% of the top cuts, each imported from its most typical list, with your **Snake-Eye 40** starred.\n\nI wrote notes for every deck: its plan, its choke points, and what it fears. The short version:\n\n1. **Snake-Eye mirror** (24%): whoever resolves [[Diabellstar the Black Witch]] first usually wins.\n2. **Fiendsmith** (19%): stop [[Fiendsmith Engraver]]'s search and the turn gets small.\n3. **Yubel** (14%): your hardest matchup on paper; it grinds and punishes attacks.\n\nWant siding plans for the top three next?",
    },
    Scene {
        title: "Side against a matchup",
        caption: "A siding plan per turn, from your own Side Deck, with the why.",
        person: "What do I side going second against Fiendsmith?",
        activity: &[
            "Read the siding for \u{201c}Snake-Eye 40\u{201d} against \u{201c}Fiendsmith\u{201d}",
            "Checked rulings for 4 cards",
            "Saved the plan going second",
        ],
        reply: "Going second against Fiendsmith, you want to break their board and stop the turn before it gets there. Saved to the Siding page:\n\n```compare\nOut:\n1 Droll & Lock Bird\n1 Effect Veiler\n1 Called by the Grave\nIn:\n2 Nibiru, the Primal Being\n1 Evenly Matched\n```\n\nWhy, in one line for the table: their turn is Special Summon after Special Summon, so [[Nibiru, the Primal Being]] lands after the fifth, and [[Evenly Matched]] cleans up whatever is left. [[Ash Blossom & Joyous Spring]] stays in for [[Fiendsmith Engraver]]'s search.",
    },
    Scene {
        title: "Teach it your deck",
        caption: "Fine Tuning: teach Ai your deck, or let it study the cards itself. Either way it writes a guide it keeps.",
        person: "Tune: I want you to really know this deck.",
        activity: &[
            "Read \u{201c}Snake-Eye 40\u{201d}",
            "Read the deck's guide (empty)",
            "Planned 12 questions (Standard)",
        ],
        reply: "Class is in session, and today you're the teacher. Twelve questions, one at a time; I'll write down everything as we go.\n\nWhy I'm asking this first: you run three [[Snake-Eye Oak]] beside your three [[Snake-Eye Ash]], more Oak than most lists, so I think you use it differently.\n\n**What does [[Snake-Eye Oak]] do for you?**\n\n- Starter\n- Extender\n- Bait for a hand trap\n- Tech for a matchup\n\nTap one, or say it in your own words.",
    },
    Scene {
        title: "Prep for an event",
        caption: "The event, the policy at the table, and a practice plan from your win rates.",
        person: "Prep me for the regional.",
        activity: &[
            "Set the event: Regional Qualifier, Oct 18, Tier 2, about 180 players",
            "Linked web \u{201c}Regional, Oct 18\u{201d}",
            "Read the matchup matrix",
            "Calculated the expected win rate",
        ],
        reply: "Your expected match win rate against this field is **56%**. Solid, and we can push it.\n\nWhat the policy means for you:\n- **50-minute rounds**, and an unfinished match is a double loss. Yubel grinds, so it's your time risk: play at pace.\n- **No notes at the table**, not even between duels. Your siding plans live in your head, so we'll drill them.\n- Decklists are due **October 11**; I'll remind you on the 10th.\n\nPractice plan, by share \u{d7} weakness:\n1. **Yubel** (14%, you're at 45%): 5 games first, 5 second.\n2. **Fiendsmith** (19%, 55%): 5 and 5, then a siding drill.\n3. **The mirror** (24%, 50%): 5 and 5.\n\nLog each game and I'll keep the numbers honest.",
    },
];
