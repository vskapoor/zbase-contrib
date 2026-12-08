//! Returns freed heap pages to the system.
//!
//! macOS's allocator keeps pages it has handed out even after everything on
//! them is freed, and reclaims them only under system memory pressure. Start-up
//! (loading the inbox, the thread index, search) and media decoding allocate
//! and free in bursts, so a long-running Zbase can hold well over a hundred
//! megabytes of free heap that Activity Monitor still counts as its memory.
//! A background thread asks the allocator to release those pages on a slow
//! timer; nothing in the app's state changes.

use std::{thread, time::Duration};

/// First release once start-up's bursts are over.
const FIRST_RELIEF_AFTER: Duration = Duration::from_secs(60);
/// Then on a slow cadence: each pass walks the heap, so it stays rare.
const RELIEF_INTERVAL: Duration = Duration::from_secs(5 * 60);

/// Starts the background releaser. Has no effect off macOS.
pub fn start() {
    if !cfg!(target_os = "macos") {
        return;
    }
    let _ = thread::Builder::new()
        .name("memory-relief".into())
        .spawn(|| {
            thread::sleep(FIRST_RELIEF_AFTER);
            loop {
                release_free_pages();
                thread::sleep(RELIEF_INTERVAL);
            }
        });
}

/// Asks every malloc zone to return its free pages; returns the bytes released.
pub fn release_free_pages() -> usize {
    #[cfg(target_os = "macos")]
    {
        unsafe extern "C" {
            fn malloc_zone_pressure_relief(zone: *mut std::ffi::c_void, goal: usize) -> usize;
        }
        // SAFETY: a null zone means every zone, and a goal of 0 asks for as
        // much as possible. The call takes each zone's own lock and frees no
        // memory that is still allocated.
        unsafe { malloc_zone_pressure_relief(std::ptr::null_mut(), 0) }
    }
    #[cfg(not(target_os = "macos"))]
    {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::release_free_pages;

    #[test]
    fn releasing_free_pages_keeps_live_allocations_intact() {
        // Free a burst of medium-sized blocks, keep one alive, then release.
        let keep: Vec<u8> = (0..=255).cycle().take(1 << 20).collect();
        let burst: Vec<Vec<u8>> = (0..64).map(|_| vec![7u8; 256 << 10]).collect();
        drop(burst);
        let _released = release_free_pages();
        assert!(keep.iter().enumerate().all(|(i, &b)| b == (i % 256) as u8));
    }
}
