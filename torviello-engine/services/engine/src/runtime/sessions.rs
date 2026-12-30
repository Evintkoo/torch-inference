// Copyright (c) 2026 Torviello.
//! Lends out equal ONNX Runtime sessions (ticket 0091). `ort` allows one run per
//! session at a time, so a model that serves several requests at once needs several.
use std::ops::{Deref, DerefMut};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};

pub(super) struct Pool<T> {
    items: Vec<Mutex<T>>,
    /// Indices of the items nobody holds. The last one returned goes out first, so a
    /// lone client keeps the session whose memory is warm.
    free: Mutex<Vec<usize>>,
    returned: Condvar,
}

impl<T> Pool<T> {
    /// `items` must not be empty: `take` on an empty pool never returns.
    pub(super) fn new(items: Vec<T>) -> Self {
        Self {
            free: Mutex::new((0..items.len()).rev().collect()),
            items: items.into_iter().map(Mutex::new).collect(),
            returned: Condvar::new(),
        }
    }

    /// Wait for a free item. It goes back when the result is dropped, also in a panic.
    pub(super) fn take(&self) -> Taken<'_, T> {
        let mut free = self.free();
        let index = loop {
            if let Some(index) = free.pop() {
                break index;
            }
            free = self
                .returned
                .wait(free)
                .unwrap_or_else(PoisonError::into_inner);
        };
        drop(free);
        Taken {
            item: self.items[index]
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
            pool: self,
            index,
        }
    }

    fn free(&self) -> MutexGuard<'_, Vec<usize>> {
        self.free.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub(super) struct Taken<'a, T> {
    item: MutexGuard<'a, T>,
    pool: &'a Pool<T>,
    index: usize,
}

impl<T> Deref for Taken<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.item
    }
}

impl<T> DerefMut for Taken<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.item
    }
}

impl<T> Drop for Taken<'_, T> {
    fn drop(&mut self) {
        self.pool.free().push(self.index);
        self.pool.returned.notify_one();
    }
}

#[cfg(test)]
#[path = "sessions_tests.rs"]
mod tests;
