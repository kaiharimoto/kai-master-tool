//! What comes by itself on a friend's page, for whoever hears it and does not see it: how far in they are, the room they come to, who
//! sits down, who is ready, what is said, what was refused, a deck kept. The table says its own (`pages::duel::log`).

use super::client::Client;

/// The page as it was last told.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Told {
    /// How far in, or what went wrong on the way.
    pub stage: String,
    /// They are in, and the room, its seats and their decks are as the host has them.
    pub inside: bool,
    /// The table is on show, whose log says what is said there.
    pub at_table: bool,
    room: Option<String>,
    seats: Vec<Seat>,
    /// How many lines another has said, and the last of all.
    said: (u32, Option<(String, String)>),
    problem: Option<String>,
    notice: Option<String>,
    /// Their decks by number and name, once the host has told of them.
    decks: Option<Vec<(String, String)>>,
}

/// What came on the line, where what is kept of it does not say whether it is new: what was said before one came in is not.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Came {
    /// How many lines another has said while they were there.
    pub lines: u32,
    /// The decks are told since they came in.
    pub decks: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Seat {
    who: Option<String>,
    mine: bool,
    ready: bool,
}

impl Told {
    pub fn of(stage: String, (inside, at_table): (bool, bool), came: Came, client: &Client) -> Self {
        let mut now = Told {
            stage,
            inside,
            at_table,
            problem: client.problem.clone(),
            notice: client.notice.clone(),
            ..Told::default()
        };
        if !inside {
            return now;
        }
        let me = client.me.as_ref();
        let room = client.room();
        now.room = room.map(|room| room.name.clone());
        let nick = |id: &String| client.lounge.member(id).map(|m| m.nick.clone());
        now.seats = room.map_or_else(Vec::new, |room| {
            let one = |seat: &neue_core::duel::lounge::rooms::Seat| Seat {
                who: if seat.ai { Some("Ai".to_string()) } else { seat.member.as_ref().and_then(nick) },
                mine: seat.member.is_some() && seat.member.as_ref() == me,
                ready: seat.ready,
            };
            room.seats.iter().map(one).collect()
        });
        now.said = (came.lines, client.said.last().map(|said| (said.nick.clone(), said.text.clone())));
        now.decks = came.decks.then(|| client.decks.iter().map(|d| (d.id.clone(), d.name.clone())).collect());
        now
    }

    /// What is new in it since `was`, in the order it is best heard.
    pub fn news(&self, was: &Told) -> String {
        let mut news = Vec::new();
        if self.stage != was.stage {
            news.push(self.stage.clone());
        }
        news.extend(self.problem.clone().filter(|_| self.problem != was.problem));
        news.extend(self.notice.clone().filter(|_| self.notice != was.notice));
        // As they come in everything is new, and nothing of it is news.
        if self.inside && was.inside {
            if self.room == was.room {
                news.extend(
                    self.seats.iter().zip(&was.seats).enumerate().filter_map(|(i, (now, was))| now.news(was, i + 1)),
                );
                let said = self.said.1.as_ref().filter(|_| !self.at_table && self.said.0 != was.said.0);
                news.extend(said.map(|(nick, text)| format!("{nick}: {text}")));
            } else {
                news.push(
                    self.room.as_ref().map_or("You are in the lobby".into(), |room| format!("You are in {room}")),
                );
            }
            if let (Some(now), Some(was)) = (&self.decks, &was.decks) {
                let not_in = |of: &[(String, String)], id: &str| of.iter().all(|(had, _)| had != id);
                let came = now.iter().filter(|(id, _)| not_in(was, id));
                news.extend(came.map(|(_, name)| format!("{name} is in your decks")));
                let went = was.iter().filter(|(id, _)| not_in(now, id));
                news.extend(went.map(|(_, name)| format!("{name} is no longer in your decks")));
            }
        }
        news.retain(|words| !words.is_empty());
        news.join(". ")
    }
}

impl Seat {
    fn news(&self, was: &Seat, number: usize) -> Option<String> {
        let who = if self.mine { "You" } else { self.who.as_deref().unwrap_or_default() };
        match (&self.who, &was.who) {
            (None, Some(_)) => Some(format!("Seat {number} is free")),
            (Some(_), None) => Some(format!("{who} {} seat {number}", if self.mine { "have" } else { "has" })),
            (Some(now), Some(was)) if now != was => {
                Some(format!("{who} {} seat {number}", if self.mine { "have" } else { "has" }))
            }
            (Some(_), _) if self.ready && !was.ready => {
                Some(format!("{who} {} ready", if self.mine { "are" } else { "is" }))
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use neue_core::duel::lounge::rooms::{self, Lounge, Member, Room};

    fn seat(who: &str, mine: bool, ready: bool) -> Seat {
        Seat { who: Some(who.into()).filter(|who: &String| !who.is_empty()), mine, ready }
    }

    fn at(seats: [Seat; 2]) -> Told {
        Told { inside: true, room: Some("Locals".into()), seats: seats.into(), ..Told::default() }
    }

    #[test]
    fn who_sits_down_who_goes_and_who_is_ready() {
        let free = || seat("", false, false);
        let now = at([seat("Ash", false, false), free()]);
        assert_eq!(now.news(&at([free(), free()])), "Ash has seat 1");
        assert_eq!(at([free(), seat("Mira", true, false)]).news(&at([free(), free()])), "You have seat 2");
        // One goes and another sits down before this page is told of either.
        assert_eq!(now.news(&at([seat("Kim", false, false), free()])), "Ash has seat 1");
        assert_eq!(at([seat("Mira", true, false), free()]).news(&now), "You have seat 1");
        assert_eq!(at([free(), free()]).news(&now), "Seat 1 is free");
        assert_eq!(at([seat("Ash", false, true), free()]).news(&now), "Ash is ready");
        assert_eq!(
            at([seat("Ash", true, true), free()]).news(&at([seat("Ash", true, false), free()])),
            "You are ready"
        );
        assert_eq!(now.news(&now.clone()), "");
        assert_eq!(now.news(&at([seat("Ash", false, true), free()])), "", "no longer ready is the table's to say");
        let both = at([seat("Ash", false, false), seat("Mira", true, true)]);
        assert_eq!(both.news(&at([free(), seat("Mira", true, false)])), "Ash has seat 1. You are ready");
    }

    #[test]
    fn what_goes_wrong_is_said_once_and_as_they_come_in_nothing_else_is() {
        let now = Told {
            stage: "In".into(),
            problem: Some("That seat is taken".into()),
            ..at([seat("Ash", false, true), seat("", false, false)])
        };
        assert_eq!(now.news(&Told::default()), "In. That seat is taken");
        assert_eq!(now.news(&now.clone()), "");
        // What went wrong is put right: nothing is to be said of it.
        assert_eq!(Told { problem: None, ..now.clone() }.news(&now), "");
        let gone = Told { inside: false, stage: "Trying again".into(), ..Told::default() };
        assert_eq!(gone.news(&now), "Trying again");
    }

    #[test]
    fn ai_and_ones_own_seat_are_told_from_the_others() {
        let member = |id: &str, nick: &str| Member {
            id: id.into(),
            nick: nick.into(),
            room: Some("r1".into()),
            online: true,
            host: false,
        };
        let mut room = Room::new("r1", "Locals", "a");
        room.seats[0] = rooms::Seat { ai: true, ready: true, ..rooms::Seat::default() };
        room.seats[1] = rooms::Seat { member: Some("a".into()), ..rooms::Seat::default() };
        let lounge =
            Lounge { members: vec![member("a", "Mira"), member("b", "Ash")], rooms: vec![room], ..Lounge::default() };
        let told = |me: Option<&str>| {
            let mut client = Client::default();
            (client.lounge, client.me) = (lounge.clone(), me.map(Into::into));
            Told::of(String::new(), (true, false), Came::default(), &client)
        };
        assert_eq!(told(Some("a")).seats, [seat("Ai", false, true), seat("Mira", true, false)]);
        assert_eq!(told(Some("b")).seats, [seat("Ai", false, true), seat("Mira", false, false)]);
        // Before they are told who they are, an empty seat is not theirs, nor is Ai's.
        assert!(told(None).seats.iter().all(|seat| !seat.mine));
    }
}
