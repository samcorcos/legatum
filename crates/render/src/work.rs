//! Painting off the drawing thread. The browser's WebAssembly has one thread, so there the work waits in a queue that
//! the drawing loop takes from between frames ([`run_next`]).

#[cfg(not(target_arch = "wasm32"))]
mod threads {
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
}

#[cfg(target_arch = "wasm32")]
mod threads {
    use std::cell::RefCell;
    use std::collections::VecDeque;

    type Queue = RefCell<VecDeque<Box<dyn FnOnce()>>>;

    thread_local! {
        static FIRST: Queue = RefCell::default();
        static QUEUE: Queue = RefCell::default();
    }

    pub fn spawn(job: impl FnOnce() + Send + 'static) {
        QUEUE.with(|q| q.borrow_mut().push_back(Box::new(job)));
    }

    /// Before anything [`spawn`] was given, in the order asked.
    pub fn spawn_first(job: impl FnOnce() + Send + 'static) {
        FIRST.with(|q| q.borrow_mut().push_back(Box::new(job)));
    }

    pub fn spawn_alone(_name: &str, job: impl FnOnce() + Send + 'static) {
        spawn(job);
    }

    /// Do the next job waiting. False if there was none.
    pub fn run_next() -> bool {
        let next = |q: &Queue| q.borrow_mut().pop_front();
        let job = FIRST.with(next).or_else(|| QUEUE.with(next));
        job.map(|job| job()).is_some()
    }
}

pub use threads::*;
