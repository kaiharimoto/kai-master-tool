//! Work done away from the window (`Background.scope`): a thread with a name, which tells what it finds as it goes and is asked
//! to stop, never made to. However it ends, that is told too: a thread that dies is said, never silent.

use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel};
use std::thread;
use std::time::Duration;

use crate::shell::Waker;

/// A search goes deep: the frames of a long line of play need more than a thread is given by itself.
pub(crate) const STACK: usize = 64 << 20;

thread_local! {
    /// Whether this thread is a [`Work`]'s.
    static OWN: Cell<bool> = const { Cell::new(false) };
}

/// Whether whoever asked for what this thread does is told when it breaks down, and says so in its own place: a [`Work`]'s, or a
/// tool of Ai's. For the app's panic hook, which says the others'.
#[must_use]
pub fn says_itself() -> bool {
    OWN.try_with(Cell::get).unwrap_or_default() || crate::tools::held::is_held()
}

/// What the thread was asked: whether to stop.
#[derive(Clone, Default)]
pub(crate) struct Asked(Arc<AtomicBool>);

impl Asked {
    /// It is to stop.
    pub fn stopped(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// Work that somebody else waits for: let go of, it is asked to stop, and it can be told whether it is still the same work.
pub(crate) struct LetGo(Asked);

impl Drop for LetGo {
    fn drop(&mut self) {
        self.0.0.store(true, Ordering::Relaxed);
    }
}

/// What a thread tells the window with.
pub(crate) struct Tell<T> {
    to: Sender<Result<T, String>>,
    waker: Waker,
}

impl<T> Clone for Tell<T> {
    fn clone(&self) -> Self {
        Tell { to: self.to.clone(), waker: self.waker.clone() }
    }
}

impl<T> Tell<T> {
    /// One thing found.
    pub fn say(&self, found: T) {
        let _ = self.to.send(Ok(found));
        self.waker.wake();
    }
}

/// Something that came of work under way.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Came<T> {
    /// Something it found.
    Found(T),
    /// It ended before its end, and why.
    Died(String),
    /// It is over.
    Over,
}

/// Work under way. Let go of, it is asked to stop.
pub(crate) struct Work<T> {
    asked: Asked,
    found: Receiver<Result<T, String>>,
}

impl<T: Send + 'static> Work<T> {
    /// `does` begun on a thread called `name`; why it could not be.
    pub fn begin(
        name: &str,
        waker: Waker,
        does: impl FnOnce(&Asked, &Tell<T>) + Send + 'static,
    ) -> Result<Self, String> {
        let (to, found) = channel();
        let asked = Asked::default();
        let stop = asked.clone();
        let run = move || {
            OWN.with(|own| own.set(true));
            let tell = Tell { to, waker: waker.clone() };
            let ran = catch_unwind(AssertUnwindSafe(|| does(&stop, &tell)));
            if let Err(why) = ran {
                let words = why.downcast_ref::<&str>().map(ToString::to_string);
                let words = words.or_else(|| why.downcast_ref::<String>().cloned());
                let _ = tell.to.send(Err(words.unwrap_or_else(|| "it ended without a word".to_string())));
            }
            // The last of it is told by the channel's end, which the window is woken for.
            drop(tell);
            waker.wake();
        };
        thread::Builder::new()
            .name(name.to_string())
            .stack_size(STACK)
            .spawn(run)
            .map_err(|why| format!("no thread could be started: {why}"))?;
        Ok(Work { asked, found })
    }

    /// It is asked to stop.
    pub fn stop(&self) {
        self.asked.0.store(true, Ordering::Relaxed);
    }

    /// The next thing to come of it, waited for.
    pub fn wait(&self) -> Came<T> {
        match self.found.recv() {
            Ok(Ok(found)) => Came::Found(found),
            Ok(Err(why)) => Came::Died(why),
            Err(_) => Came::Over,
        }
    }

    /// The next thing to come of it, waited for no longer than `at_most`; none where it takes longer.
    pub fn within(&self, at_most: Duration) -> Option<Came<T>> {
        match self.found.recv_timeout(at_most) {
            Ok(Ok(found)) => Some(Came::Found(found)),
            Ok(Err(why)) => Some(Came::Died(why)),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => Some(Came::Over),
        }
    }

    /// It stops as what is given here is let go of.
    pub fn let_go(&self) -> LetGo {
        LetGo(self.asked.clone())
    }

    /// Whether `of` was given by this work.
    pub fn gave(&self, of: &LetGo) -> bool {
        Arc::ptr_eq(&self.asked.0, &of.0.0)
    }

    /// The next thing that came of it; none while there is nothing new.
    pub fn next(&self) -> Option<Came<T>> {
        match self.found.try_recv() {
            Ok(Ok(found)) => Some(Came::Found(found)),
            Ok(Err(why)) => Some(Came::Died(why)),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Came::Over),
        }
    }
}

impl<T> Drop for Work<T> {
    fn drop(&mut self) {
        self.asked.0.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::{Came, Work};
    use crate::shell::Waker;

    fn all(work: &Work<i32>) -> Vec<Came<i32>> {
        let mut out = Vec::new();
        loop {
            match work.next() {
                Some(Came::Over) => return out,
                Some(came) => out.push(came),
                None => std::thread::yield_now(),
            }
        }
    }

    #[test]
    fn what_it_finds_is_told_in_order_and_its_end_too() {
        let work = Work::begin("counting", Waker::default(), |_, tell| (0..3).for_each(|n| tell.say(n)));
        assert_eq!(all(&work.expect("begun")), [Came::Found(0), Came::Found(1), Came::Found(2)]);
    }

    #[test]
    fn a_thread_that_dies_is_said() {
        let work = Work::begin("dying", Waker::default(), |_, tell| {
            tell.say(1);
            panic!("the {} fell in", "roof");
        });
        assert_eq!(all(&work.expect("begun")), [Came::Found(1), Came::Died("the roof fell in".into())]);
    }

    #[test]
    fn its_thread_says_itself_and_another_does_not() {
        let work = Work::begin("asked", Waker::default(), |_, tell| tell.say(i32::from(super::says_itself())));
        assert_eq!(all(&work.expect("begun")), [Came::Found(1)]);
        assert!(!super::says_itself());
    }

    #[test]
    fn it_stops_when_asked_and_when_let_go() {
        let work = Work::begin("waiting", Waker::default(), |asked, tell| {
            while !asked.stopped() {
                std::thread::yield_now();
            }
            tell.say(7);
        });
        let work = work.expect("begun");
        assert_eq!(work.next(), None);
        work.stop();
        assert_eq!(all(&work), [Came::Found(7)]);
        let (gone, went) = std::sync::mpsc::channel();
        let work: Work<i32> = Work::begin("let go", Waker::default(), move |asked, _| {
            while !asked.stopped() {
                std::thread::yield_now();
            }
            let _ = gone.send(());
        })
        .expect("begun");
        drop(work);
        went.recv_timeout(std::time::Duration::from_secs(20)).expect("it ends by itself");
    }

    /// The window is woken for each thing found and for the end, so it can sleep in between.
    #[test]
    fn it_wakes_the_window_for_what_it_finds_and_for_its_end() {
        use std::sync::mpsc::channel;
        use std::time::Duration;
        let (woke, woken) = channel();
        let waker = Waker::default();
        waker.bind(move || {
            let _ = woke.send(());
        });
        let (go, wait) = channel::<()>();
        let work = Work::begin("waking", waker.clone(), move |_, tell| {
            let _ = wait.recv();
            tell.say(1);
            let _ = wait.recv();
        });
        let work = work.expect("begun");
        let long = Duration::from_secs(20);
        go.send(()).expect("it waits");
        woken.recv_timeout(long).expect("woken for what it found");
        waker.take();
        assert_eq!(work.next(), Some(Came::Found(1)));
        go.send(()).expect("it waits");
        woken.recv_timeout(long).expect("woken for its end");
        assert_eq!(work.next(), Some(Came::Over));
    }
}
