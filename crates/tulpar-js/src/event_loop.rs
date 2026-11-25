//! HTML Living Standard §8.1.7 Event Loop and Microtask Processing.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::runtime::{JsError, JsRuntime};

/// Standard HTML task sources defining execution priority and categorization.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TaskSource {
    DomManipulation,
    UserInteraction,
    Timer,
    Networking,
    ScriptExecution,
}

/// An individual task in the macro-task queue.
pub struct Task {
    pub id: u64,
    pub source: TaskSource,
    pub action: Box<dyn FnOnce(&mut dyn JsRuntime) -> Result<(), JsError>>,
}

/// A microtask processed during microtask checkpoints.
pub struct Microtask {
    pub id: u64,
    pub action: Box<dyn FnOnce(&mut dyn JsRuntime) -> Result<(), JsError>>,
}

/// Shared handle for queueing tasks and microtasks without reentrancy borrow conflicts.
#[derive(Clone)]
pub struct TaskQueueHandle {
    tasks: Rc<RefCell<VecDeque<Task>>>,
    microtasks: Rc<RefCell<VecDeque<Microtask>>>,
    next_task_id: Rc<AtomicU64>,
    next_microtask_id: Rc<AtomicU64>,
}

impl TaskQueueHandle {
    pub fn new() -> Self {
        Self {
            tasks: Rc::new(RefCell::new(VecDeque::new())),
            microtasks: Rc::new(RefCell::new(VecDeque::new())),
            next_task_id: Rc::new(AtomicU64::new(1)),
            next_microtask_id: Rc::new(AtomicU64::new(1)),
        }
    }

    /// Queues a new task to the macro-task queue.
    pub fn queue_task<F>(&self, source: TaskSource, action: F) -> u64
    where
        F: FnOnce(&mut dyn JsRuntime) -> Result<(), JsError> + 'static,
    {
        let id = self.next_task_id.fetch_add(1, Ordering::Relaxed);
        self.tasks.borrow_mut().push_back(Task {
            id,
            source,
            action: Box::new(action),
        });
        id
    }

    /// Queues a microtask (e.g. queueMicrotask, MutationObserver, Promise reactions).
    pub fn queue_microtask<F>(&self, action: F) -> u64
    where
        F: FnOnce(&mut dyn JsRuntime) -> Result<(), JsError> + 'static,
    {
        let id = self.next_microtask_id.fetch_add(1, Ordering::Relaxed);
        self.microtasks.borrow_mut().push_back(Microtask {
            id,
            action: Box::new(action),
        });
        id
    }

    pub fn pending_tasks_count(&self) -> usize {
        self.tasks.borrow().len()
    }

    pub fn pending_microtasks_count(&self) -> usize {
        self.microtasks.borrow().len()
    }
}

impl Default for TaskQueueHandle {
    fn default() -> Self {
        Self::new()
    }
}

/// Lifecycle state of the browser event loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventLoopState {
    Running,
    Suspended,
    Terminated,
}

/// HTML Living Standard event loop coordinating macro-tasks, microtasks, and rendering.
pub struct EventLoop {
    state: EventLoopState,
    queue: TaskQueueHandle,
    performing_microtask_checkpoint: bool,
    executed_tasks_count: u64,
    executed_microtasks_count: u64,
}

impl EventLoop {
    pub fn new() -> Self {
        Self {
            state: EventLoopState::Running,
            queue: TaskQueueHandle::new(),
            performing_microtask_checkpoint: false,
            executed_tasks_count: 0,
            executed_microtasks_count: 0,
        }
    }

    pub fn with_queue(queue: TaskQueueHandle) -> Self {
        Self {
            state: EventLoopState::Running,
            queue,
            performing_microtask_checkpoint: false,
            executed_tasks_count: 0,
            executed_microtasks_count: 0,
        }
    }

    pub fn queue_handle(&self) -> TaskQueueHandle {
        self.queue.clone()
    }

    pub fn state(&self) -> EventLoopState {
        self.state
    }

    pub fn set_state(&mut self, state: EventLoopState) {
        self.state = state;
    }

    /// Queues a new task to the macro-task queue.
    pub fn queue_task<F>(&self, source: TaskSource, action: F) -> u64
    where
        F: FnOnce(&mut dyn JsRuntime) -> Result<(), JsError> + 'static,
    {
        self.queue.queue_task(source, action)
    }

    /// Queues a microtask (e.g. queueMicrotask, MutationObserver, Promise reactions).
    pub fn queue_microtask<F>(&self, action: F) -> u64
    where
        F: FnOnce(&mut dyn JsRuntime) -> Result<(), JsError> + 'static,
    {
        self.queue.queue_microtask(action)
    }

    /// HTML Event Loop: Performs a microtask checkpoint (§8.1.7.3).
    /// Drains all microtasks and executes pending ECMAScript promise jobs.
    pub fn perform_microtask_checkpoint(
        &mut self,
        runtime: &mut dyn JsRuntime,
    ) -> Result<usize, JsError> {
        if self.performing_microtask_checkpoint {
            return Ok(0);
        }

        self.performing_microtask_checkpoint = true;
        let mut processed = 0;

        loop {
            let next_microtask = self.queue.microtasks.borrow_mut().pop_front();
            match next_microtask {
                Some(microtask) => {
                    processed += 1;
                    self.executed_microtasks_count += 1;
                    (microtask.action)(runtime)?;

                    // Also run any ECMAScript jobs created by this microtask
                    let _ = runtime.run_jobs();
                }
                None => break,
            }
        }

        // Final drain of engine promise jobs
        let _ = runtime.run_jobs();

        self.performing_microtask_checkpoint = false;
        Ok(processed)
    }

    /// Performs a single turn/step of the HTML event loop (§8.1.7.1).
    /// 1. Runs oldest macro-task.
    /// 2. Performs microtask checkpoint.
    ///
    /// Returns true if any work was performed.
    pub fn step(&mut self, runtime: &mut dyn JsRuntime) -> Result<bool, JsError> {
        if self.state != EventLoopState::Running {
            return Ok(false);
        }

        let mut did_work = false;

        // 1. Dequeue and run oldest macro-task (borrow is released immediately upon pop)
        let maybe_task = self.queue.tasks.borrow_mut().pop_front();
        if let Some(task) = maybe_task {
            did_work = true;
            self.executed_tasks_count += 1;
            (task.action)(runtime)?;

            // 2. Perform microtask checkpoint immediately following task
            self.perform_microtask_checkpoint(runtime)?;
        } else if !self.queue.microtasks.borrow().is_empty() {
            // Standalone microtask checkpoint if microtasks are pending
            did_work = true;
            self.perform_microtask_checkpoint(runtime)?;
        }

        Ok(did_work)
    }

    /// Runs event loop steps until both task queue and microtask queue are completely empty.
    pub fn run_until_idle(&mut self, runtime: &mut dyn JsRuntime) -> Result<usize, JsError> {
        let mut total_steps = 0;
        while self.step(runtime)? {
            total_steps += 1;
            if total_steps > 10_000 {
                return Err(JsError::range_error(
                    "Event loop run_until_idle exceeded 10,000 steps (potential loop)",
                ));
            }
        }
        Ok(total_steps)
    }

    pub fn executed_tasks_count(&self) -> u64 {
        self.executed_tasks_count
    }

    pub fn executed_microtasks_count(&self) -> u64 {
        self.executed_microtasks_count
    }

    pub fn pending_tasks_count(&self) -> usize {
        self.queue.pending_tasks_count()
    }

    pub fn pending_microtasks_count(&self) -> usize {
        self.queue.pending_microtasks_count()
    }
}

impl Default for EventLoop {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::boa_adapter::BoaRuntimeAdapter;
    use std::sync::{Arc, Mutex};

    #[test]
    fn test_event_loop_task_and_microtask_order() {
        let mut event_loop = EventLoop::new();
        let mut runtime = BoaRuntimeAdapter::new();
        let execution_order = Arc::new(Mutex::new(Vec::new()));

        let order1 = execution_order.clone();
        event_loop.queue_task(TaskSource::ScriptExecution, move |_rt| {
            order1.lock().unwrap().push("macro1");
            Ok(())
        });

        let order_m = execution_order.clone();
        event_loop.queue_microtask(move |_rt| {
            order_m.lock().unwrap().push("micro1");
            Ok(())
        });

        let order2 = execution_order.clone();
        event_loop.queue_task(TaskSource::Timer, move |_rt| {
            order2.lock().unwrap().push("macro2");
            Ok(())
        });

        // Run until idle
        let steps = event_loop.run_until_idle(&mut runtime).unwrap();
        assert!(steps >= 2);

        let final_order = execution_order.lock().unwrap().clone();
        // First macro-task runs, followed immediately by microtask checkpoint, before second macro-task!
        assert_eq!(final_order, vec!["macro1", "micro1", "macro2"]);
    }

    #[test]
    fn test_event_loop_reentrancy_no_panic() {
        let mut event_loop = EventLoop::new();
        let mut runtime = BoaRuntimeAdapter::new();
        let q_handle = event_loop.queue_handle();
        let records = Arc::new(Mutex::new(Vec::new()));

        let records_clone = records.clone();
        let q1 = q_handle.clone();
        event_loop.queue_task(TaskSource::ScriptExecution, move |_rt| {
            records_clone.lock().unwrap().push("task1");
            // Reentrant queuing during task execution
            let records_clone2 = records_clone.clone();
            q1.queue_microtask(move |_rt2| {
                records_clone2.lock().unwrap().push("micro_nested");
                Ok(())
            });
            Ok(())
        });

        let steps = event_loop.run_until_idle(&mut runtime).unwrap();
        assert!(steps >= 1);
        assert_eq!(*records.lock().unwrap(), vec!["task1", "micro_nested"]);
    }
}
