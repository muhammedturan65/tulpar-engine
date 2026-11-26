//! Fragment tree: immutable post-layout geometric representation.

use std::fmt;
use tulpar_core::{NodeId, Rect};
use tulpar_style::ComputedStyle;

/// Unique index identifying a fragment node in the FragmentTree arena.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FragmentId(pub usize);

impl fmt::Display for FragmentId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Fragment#{}", self.0)
    }
}

/// The visual structural role of a fragment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FragmentKind {
    /// Standard block box (e.g. div, p, section).
    Block,
    /// Inline box (e.g. span, strong, a).
    Inline,
    /// Line box holding inline content in an Inline Formatting Context.
    Line,
    /// Rendered text run.
    Text,
    /// Anonymous block or inline generated for layout structural normalization.
    Anonymous,
    /// Flex container box.
    Flex,
    /// Grid container box.
    Grid,
}

/// A single node in the fragment tree.
#[derive(Debug, Clone, PartialEq)]
pub struct FragmentNode {
    pub id: FragmentId,
    /// Back-reference to the DOM element, if any.
    pub node_id: Option<NodeId>,
    pub kind: FragmentKind,
    /// Outer border-box geometry in absolute document coordinates.
    pub bounds: Rect<f32>,
    /// Inner content area geometry in absolute document coordinates.
    pub content_bounds: Rect<f32>,
    /// Text content if this is a text fragment.
    pub text: Option<String>,
    /// Tag name or label for inspection and diagnostics.
    pub tag_name: Option<String>,
    /// DOM id attribute if present (e.g. "header", "main").
    pub id_attr: Option<String>,
    /// Fully resolved computed style.
    pub style: Option<ComputedStyle>,
    /// Child fragment IDs.
    pub children: Vec<FragmentId>,
    /// Parent fragment ID.
    pub parent: Option<FragmentId>,
}

/// Immutable geometric tree produced by the layout engine.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FragmentTree {
    arena: Vec<FragmentNode>,
    root: Option<FragmentId>,
}

impl FragmentTree {
    pub fn new() -> Self {
        Self {
            arena: Vec::new(),
            root: None,
        }
    }

    /// Allocates a new fragment node in the arena and returns its FragmentId.
    #[allow(clippy::too_many_arguments)]
    pub fn alloc(
        &mut self,
        node_id: Option<NodeId>,
        kind: FragmentKind,
        bounds: Rect<f32>,
        content_bounds: Rect<f32>,
        text: Option<String>,
        tag_name: Option<String>,
        id_attr: Option<String>,
        style: Option<ComputedStyle>,
    ) -> FragmentId {
        let id = FragmentId(self.arena.len());
        self.arena.push(FragmentNode {
            id,
            node_id,
            kind,
            bounds,
            content_bounds,
            text,
            tag_name,
            id_attr,
            style,
            children: Vec::new(),
            parent: None,
        });
        id
    }

    /// Appends a child fragment to a parent fragment.
    pub fn append_child(&mut self, parent_id: FragmentId, child_id: FragmentId) {
        if let Some(parent) = self.arena.get_mut(parent_id.0) {
            parent.children.push(child_id);
        }
        if let Some(child) = self.arena.get_mut(child_id.0) {
            child.parent = Some(parent_id);
        }
    }

    /// Sets the root fragment of the tree.
    pub fn set_root(&mut self, root_id: FragmentId) {
        self.root = Some(root_id);
    }

    pub fn root(&self) -> Option<FragmentId> {
        self.root
    }

    pub fn get(&self, id: FragmentId) -> Option<&FragmentNode> {
        self.arena.get(id.0)
    }

    pub fn get_mut(&mut self, id: FragmentId) -> Option<&mut FragmentNode> {
        self.arena.get_mut(id.0)
    }

    pub fn len(&self) -> usize {
        self.arena.len()
    }

    pub fn is_empty(&self) -> bool {
        self.arena.is_empty()
    }

    /// Finds the first fragment matching the specified id attribute.
    pub fn find_by_id(&self, id: &str) -> Option<&FragmentNode> {
        self.arena
            .iter()
            .find(|frag| frag.id_attr.as_deref() == Some(id))
    }

    /// Finds the first fragment matching the specified tag name.
    pub fn find_by_tag(&self, tag: &str) -> Option<&FragmentNode> {
        self.arena
            .iter()
            .find(|frag| frag.tag_name.as_deref() == Some(tag))
    }

    /// Generates a human-readable visual string representation of the fragment tree.
    pub fn to_debug_string(&self, id: FragmentId, indent_level: usize) -> String {
        let node = match self.get(id) {
            Some(n) => n,
            None => return String::new(),
        };

        let indent = "  ".repeat(indent_level);
        let tag = node.tag_name.as_deref().unwrap_or("anon");
        let id_suffix = node
            .id_attr
            .as_deref()
            .map(|id| format!("#{}", id))
            .unwrap_or_default();
        let kind_str = match node.kind {
            FragmentKind::Block => "Block",
            FragmentKind::Inline => "Inline",
            FragmentKind::Line => "Line",
            FragmentKind::Text => "Text",
            FragmentKind::Anonymous => "Anon",
            FragmentKind::Flex => "Flex",
            FragmentKind::Grid => "Grid",
        };

        let mut out = format!(
            "{}[{}] <{}{}> at ({:.1}, {:.1}) size {:.1}x{:.1}",
            indent,
            kind_str,
            tag,
            id_suffix,
            node.bounds.origin.x,
            node.bounds.origin.y,
            node.bounds.size.width,
            node.bounds.size.height
        );

        if let Some(ref txt) = node.text {
            out.push_str(&format!(" \"{}\"", txt.trim()));
        }
        out.push('\n');

        for child in &node.children {
            out.push_str(&self.to_debug_string(*child, indent_level + 1));
        }

        out
    }
}
