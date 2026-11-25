//! HTML Timer APIs (setTimeout, clearTimeout) with safe cooperative scheduler.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::event_loop::{EventLoop, TaskQueueHandle, TaskSource};
use crate::runtime::{JsError, JsRuntime, JsValue};

pub struct TimerEntry {
    pub id: u64,
    pub delay_ms: u64,
    pub remaining_ms: u64,
    pub action: Box<dyn FnOnce(&mut dyn JsRuntime) -> Result<(), JsError> + 'static>,
}

/// Manages browser timers and queues tasks to the event loop upon expiration.
pub struct TimerManager {
    next_timer_id: AtomicU64,
    timers: HashMap<u64, TimerEntry>,
}

impl TimerManager {
    pub fn new() -> Self {
        Self {
            next_timer_id: AtomicU64::new(1),
            timers: HashMap::new(),
        }
    }

    /// Registers a new timeout with a Rust closure and returns its unique ID.
    pub fn set_timeout<F>(&mut self, delay_ms: u64, action: F) -> u64
    where
        F: FnOnce(&mut dyn JsRuntime) -> Result<(), JsError> + 'static,
    {
        let id = self.next_timer_id.fetch_add(1, Ordering::Relaxed);
        self.timers.insert(
            id,
            TimerEntry {
                id,
                delay_ms,
                remaining_ms: delay_ms,
                action: Box::new(action),
            },
        );
        id
    }

    /// Registers a new timeout invoking a JavaScript function handle with optional arguments.
    pub fn set_timeout_fn(&mut self, delay_ms: u64, func_handle: u64, args: Vec<JsValue>) -> u64 {
        self.set_timeout(delay_ms, move |runtime: &mut dyn JsRuntime| {
            runtime.call_function(func_handle, None, &args)?;
            Ok(())
        })
    }

    /// Cancels a pending timeout. Returns true if the timer was found and cancelled.
    pub fn clear_timeout(&mut self, id: u64) -> bool {
        self.timers.remove(&id).is_some()
    }

    /// Advances simulated time by elapsed_ms. Any expired timers are moved to the event loop's task queue.
    pub fn tick(&mut self, elapsed_ms: u64, event_loop: &mut EventLoop) {
        let mut expired_ids = Vec::new();

        for (id, timer) in self.timers.iter_mut() {
            if timer.remaining_ms <= elapsed_ms {
                expired_ids.push(*id);
            } else {
                timer.remaining_ms -= elapsed_ms;
            }
        }

        for id in expired_ids {
            if let Some(timer) = self.timers.remove(&id) {
                event_loop.queue_task(TaskSource::Timer, timer.action);
            }
        }
    }

    /// Advances simulated time using a TaskQueueHandle directly.
    pub fn tick_queue(&mut self, elapsed_ms: u64, queue: &TaskQueueHandle) {
        let mut expired_ids = Vec::new();

        for (id, timer) in self.timers.iter_mut() {
            if timer.remaining_ms <= elapsed_ms {
                expired_ids.push(*id);
            } else {
                timer.remaining_ms -= elapsed_ms;
            }
        }

        for id in expired_ids {
            if let Some(timer) = self.timers.remove(&id) {
                queue.queue_task(TaskSource::Timer, timer.action);
            }
        }
    }

    pub fn active_timers_count(&self) -> usize {
        self.timers.len()
    }
}

impl Default for TimerManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};
    use crate::boa_adapter::BoaRuntimeAdapter;

    #[test]
    fn test_timer_scheduling_and_cancellation() {
        let mut timers = TimerManager::new();
        let mut event_loop = EventLoop::new();
        let mut runtime = BoaRuntimeAdapter::new();
        let fired = Arc::new(Mutex::new(false));

        let fired_clone = fired.clone();
        let _t1 = timers.set_timeout(50, move |_rt| {
            *fired_clone.lock().unwrap() = true;
            Ok(())
        });

        assert_eq!(timers.active_timers_count(), 1);

        // Tick only 20ms - should not fire
        timers.tick(20, &mut event_loop);
        assert_eq!(*fired.lock().unwrap(), false);
        assert_eq!(timers.active_timers_count(), 1);

        // Tick remaining 30ms - expired and queued to event loop
        timers.tick(30, &mut event_loop);
        assert_eq!(timers.active_timers_count(), 0);

        // Run event loop to execute the timer task
        event_loop.run_until_idle(&mut runtime).unwrap();
        assert_eq!(*fired.lock().unwrap(), true);
    }

    #[test]
    fn test_timer_clear() {
        let mut timers = TimerManager::new();
        let mut event_loop = EventLoop::new();
        let mut runtime = BoaRuntimeAdapter::new();
        let fired = Arc::new(Mutex::new(false));

        let fired_clone = fired.clone();
        let t1 = timers.set_timeout(50, move |_rt| {
            *fired_clone.lock().unwrap() = true;
            Ok(())
        });

        assert!(timers.clear_timeout(t1));
        timers.tick(100, &mut event_loop);
        event_loop.run_until_idle(&mut runtime).unwrap();
        assert_eq!(*fired.lock().unwrap(), false);
    }
}
