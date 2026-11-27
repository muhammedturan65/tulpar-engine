//! CSS Container Queries Level 1: Container Context and Query Evaluation.
//!
//! Evaluates container queries against nearest ancestor containers
//! that establish a container context (container-type: inline-size | size).

use tulpar_core::NodeId;
use tulpar_style::ContainerType;

#[derive(Debug, Clone, PartialEq)]
pub struct ContainerQuery {
    pub container_name: Option<String>,
    pub min_width: Option<f32>,
    pub max_width: Option<f32>,
}

impl ContainerQuery {
    pub fn matches(&self, container: &ContainerInfo) -> bool {
        if let Some(ref req_name) = self.container_name {
            if container.name.as_ref() != Some(req_name) {
                return false;
            }
        }

        if let Some(min_w) = self.min_width {
            if container.inline_size < min_w {
                return false;
            }
        }

        if let Some(max_w) = self.max_width {
            if container.inline_size > max_w {
                return false;
            }
        }

        true
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContainerInfo {
    pub node_id: NodeId,
    pub name: Option<String>,
    pub container_type: ContainerType,
    pub inline_size: f32,
    pub block_size: f32,
}

#[derive(Debug, Clone, Default)]
pub struct ContainerContext {
    pub containers: Vec<ContainerInfo>,
}

impl ContainerContext {
    pub fn new() -> Self {
        Self {
            containers: Vec::new(),
        }
    }

    pub fn push_container(&mut self, info: ContainerInfo) {
        self.containers.push(info);
    }

    pub fn pop_container(&mut self) -> Option<ContainerInfo> {
        self.containers.pop()
    }

    /// Finds the nearest ancestor container matching the optional container name.
    pub fn find_container(&self, name: Option<&str>) -> Option<&ContainerInfo> {
        self.containers.iter().rev().find(|c| {
            if let Some(n) = name {
                c.name.as_deref() == Some(n)
            } else {
                c.container_type != ContainerType::Normal
            }
        })
    }
}
