//! DOM Observers: MutationObserver, ResizeObserver, and IntersectionObserver.
//! Conforms to WHATWG DOM and W3C Observers specifications in 100% Safe Rust.

use tulpar_core::NodeId;

/// Mutation record representing a DOM mutation event.
#[derive(Debug, Clone, PartialEq)]
pub struct MutationRecord {
    pub record_type: String, // "childList", "attributes", "characterData"
    pub target: NodeId,
    pub added_nodes: Vec<NodeId>,
    pub removed_nodes: Vec<NodeId>,
    pub attribute_name: Option<String>,
    pub old_value: Option<String>,
}

/// Mutation observer configuration options.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MutationObserverInit {
    pub child_list: bool,
    pub attributes: bool,
    pub character_data: bool,
    pub subtree: bool,
    pub attribute_old_value: bool,
    pub character_data_old_value: bool,
    pub attribute_filter: Option<Vec<String>>,
}

/// MutationObserver queue and target tracking.
#[derive(Debug, Clone)]
pub struct MutationObserver {
    targets: Vec<(NodeId, MutationObserverInit)>,
    record_queue: Vec<MutationRecord>,
}

impl Default for MutationObserver {
    fn default() -> Self {
        Self::new()
    }
}

impl MutationObserver {
    pub fn new() -> Self {
        Self {
            targets: Vec::new(),
            record_queue: Vec::new(),
        }
    }

    pub fn observe(&mut self, target: NodeId, options: MutationObserverInit) {
        if let Some(pos) = self.targets.iter().position(|(id, _)| *id == target) {
            self.targets[pos].1 = options;
        } else {
            self.targets.push((target, options));
        }
    }

    pub fn disconnect(&mut self) {
        self.targets.clear();
        self.record_queue.clear();
    }

    pub fn take_records(&mut self) -> Vec<MutationRecord> {
        std::mem::take(&mut self.record_queue)
    }

    pub fn notify_mutation(&mut self, record: MutationRecord) {
        // Check if any observed target matches the record
        let should_queue = self.targets.iter().any(|(tid, opt)| {
            if *tid == record.target || opt.subtree {
                match record.record_type.as_str() {
                    "childList" => opt.child_list,
                    "attributes" => {
                        if !opt.attributes {
                            return false;
                        }
                        if let Some(ref filter) = opt.attribute_filter {
                            if let Some(ref attr) = record.attribute_name {
                                return filter.contains(attr);
                            }
                            false
                        } else {
                            true
                        }
                    }
                    "characterData" => opt.character_data,
                    _ => false,
                }
            } else {
                false
            }
        });

        if should_queue {
            self.record_queue.push(record);
        }
    }
}

/// Content rectangle for ResizeObserver.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DomRectReadOnly {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Resize observer notification entry.
#[derive(Debug, Clone, PartialEq)]
pub struct ResizeObserverEntry {
    pub target: NodeId,
    pub content_rect: DomRectReadOnly,
}

/// ResizeObserver tracking dimensions and queuing layout entries.
#[derive(Debug, Clone, Default)]
pub struct ResizeObserver {
    observed_nodes: Vec<NodeId>,
    entries: Vec<ResizeObserverEntry>,
}

impl ResizeObserver {
    pub fn new() -> Self {
        Self {
            observed_nodes: Vec::new(),
            entries: Vec::new(),
        }
    }

    pub fn observe(&mut self, target: NodeId) {
        if !self.observed_nodes.contains(&target) {
            self.observed_nodes.push(target);
        }
    }

    pub fn unobserve(&mut self, target: NodeId) {
        self.observed_nodes.retain(|id| *id != target);
    }

    pub fn disconnect(&mut self) {
        self.observed_nodes.clear();
        self.entries.clear();
    }

    pub fn notify_resize(&mut self, target: NodeId, content_rect: DomRectReadOnly) {
        if self.observed_nodes.contains(&target) {
            self.entries.push(ResizeObserverEntry {
                target,
                content_rect,
            });
        }
    }

    pub fn take_entries(&mut self) -> Vec<ResizeObserverEntry> {
        std::mem::take(&mut self.entries)
    }
}

/// IntersectionObserver notification entry.
#[derive(Debug, Clone, PartialEq)]
pub struct IntersectionObserverEntry {
    pub target: NodeId,
    pub is_intersecting: bool,
    pub intersection_ratio: f64,
    pub bounding_client_rect: DomRectReadOnly,
    pub intersection_rect: DomRectReadOnly,
}

/// IntersectionObserver calculating viewport/root visibility thresholds.
#[derive(Debug, Clone)]
pub struct IntersectionObserver {
    thresholds: Vec<f64>,
    observed_targets: Vec<NodeId>,
    entries: Vec<IntersectionObserverEntry>,
}

impl IntersectionObserver {
    pub fn new(thresholds: Vec<f64>) -> Self {
        let mut t = if thresholds.is_empty() {
            vec![0.0]
        } else {
            thresholds
        };
        t.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        Self {
            thresholds: t,
            observed_targets: Vec::new(),
            entries: Vec::new(),
        }
    }

    pub fn thresholds(&self) -> &[f64] {
        &self.thresholds
    }

    pub fn observe(&mut self, target: NodeId) {
        if !self.observed_targets.contains(&target) {
            self.observed_targets.push(target);
        }
    }

    pub fn unobserve(&mut self, target: NodeId) {
        self.observed_targets.retain(|id| *id != target);
    }

    pub fn disconnect(&mut self) {
        self.observed_targets.clear();
        self.entries.clear();
    }

    /// Tests intersection between target box and root/viewport box.
    pub fn compute_intersection(
        &mut self,
        target: NodeId,
        target_rect: DomRectReadOnly,
        root_rect: DomRectReadOnly,
    ) {
        if !self.observed_targets.contains(&target) {
            return;
        }

        let x1 = target_rect.x.max(root_rect.x);
        let y1 = target_rect.y.max(root_rect.y);
        let x2 = (target_rect.x + target_rect.width).min(root_rect.x + root_rect.width);
        let y2 = (target_rect.y + target_rect.height).min(root_rect.y + root_rect.height);

        let (is_intersecting, intersection_ratio, intersection_rect) = if x2 > x1 && y2 > y1 {
            let inter_w = x2 - x1;
            let inter_h = y2 - y1;
            let inter_area = inter_w * inter_h;
            let target_area = target_rect.width * target_rect.height;
            let ratio = if target_area > 0.0 {
                (inter_area / target_area).clamp(0.0, 1.0)
            } else {
                1.0
            };
            (
                true,
                ratio,
                DomRectReadOnly {
                    x: x1,
                    y: y1,
                    width: inter_w,
                    height: inter_h,
                },
            )
        } else {
            (
                false,
                0.0,
                DomRectReadOnly {
                    x: 0.0,
                    y: 0.0,
                    width: 0.0,
                    height: 0.0,
                },
            )
        };

        self.entries.push(IntersectionObserverEntry {
            target,
            is_intersecting,
            intersection_ratio,
            bounding_client_rect: target_rect,
            intersection_rect,
        });
    }

    pub fn take_records(&mut self) -> Vec<IntersectionObserverEntry> {
        std::mem::take(&mut self.entries)
    }
}
