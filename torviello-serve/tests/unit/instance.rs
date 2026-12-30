// Copyright (c) 2026 Torviello.

use torviello_serve::infrastructure::instance::{claim, write_record};

#[test]
fn one_holder_at_a_time_and_what_the_last_one_recorded_is_dropped() {
    let folder = tempfile::tempdir().unwrap();
    let record = folder.path().join("serve.json");
    write_record(folder.path(), 8421).unwrap();
    let first = claim(folder.path()).unwrap().expect("free");
    assert!(
        !record.exists(),
        "an old port must not be read while the holder starts"
    );
    write_record(folder.path(), 8422).unwrap();
    assert!(claim(folder.path()).unwrap().is_none());
    assert!(
        record.exists(),
        "who does not get the folder changes nothing in it"
    );
    drop(first);
    assert!(claim(folder.path()).unwrap().is_some());
}
