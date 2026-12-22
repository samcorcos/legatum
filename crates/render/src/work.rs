//! Painting off the drawing thread. The browser's WebAssembly has one thread, so there the work waits in a queue that
//! the drawing loop takes from between frames ([`run_next`]).

#[cfg(not(target_arch = "wasm32"))]
mod threads {
    /// On rayon's threads.
    pub fn spawn(job: impl FnOnce() + Send + 'static) {
        rayon::spawn(job);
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

    thread_local! {
        static QUEUE: RefCell<VecDeque<Box<dyn FnOnce()>>> = RefCell::default();
    }

    pub fn spawn(job: impl FnOnce() + Send + 'static) {
        QUEUE.with(|q| q.borrow_mut().push_back(Box::new(job)));
    }

    pub fn spawn_alone(_name: &str, job: impl FnOnce() + Send + 'static) {
        spawn(job);
    }

    /// Do the oldest job waiting. False if there was none.
    pub fn run_next() -> bool {
        let job = QUEUE.with(|q| q.borrow_mut().pop_front());
        job.map(|job| job()).is_some()
    }
}

pub use threads::*;
