//! The memory of the process and of the computer as this system counts them ([`neue_host::health::Memory`]): Linux' own files
//! for it, and on Windows and the Mac what `sysinfo` asks the system, since asking needs what this workspace's own code may
//! not write. Kotlin asks its JVM, `tasklist` and `ps`; this starts no program.

use neue_host::health::Memory;

/// Read now.
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub fn read() -> Memory {
    Memory::read_proc()
}

/// Read now.
#[cfg(any(target_os = "windows", target_os = "macos"))]
pub fn read() -> Memory {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
    const MB: u64 = 1024 * 1024;
    let Ok(mut system) = System::new() else { return Memory::default() };
    system.refresh_memory();
    let me = Pid::from_u32(std::process::id());
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[me]),
        false,
        ProcessRefreshKind::nothing().with_memory(),
    );
    let (own, resident) = system.process(me).map_or((0, 0), |me| (me.virtual_memory(), me.memory()));
    let computer = (system.available_memory(), system.total_memory());
    if cfg!(target_os = "windows") {
        return Memory::of_windows(own, resident, computer, (system.total_swap(), system.used_swap()));
    }
    // A Mac's virtual size counts mappings never touched: what is in memory is all that is said, as Kotlin says it.
    let mb = |bytes: u64| (bytes > 0).then_some(bytes / MB);
    Memory { resident: mb(resident), free: mb(computer.0), total: mb(computer.1), ..Memory::default() }
}

/// This system's own name and version, as `desk_status` tells Claude; what the program was built for where it does not say.
pub fn system() -> String {
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let version =
        std::fs::read_to_string("/proc/sys/kernel/osrelease").ok().map(|of| format!("Linux {}", of.trim_ascii()));
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    let version = sysinfo::System::long_os_version().ok();
    version.unwrap_or_else(|| std::env::consts::ARCH.to_string())
}

#[cfg(test)]
mod tests {
    use super::system;
    /// On each system CI builds for: the process is there, smaller than its computer, and seen to grow by what it asks for.
    #[test]
    fn the_process_and_the_computer_are_read_and_growth_is_seen() {
        let before = super::read();
        assert!(before.total > before.resident && before.total >= before.free, "{before:?}");
        assert_eq!(cfg!(target_os = "windows"), before.commit.is_some(), "{before:?}");
        let held = std::hint::black_box(vec![1_u8; 200 * 1024 * 1024]);
        let after = super::read();
        let grew = after.process().expect("read").saturating_sub(before.process().expect("read"));
        assert!((150..400).contains(&grew), "{grew} MB for {}: {before:?} {after:?}", held.len());
    }

    #[test]
    fn the_system_says_what_it_is() {
        let said = system();
        assert!(said.chars().any(|c| c.is_ascii_digit()) && !said.contains(['(', ')', '\n']), "{said}");
    }
}
