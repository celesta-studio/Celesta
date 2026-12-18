//! Ending a bridge's runtime from another thread.

use std::process::Child;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

/// Ends [`ReactBridge`](crate::ReactBridge) runtimes from another thread,
/// for a deadline or a cancelled request. The runtime is killed, so a call
/// waiting on it (a `prepare()` that never resolves, a frame) fails as the
/// runtime exiting. Give a clone to
/// [`SpawnOptions::stop`](crate::SpawnOptions::stop); a runtime spawned
/// after [`Self::stop`] is killed as soon as it starts.
#[derive(Clone, Debug, Default)]
pub struct RuntimeStop {
    state: Arc<Mutex<StopState>>,
    parent: Option<Arc<Self>>,
}

#[derive(Debug, Default)]
struct StopState {
    stopped: bool,
    runtimes: Vec<Weak<Mutex<Child>>>,
}

impl RuntimeStop {
    /// A group that stops when this signal stops, but can also be stopped
    /// independently.
    #[must_use]
    pub fn child(&self) -> Self {
        Self {
            parent: Some(Arc::new(self.clone())),
            ..Self::default()
        }
    }

    /// Kills the runtimes, now or as soon as they are spawned. Each bridge still
    /// reaps it when dropped.
    pub fn stop(&self) {
        let mut state = lock(&self.state);
        state.stopped = true;
        for runtime in state.runtimes.drain(..).filter_map(|weak| weak.upgrade()) {
            let _ = lock(&runtime).kill();
        }
    }

    /// Whether [`Self::stop`] has been called.
    pub fn is_stopped(&self) -> bool {
        lock(&self.state).stopped
            || self
                .parent
                .as_ref()
                .is_some_and(|parent| parent.is_stopped())
    }

    /// Makes [`Self::stop`] kill `runtime`, at once when it was called
    /// already.
    pub(crate) fn watch(&self, runtime: &Arc<Mutex<Child>>) {
        if let Some(parent) = &self.parent {
            parent.watch(runtime);
        }
        let mut state = lock(&self.state);
        if state.stopped {
            let _ = lock(runtime).kill();
        } else {
            state.runtimes.retain(|weak| weak.strong_count() != 0);
            state.runtimes.push(Arc::downgrade(runtime));
        }
    }
}

/// Locks `mutex`, also after a panic while it was held: the child and the
/// stop state stay usable either way.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
