// Copyright (c) 2026 Torviello.
//! T-ALLOC-0: the allocation counter works, and the baseline of the original
//! classify preprocessing (kept verbatim in `support/reference_preprocess.rs`)
//! is frozen. Counts are per thread and deterministic.
#[path = "../support/alloc_budget.rs"]
mod alloc_budget;
#[path = "../support/fixtures.rs"]
mod fixtures;
#[path = "../support/fixtures_encode.rs"]
mod fixtures_encode;
#[path = "../support/reference_preprocess.rs"]
mod reference_preprocess;

use alloc_budget::BASELINE;
use allocation_counter::{AllocationInfo, measure};
use reference_preprocess::normalize;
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
