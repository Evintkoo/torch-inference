// Copyright (c) 2026 Torviello.
//! Character-level text front end for synthesis models.
//!
//! Mirrors a `SentencePiece` character vocabulary (as used by SpeechT5): every
//! word is preceded by the `▁` piece, other characters map to their own piece,
//! a run of characters the vocabulary lacks becomes one `<unk>`, and `</s>`
//! ends the sequence. The vocabulary is the model's `labels`, so the engine
//! carries no model-specific table.
use crate::error::{AppError, AppResult};

const WORD_START: &str = "▁";
const UNKNOWN: &str = "<unk>";
const END: &str = "</s>";

/// Most tokens one request may synthesize; the decoder cost grows with the
/// square of the length, so longer text must be split by the client.
pub const MAX_TOKENS: usize = 400;

fn id_of(labels: &[String], piece: &str) -> Option<usize> {
    labels.iter().position(|label| label == piece)
}

/// Token ids for `text`, as the floats the model port carries.
pub fn tokenize(text: &str, labels: &[String]) -> AppResult<Vec<f32>> {
    let word_start = id_of(labels, WORD_START).ok_or(AppError::BackendUnavailable)?;
    let unknown = id_of(labels, UNKNOWN).ok_or(AppError::BackendUnavailable)?;
    let end = id_of(labels, END).ok_or(AppError::BackendUnavailable)?;
    let mut ids: Vec<usize> = Vec::new();
    for word in text.split_whitespace() {
        ids.push(word_start);
        let mut in_unknown_run = false;
        for character in word.chars() {
            let mut buffer = [0_u8; 4];
            match id_of(labels, character.encode_utf8(&mut buffer)) {
                Some(id) => {
                    ids.push(id);
                    in_unknown_run = false;
                }
                None if !in_unknown_run => {
                    ids.push(unknown);
                    in_unknown_run = true;
                }
                None => {}
            }
        }
        if ids.len() >= MAX_TOKENS {
            return Err(AppError::PayloadTooLarge);
        }
    }
    if ids.is_empty() {
        return Err(AppError::InvalidInput);
    }
    // The loop stops at MAX_TOKENS - 1 or fewer, so with the end token the
    // sequence is at most MAX_TOKENS long.
    ids.push(end);
    #[allow(clippy::cast_precision_loss)]
    Ok(ids.into_iter().map(|id| id as f32).collect())
}

#[cfg(test)]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
mod tests {
    use super::*;

    fn labels() -> Vec<String> {
        // ids: 0 <pad>, 1 <s>, 2 </s>, 3 <unk>, 4 ▁, then letters and punctuation.
        [
            "<pad>", "<s>", "</s>", "<unk>", "▁", "h", "e", "l", "o", "w", "r", "d", "H", ",", "!",
        ]
        .iter()
        .map(|label| (*label).to_owned())
        .collect()
    }

    fn ids(text: &str) -> Vec<usize> {
        tokenize(text, &labels())
            .expect("tokens")
            .into_iter()
            .map(|value| value as usize)
            .collect()
    }

    #[test]
    fn words_get_a_start_piece_and_the_sequence_ends_with_eos() {
        assert_eq!(
            ids("hello world"),
            vec![4, 5, 6, 7, 7, 8, 4, 9, 8, 10, 7, 11, 2]
        );
    }

    #[test]
    fn case_punctuation_and_whitespace_runs_follow_the_vocabulary() {
        assert_eq!(
            ids("  Hello,   world!  "),
            vec![4, 12, 6, 7, 7, 8, 13, 4, 9, 8, 10, 7, 11, 14, 2]
        );
    }

    #[test]
    fn a_run_of_unknown_characters_is_one_unk() {
        assert_eq!(ids("h42e"), vec![4, 5, 3, 6, 2]);
        assert_eq!(ids("zz"), vec![4, 3, 2]);
    }

    #[test]
    fn empty_text_and_missing_special_pieces_are_rejected() {
        assert!(matches!(
            tokenize("   ", &labels()),
            Err(AppError::InvalidInput)
        ));
        let without_eos: Vec<String> = labels()
            .into_iter()
            .filter(|label| label != "</s>")
            .collect();
        assert!(matches!(
            tokenize("h", &without_eos),
            Err(AppError::BackendUnavailable)
        ));
    }

    #[test]
    fn overlong_text_is_too_large() {
        let long = "h ".repeat(MAX_TOKENS);
        assert!(matches!(
            tokenize(&long, &labels()),
            Err(AppError::PayloadTooLarge)
        ));
        let fits = "h ".repeat(MAX_TOKENS / 2 - 1);
        assert!(tokenize(&fits, &labels()).is_ok());
    }
}
