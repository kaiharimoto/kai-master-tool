//! `GuideTrail.kt`: the sheets opened over the page by a reference, and the places gone from. Only "Continue here" moves the
//! book; each sheet keeps its own place.

/// How many of each are kept.
const MOST: usize = 16;

/// A sheet: what it shows, and how far down it is, in pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Visit {
    /// The row or block it was opened on.
    pub id: String,
    /// How far down its list is.
    pub down: i32,
}

/// A place gone from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// The first row in sight there.
    pub row: String,
    /// How far of it had gone, in pixels.
    pub offset: i32,
    /// The chapter's title.
    pub title: String,
}

/// `GuideTrail`.
#[derive(Debug, Clone, Default)]
pub struct Trail {
    visits: Vec<Visit>,
    returns: Vec<Place>,
}

impl Trail {
    /// The sheet on show.
    pub fn current(&self) -> Option<&Visit> {
        self.visits.last()
    }

    /// The same, to be scrolled.
    pub fn current_mut(&mut self) -> Option<&mut Visit> {
        self.visits.last_mut()
    }

    /// Whether a sheet stands under it.
    pub fn nested(&self) -> bool {
        self.visits.len() > 1
    }

    /// Where Back goes.
    pub fn previous(&self) -> Option<&Place> {
        self.returns.last()
    }

    /// A sheet opened on `id`; one open already is gone back to, those over it closed.
    pub fn open(&mut self, id: &str) {
        if let Some(at) = self.visits.iter().position(|v| v.id == id) {
            self.visits.truncate(at + 1);
        } else {
            self.visits.push(Visit { id: id.to_string(), down: 0 });
            newest(&mut self.visits);
        }
    }

    /// The top sheet closed. Whether there was one.
    pub fn back(&mut self) -> bool {
        self.visits.pop().is_some()
    }

    /// Every sheet closed.
    pub fn close(&mut self) {
        self.visits = Vec::new();
    }

    /// The book gone on to, from `from`.
    pub fn follow(&mut self, from: Place) {
        self.returns.push(from);
        newest(&mut self.returns);
        self.close();
    }

    /// The last place gone from, taken.
    pub fn take_previous(&mut self) -> Option<Place> {
        self.returns.pop()
    }
}

fn newest<T>(all: &mut Vec<T>) {
    let over = all.len().saturating_sub(MOST);
    all.drain(..over);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(n: usize) -> Place {
        Place { row: format!("r{n}"), offset: 0, title: String::new() }
    }

    #[test]
    fn a_reference_followed_twice_is_one_sheet_and_goes_back_to_it() {
        let mut trail = Trail::default();
        assert!(!trail.back() && !trail.nested());
        for id in ["a", "b", "c"] {
            trail.open(id);
        }
        trail.current_mut().expect("c").down = 40;
        assert!(trail.nested());
        trail.open("a");
        assert_eq!((trail.current().map(|v| v.id.as_str()), trail.nested()), (Some("a"), false));
        assert!(trail.back() && trail.current().is_none());
    }

    #[test]
    fn a_place_gone_from_is_kept_and_only_the_last_sixteen() {
        let mut trail = Trail::default();
        for n in 0..20 {
            trail.open(&format!("v{n}"));
            trail.open(&format!("w{n}"));
            trail.follow(place(n));
            assert!(trail.current().is_none(), "the sheets close");
        }
        let mut back = Vec::new();
        while let Some(place) = trail.take_previous() {
            back.push(place.row);
        }
        assert_eq!((back.len(), back[0].as_str(), back[15].as_str()), (16, "r19", "r4"));
        for n in 0..20 {
            trail.open(&n.to_string());
        }
        assert_eq!((0..20).filter(|_| trail.back()).count(), 16);
    }
}
