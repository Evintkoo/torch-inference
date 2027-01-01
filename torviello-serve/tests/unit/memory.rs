// Copyright (c) 2026 Torviello.

use torviello_serve::infrastructure::memory::{kilobytes, reclaimable, resident_bytes};

#[test]
fn the_systems_ways_of_writing_kilobytes_are_read() {
    assert_eq!(kilobytes("  1234\n"), Some(1234 * 1024));
    assert_eq!(kilobytes("\t 56 kB"), Some(56 * 1024));
    assert_eq!(kilobytes(r#"12,345 K""#), Some(12_345 * 1024));
    assert_eq!(kilobytes(""), None);
}

#[tokio::test]
async fn this_process_holds_some_memory_and_a_missing_one_none() {
    let own = resident_bytes(std::process::id()).await.unwrap();
    assert!(own > 1 << 20, "{own}");
    assert_eq!(resident_bytes(u32::MAX - 1).await, None);
}

#[test]
fn free_and_inactive_pages_can_be_used() {
    let said = "Mach Virtual Memory Statistics: (page size of 16384 bytes)\n\
        Pages free:                 10.\nPages active:   99.\nPages inactive: 5.\n\
        Pages speculative:  1.\n";
    assert_eq!(reclaimable(said), Some(16 * 16_384));
    assert_eq!(reclaimable("nothing"), None);
}
