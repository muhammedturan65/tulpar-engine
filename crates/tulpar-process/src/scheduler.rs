//! Multithreaded Cooperative Task Scheduler and Task Prioritization Engine.
//!
//! Schedules CPU-intensive and async tasks across worker threads according to
//! priority queues (Input > Animation/VSync > Default > Idle/GC) preventing UI jank.

use std::cmp::Ordering;
use std::collections::BinaryHeap;
use std::fmt;
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TaskPriority {
    IdleAndGarbageCollection = 0,
    DefaultExecution = 1,
    CompositingAndAnimation = 2,
    InputAndNavigation = 3,
}

impl fmt::Display for TaskPriority {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InputAndNavigation => write!(f, "Input & Navigation (High)"),
            Self::CompositingAndAnimation => write!(f, "Compositing & Animation (VSync)"),
            Self::DefaultExecution => write!(f, "Default"),
            Self::IdleAndGarbageCollection => write!(f, "Idle & GC (Low)"),
        }
    }
}

pub struct ScheduledTask {
    pub task_id: u64,
    pub priority: TaskPriority,
    pub sequence: u64,
    pub work: Box<dyn FnOnce() + Send + 'static>,
}

impl PartialEq for ScheduledTask {
    fn eq(&self, other: &Self) -> bool {
        self.task_id == other.task_id
    }
}

impl Eq for ScheduledTask {}

impl PartialOrd for ScheduledTask {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for ScheduledTask {
    fn cmp(&self, other: &Self) -> Ordering {
        // Higher priority first; if equal, earlier sequence first
        match self.priority.cmp(&other.priority) {
            Ordering::Equal => other.sequence.cmp(&self.sequence),
            ord => ord,
        }
    }
}

#[derive(Default)]
struct SchedulerState {
    heap: BinaryHeap<ScheduledTask>,
    active_tasks: usize,
    completed_count: usize,
    is_shutdown: bool,
}

pub struct TaskScheduler {
    state: Arc<Mutex<SchedulerState>>,
    next_task_id: Arc<Mutex<u64>>,
    worker_count: usize,
    threads: Vec<JoinHandle<()>>,
}

impl TaskScheduler {
    pub fn new(worker_count: usize) -> Self {
        let state = Arc::new(Mutex::new(SchedulerState::default()));
        let next_task_id = Arc::new(Mutex::new(1));
        let mut threads = Vec::new();

        for _ in 0..worker_count {
            let state_clone = state.clone();
            let handle = thread::spawn(move || loop {
                let task_opt = {
                    let mut s = state_clone.lock().unwrap();
                    if s.is_shutdown && s.heap.is_empty() && s.active_tasks == 0 {
                        break;
                    }
                    if let Some(task) = s.heap.pop() {
                        s.active_tasks += 1;
                        Some(task)
                    } else {
                        None
                    }
                };

                if let Some(task) = task_opt {
                    (task.work)();
                    let mut s = state_clone.lock().unwrap();
                    s.active_tasks = s.active_tasks.saturating_sub(1);
                    s.completed_count += 1;
                } else {
                    thread::yield_now();
                }
            });
            threads.push(handle);
        }

        Self {
            state,
            next_task_id,
            worker_count,
            threads,
        }
    }

    pub fn worker_count(&self) -> usize {
        self.worker_count
    }

    /// Spawns a new prioritized task into the scheduler.
    pub fn schedule<F>(&self, priority: TaskPriority, work: F) -> u64
    where
        F: FnOnce() + Send + 'static,
    {
        let mut id_lock = self.next_task_id.lock().unwrap();
        let task_id = *id_lock;
        *id_lock += 1;

        let task = ScheduledTask {
            task_id,
            priority,
            sequence: task_id,
            work: Box::new(work),
        };

        let mut s = self.state.lock().unwrap();
        s.heap.push(task);
        task_id
    }

    pub fn pending_task_count(&self) -> usize {
        let s = self.state.lock().unwrap();
        s.heap.len()
    }

    pub fn completed_task_count(&self) -> usize {
        let s = self.state.lock().unwrap();
        s.completed_count
    }

    /// Blocks cooperatively until all pending and currently executing tasks have completed.
    pub fn wait_until_idle(&self) {
        loop {
            {
                let s = self.state.lock().unwrap();
                if s.heap.is_empty() && s.active_tasks == 0 {
                    break;
                }
            }
            thread::yield_now();
        }
    }

    pub fn shutdown(mut self) {
        {
            let mut s = self.state.lock().unwrap();
            s.is_shutdown = true;
        }

        for handle in self.threads.drain(..) {
            let _ = handle.join();
        }
    }
}
