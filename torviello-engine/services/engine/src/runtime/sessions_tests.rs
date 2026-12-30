// Copyright (c) 2026 Torviello.
//! The pool never lends one item twice, makes extra takers wait, and survives a panic.
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{Arc, Barrier};
use std::thread;
use std::time::Duration;

use super::Pool;

const SOON: Duration = Duration::from_millis(100);
const LATE: Duration = Duration::from_secs(10);

/// T-SES-1: both threads must hold an item to pass the barrier.
#[test]
fn two_holders_overlap_with_different_items() {
    let pool = Arc::new(Pool::new(vec!['a', 'b']));
    let barrier = Arc::new(Barrier::new(2));
    let (sender, held) = channel();
    for _ in 0..2 {
        let (pool, barrier, sender) = (Arc::clone(&pool), Arc::clone(&barrier), sender.clone());
        thread::spawn(move || {
            let item = pool.take();
            barrier.wait();
            sender.send(*item).expect("send");
        });
    }
    let mut both = [
        held.recv_timeout(LATE).expect("first"),
        held.recv_timeout(LATE).expect("second"),
    ];
    both.sort_unstable();
    assert_eq!(both, ['a', 'b']);
}

/// T-SES-2.
#[test]
fn a_third_taker_waits_for_a_return() {
    let pool = Arc::new(Pool::new(vec![1, 2]));
    let (first, second) = (pool.take(), pool.take());
    let (sender, got) = channel();
    let waiting = Arc::clone(&pool);
    let third = thread::spawn(move || sender.send(*waiting.take()).expect("send"));
    assert_eq!(got.recv_timeout(SOON), Err(RecvTimeoutError::Timeout));
    let returned = *second;
    drop(second);
    assert_eq!(got.recv_timeout(LATE), Ok(returned));
    third.join().expect("third");
    drop(first);
}

/// T-SES-3.
#[test]
fn a_panic_returns_the_item() {
    let pool = Arc::new(Pool::new(vec![7]));
    let holder = Arc::clone(&pool);
    let panicked = thread::spawn(move || {
        let _item = holder.take();
        panic!("while holding the item");
    });
    assert!(panicked.join().is_err());
    let (sender, got) = channel();
    thread::spawn(move || sender.send(*pool.take()).expect("send"));
    assert_eq!(got.recv_timeout(LATE), Ok(7));
}

#[test]
fn a_change_to_an_item_is_kept_and_the_last_one_returned_goes_out_first() {
    let pool = Pool::new(vec![0, 0]);
    *pool.take() = 5;
    assert_eq!(*pool.take(), 5);
}
