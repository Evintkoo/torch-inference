// Copyright (c) 2026 Torviello.
//! T-OUT-*: the classify output path (ticket 0060, Task 5; H4, H5). Softmax
//! runs in place and ranking reuses one buffer; every value is compared bit
//! for bit with the original code in `support/reference_output.rs`.
#[path = "../support/reference_output.rs"]
mod reference_output;

use allocation_counter::measure;
use torviello_engine::api::classify::rank;
use torviello_engine::runtime::output::{all_finite, softmax_rows_in_place};

/// Deterministic xorshift values in roughly `[-20, 20)`.
fn noise(seed: u64, count: usize) -> Vec<f32> {
    let mut state = seed | 1;
    (0..count)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            #[allow(clippy::cast_precision_loss)]
            let unit = (state >> 40) as f32 / (1_u64 << 24) as f32;
            unit * 40.0 - 20.0
        })
        .collect()
}

/// Rows that exercise ties, huge and tiny logits, and non-finite totals.
fn rows() -> Vec<(Vec<f32>, usize)> {
    let mut cases = vec![
        (vec![1.0, 1.0], 2),
        (vec![0.0; 6], 3),
        (vec![88.0, 89.0, -88.0, 1e-30], 4),
        (vec![f32::NEG_INFINITY, f32::NEG_INFINITY], 2),
        (vec![f32::NAN, 1.0, 2.0], 3),
        (vec![f32::INFINITY, 1.0], 2),
        (vec![3.0, -0.0, 0.0, 3.0, 2.5, 3.0], 3),
        (vec![], 5),
    ];
    for (seed, columns, rows) in [(1, 5, 4), (7, 1_000, 3), (99, 1, 9), (1234, 17, 31)] {
        cases.push((noise(seed, columns * rows), columns));
    }
    cases
}

fn bits(values: &[f32]) -> Vec<u32> {
    values.iter().map(|value| value.to_bits()).collect()
}

/// T-OUT-1 (H4): in-place softmax is bit-identical to the original per row.
#[test]
fn t_out_1_in_place_softmax_is_bit_identical() {
    for (values, columns) in rows() {
        let expected = reference_output::softmax_rows(&values, columns);
        let mut actual = values.clone();
        softmax_rows_in_place(&mut actual, columns);
        assert_eq!(bits(&actual), bits(&expected), "{values:?} / {columns}");
    }
    let mut zero_columns = vec![1.0, 2.0];
    softmax_rows_in_place(&mut zero_columns, 0);
    assert_eq!(
        zero_columns,
        reference_output::softmax_rows(&[1.0, 2.0], 0),
        "zero columns leaves no data, as the original"
    );
}

/// T-OUT-2 (H4): ranking returns the same labels, scores (bit for bit), and
/// order as the original for every `top_k`, including ties and missing labels.
#[test]
fn t_out_2_ranking_is_identical_to_the_original() {
    let labels: Vec<String> = (0..12).map(|index| format!("label-{index}")).collect();
    for (values, columns) in rows() {
        if columns == 0 || values.is_empty() {
            continue;
        }
        let mut probabilities = values.clone();
        softmax_rows_in_place(&mut probabilities, columns);
        for top_k in [0, 1, 2, 5, columns, columns + 3] {
            let expected = reference_output::rank(&probabilities, columns, &labels, top_k);
            let actual = rank(&probabilities, columns, &labels, top_k);
            assert_eq!(actual.len(), expected.len());
            for (index, (row, want)) in actual.iter().zip(&expected).enumerate() {
                assert_eq!(row.index, index);
                let got: Vec<(String, u32)> = row
                    .predictions
                    .iter()
                    .map(|prediction| (prediction.label.clone(), prediction.score.to_bits()))
                    .collect();
                let want: Vec<(String, u32)> = want
                    .iter()
                    .map(|(label, score)| (label.clone(), score.to_bits()))
                    .collect();
                assert_eq!(got, want, "{columns} columns, top_k {top_k}");
            }
        }
    }
}

/// T-OUT-3 (H5): softmax in place allocates nothing; ranking a batch allocates
/// strictly less than the original (one shared buffer instead of one per row,
/// and no growth of the flattened softmax output).
#[test]
fn t_out_3_the_output_path_allocates_less_than_the_original() {
    let labels: Vec<String> = (0..1_000).map(|index| format!("label-{index}")).collect();
    let (columns, rows) = (1_000, 8);
    let logits = noise(42, columns * rows);

    let mut probabilities = logits.clone();
    let in_place = measure(|| softmax_rows_in_place(&mut probabilities, columns));
    let original_softmax = measure(|| {
        std::hint::black_box(reference_output::softmax_rows(&logits, columns));
    });
    let ranked = measure(|| {
        std::hint::black_box(rank(&probabilities, columns, &labels, 5));
    });
    let original_rank = measure(|| {
        std::hint::black_box(reference_output::rank(&probabilities, columns, &labels, 5));
    });
    assert_eq!(
        in_place.count_total, 0,
        "softmax in place must not allocate"
    );
    assert!(
        in_place.count_total < original_softmax.count_total,
        "softmax: {} allocations vs original {}",
        in_place.count_total,
        original_softmax.count_total
    );
    assert!(
        ranked.count_total < original_rank.count_total,
        "rank: {} allocations vs original {}",
        ranked.count_total,
        original_rank.count_total
    );
    assert!(
        ranked.bytes_total < original_rank.bytes_total,
        "rank: {} bytes vs original {}",
        ranked.bytes_total,
        original_rank.bytes_total
    );
}

/// `all_finite` is the branch-free form of `!any(!is_finite)`: a bad value at the
/// first index, the last, either side of a 256-value block boundary, or none.
#[test]
fn all_finite_equals_the_early_exit_form_for_every_bad_position() {
    let reference = |values: &[f32]| !values.iter().any(|value| !value.is_finite());
    assert!(all_finite(&[]) && reference(&[]));
    for length in [1_usize, 2, 255, 256, 257, 300, 512, 513] {
        let clean = vec![1.5_f32; length];
        assert!(all_finite(&clean), "clean {length}");
        let mut positions = vec![0, length - 1];
        positions.extend([255, 256, 257].into_iter().filter(|at| *at < length));
        for at in positions {
            for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
                let mut values = clean.clone();
                values[at] = bad;
                assert!(!all_finite(&values), "{bad} at {at} of {length}");
                assert_eq!(all_finite(&values), reference(&values));
            }
        }
    }
}
