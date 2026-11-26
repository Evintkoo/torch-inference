// Copyright (c) 2026 Torviello.
//! T-ALLOC-0: the allocation counter works, and the baseline of the original
//! classify preprocessing is frozen. Counts are per thread and deterministic.
#[path = "../support/fixtures.rs"]
mod fixtures;

use allocation_counter::{AllocationInfo, measure};
use torviello_engine::api::classify::normalize;
use torviello_engine::runtime::ImageSpec;

fn spec(channels: u32) -> ImageSpec {
    ImageSpec {
        channels,
        height: 32,
        width: 32,
    }
}

#[test]
fn the_counter_sees_allocations_and_can_report_zero() {
    let none = measure(|| {
        std::hint::black_box(1 + 1);
    });
    assert_eq!(none.count_total, 0);
    let some = measure(|| {
        std::hint::black_box(Vec::<u8>::with_capacity(1024));
    });
    assert_eq!(some.count_total, 1);
    assert_eq!(some.bytes_total, 1024);
}

/// Frozen from the first run on the original code (ticket 0060, 2026-11-24):
/// `(channels, allocations, bytes)` summed over the five fixture images.
const BASELINE: [(u32, u64, u64); 3] = [(1, 44, 186_413), (3, 74, 402_183), (4, 84, 448_628)];

/// `T_ALLOC`: after the change the allocation count must be at most 40% of the
/// baseline (a 60% drop, FR5). Frozen here, never edited afterwards.
pub const T_ALLOC_PERCENT: u64 = 40;

#[test]
fn baseline_of_the_original_normalize_is_frozen() {
    let corpus = fixtures::decoded_corpus();
    for (channels, count, bytes) in BASELINE {
        let mut total = AllocationInfo::default();
        for image in &corpus {
            total += measure(|| {
                std::hint::black_box(normalize(image, spec(channels)).expect("normalize"));
            });
        }
        assert_eq!(
            (total.count_total, total.bytes_total),
            (count, bytes),
            "channels {channels}: the original normalize changed; the baseline is frozen"
        );
    }
}
