//! How long a test's own work takes, whatever else the machine is at: the processor's time of the thread it runs on. A page read
//! again and again from each of its places takes minutes of it; one read once does not take more of it for a busy neighbour.

use std::time::Duration;

/// The time this thread has worked since it began.
#[cfg(unix)]
fn worked() -> Duration {
    let at = rustix::time::clock_gettime(rustix::time::ClockId::ThreadCPUTime);
    Duration::new(at.tv_sec.try_into().unwrap_or_default(), at.tv_nsec.try_into().unwrap_or_default())
}

/// Windows says it only through a call this workspace may not make: there it is the wall's time, a neighbour's work with it.
#[cfg(not(unix))]
fn worked() -> Duration {
    use std::sync::LazyLock;
    use std::time::Instant;
    static BEGAN: LazyLock<Instant> = LazyLock::new(Instant::now);
    BEGAN.elapsed()
}

/// A thread's work from here on.
pub(crate) struct Own(Duration);

impl Own {
    pub(crate) fn begin() -> Self {
        Self(worked())
    }

    /// What this thread has worked since [`Own::begin`], asked on the same one.
    pub(crate) fn spent(&self) -> Duration {
        worked().saturating_sub(self.0)
    }
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use super::*;

    /// Time gone by asleep is not work, and work is.
    #[cfg(unix)]
    #[test]
    fn only_what_is_worked_counts() {
        let own = Own::begin();
        std::thread::sleep(Duration::from_millis(300));
        assert!(own.spent() < Duration::from_millis(200), "{:?}", own.spent());
        let mut n = 1_u64;
        while own.spent() < Duration::from_millis(20) {
            n = std::hint::black_box(n.wrapping_mul(31).wrapping_add(7));
        }
        assert!(own.spent() >= Duration::from_millis(20), "{n}");
    }
}
