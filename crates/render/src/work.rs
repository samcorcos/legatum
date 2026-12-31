//! Paint chunks and pieces on background threads for the native renderer.

use std::sync::OnceLock;

/// On rayon's threads.
pub fn spawn(job: impl FnOnce() + Send + 'static) {
    rayon::spawn(job);
}

/// Without waiting for anything [`spawn`] was given: on two threads kept for this, in the order asked.
pub fn spawn_first(job: impl FnOnce() + Send + 'static) {
    static POOL: OnceLock<rayon::ThreadPool> = OnceLock::new();
    let pool = POOL.get_or_init(|| {
        rayon::ThreadPoolBuilder::new()
            .num_threads(2)
            .thread_name(|i| format!("legatum pieces {i}"))
            .build()
            .expect("piece painting threads")
    });
    pool.spawn(job);
}

/// On a thread of its own.
pub fn spawn_alone(name: &str, job: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new()
        .name(name.into())
        .spawn(job)
        .expect("map update thread");
}
