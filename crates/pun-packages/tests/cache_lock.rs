//! The lock on Pun's package caches (`pun_packages::store::lock_caches`), in a process of its own: the stores other
//! tests open take it shared, and so mark it, at the same time.

use pun_packages::store::{Busy, held_above, lock_caches};

/// Shared locks go together and tell the processes the run starts which caches they hold. An exclusive one gives up
/// when its caller won't wait, or waits for them; a shared one waits for an exclusive one. A cache Pun can't write
/// has no lock, and nothing waits for it.
#[test]
fn locks_the_caches_shared_or_alone() {
    let dir = std::env::temp_dir().join(format!("pun-cache-lock-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let take = |exclusive: bool| {
        lock_caches(&dir, exclusive, || panic!("waited for no one"))
            .unwrap()
            .unwrap()
    };
    let (first, second) = (take(false), take(false));
    assert!(held_above(&dir));
    assert!(!held_above(&dir.join("other")));
    assert!(matches!(lock_caches(&dir, true, || false), Err(Busy)));
    let wait = |exclusive: bool| {
        let (waited, told) = std::sync::mpsc::channel();
        let dir = dir.clone();
        let thread = std::thread::spawn(move || {
            let lock = lock_caches(&dir, exclusive, || {
                waited.send(()).unwrap();
                true
            });
            lock.unwrap().is_some()
        });
        told.recv().unwrap();
        thread
    };
    let clear = wait(true);
    drop((first, second));
    assert!(clear.join().unwrap());
    let alone = take(true);
    let install = wait(false);
    drop(alone);
    assert!(install.join().unwrap());
    std::fs::write(dir.join("file"), "").unwrap();
    let unwritable = lock_caches(&dir.join("file/cache"), true, || panic!("waited"));
    assert!(unwritable.unwrap().is_none());
    std::fs::remove_dir_all(&dir).unwrap();
}
