//! How short of memory Android says it is, and what it is given for it.

/// What Android wants back, by its levels as Coil reads them (`AndroidSystemCallbacks`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Short {
    /// The app runs and the phone is short (`TRIM_MEMORY_RUNNING_LOW`, `RUNNING_CRITICAL`).
    Some,
    /// The app is out of sight and among those that go next (`TRIM_MEMORY_BACKGROUND` and worse).
    All,
}

impl Short {
    /// What `level` asks for, where it asks for anything.
    pub fn of(level: i32) -> Option<Self> {
        match level {
            10..20 => Some(Short::Some),
            // 20 says that nobody looks, and no more.
            40.. => Some(Short::All),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Short;

    #[test]
    fn android_s_levels_of_memory_are_read_as_coil_reads_them() {
        let read = [0, 5, 10, 15, 20, 40, 60, 80].map(Short::of);
        let (some, all) = (Some(Short::Some), Some(Short::All));
        assert_eq!(read, [None, None, some, some, None, all, all, all]);
    }
}
