//! Arena-based DOM Tree implementation ensuring acyclic invariants and safe mutation.

use crate::types::{DocumentTypeData, ElementData, Namespace, NodeData};
use std::fmt;
use tulpar_core::NodeId;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DomError {
    HierarchyRequestError(&'static str),
    NotFoundError(&'static str),
    InvalidNodeId(NodeId),
}

impl fmt::Display for DomError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::HierarchyRequestError(msg) => write!(f, "HierarchyRequestError: {}", msg),
            Self::NotFoundError(msg) => write!(f, "NotFoundError: {}", msg),
            Self::InvalidNodeId(id) => write!(f, "InvalidNodeId: {}", id),
        }
    }
}

impl std::error::Error for DomError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub id: NodeId,
    pub data: NodeData,
    pub parent: Option<NodeId>,
    pub first_child: Option<NodeId>,
    pub last_child: Option<NodeId>,
    pub previous_sibling: Option<NodeId>,
    pub next_sibling: Option<NodeId>,
}

impl Node {
    fn new(id: NodeId, data: NodeData) -> Self {
        Self {
            id,
            data,
            parent: None,
            first_child: None,
            last_child: None,
            previous_sibling: None,
            next_sibling: None,
        }
    }
}

/// An arena-backed DOM tree where all nodes are stored in contiguous memory.
#[derive(Debug, Clone)]
pub struct DocumentTree {
    nodes: Vec<Option<Node>>,
    document_id: Option<NodeId>,
}

impl Default for DocumentTree {
    fn default() -> Self {
        Self::new()
    }
}

impl DocumentTree {
    pub fn new() -> Self {
        let mut tree = Self {
            nodes: Vec::new(),
            document_id: None,
        };
        let doc_id = tree.alloc_node(NodeData::Document);
        tree.document_id = Some(doc_id);
        tree
    }

    pub fn document_id(&self) -> NodeId {
        self.document_id
            .expect("DocumentTree must have a document node")
    }

    pub fn len(&self) -> usize {
        self.nodes.iter().filter(|n| n.is_some()).count()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn alloc_node(&mut self, data: NodeData) -> NodeId {
        let id = NodeId::new(self.nodes.len() as u64);
        self.nodes.push(Some(Node::new(id, data)));
        id
    }

    pub fn get(&self, id: NodeId) -> Option<&Node> {
        self.nodes
            .get(id.as_u64() as usize)
            .and_then(|n| n.as_ref())
    }

    pub fn get_mut(&mut self, id: NodeId) -> Option<&mut Node> {
        self.nodes
            .get_mut(id.as_u64() as usize)
            .and_then(|n| n.as_mut())
    }

    // Factory methods
    pub fn create_element(&mut self, tag_name: impl Into<String>, namespace: Namespace) -> NodeId {
        let data = NodeData::Element(ElementData::new(tag_name, namespace));
        self.alloc_node(data)
    }

    pub fn create_text(&mut self, text: impl Into<String>) -> NodeId {
        self.alloc_node(NodeData::Text(text.into()))
    }

    pub fn create_comment(&mut self, comment: impl Into<String>) -> NodeId {
        self.alloc_node(NodeData::Comment(comment.into()))
    }

    pub fn create_doctype(
        &mut self,
        name: impl Into<String>,
        public_id: impl Into<String>,
        system_id: impl Into<String>,
    ) -> NodeId {
        self.alloc_node(NodeData::DocumentType(DocumentTypeData {
            name: name.into(),
            public_id: public_id.into(),
            system_id: system_id.into(),
        }))
    }

    /// Checks whether `ancestor` is equal to or an ancestor of `descendant`.
    pub fn is_ancestor_of(&self, ancestor: NodeId, descendant: NodeId) -> bool {
        if ancestor == descendant {
            return true;
        }
        let mut curr = descendant;
        while let Some(node) = self.get(curr) {
            if let Some(parent_id) = node.parent {
                if parent_id == ancestor {
                    return true;
                }
                curr = parent_id;
            } else {
                break;
            }
        }
        false
    }

    /// Disconnects a node from its current parent and siblings.
    pub fn detach(&mut self, child_id: NodeId) -> Result<(), DomError> {
        let child = self
            .get(child_id)
            .ok_or(DomError::InvalidNodeId(child_id))?;
        let parent_id = match child.parent {
            Some(p) => p,
            None => return Ok(()), // Already detached
        };

        let prev_sibling = child.previous_sibling;
        let next_sibling = child.next_sibling;

        // Update siblings
        if let Some(prev) = prev_sibling {
            if let Some(prev_node) = self.get_mut(prev) {
                prev_node.next_sibling = next_sibling;
            }
        }
        if let Some(next) = next_sibling {
            if let Some(next_node) = self.get_mut(next) {
                next_node.previous_sibling = prev_sibling;
            }
        }

        // Update parent's first/last child
        if let Some(parent_node) = self.get_mut(parent_id) {
            if parent_node.first_child == Some(child_id) {
                parent_node.first_child = next_sibling;
            }
            if parent_node.last_child == Some(child_id) {
                parent_node.last_child = prev_sibling;
            }
        }

        // Reset child's pointers
        if let Some(child_node) = self.get_mut(child_id) {
            child_node.parent = None;
            child_node.previous_sibling = None;
            child_node.next_sibling = None;
        }

        Ok(())
    }

    /// Appends `child_id` as the last child of `parent_id`.
    pub fn append_child(&mut self, parent_id: NodeId, child_id: NodeId) -> Result<(), DomError> {
        self.insert_before(parent_id, child_id, None)
    }

    /// Inserts `child_id` as a child of `parent_id` immediately before `reference_child`.
    /// If `reference_child` is `None`, appends to the end.
    pub fn insert_before(
        &mut self,
        parent_id: NodeId,
        child_id: NodeId,
        reference_child: Option<NodeId>,
    ) -> Result<(), DomError> {
        if parent_id == child_id {
            return Err(DomError::HierarchyRequestError(
                "Cannot insert a node into itself",
            ));
        }

        // WHATWG DOM 4.2.3.3: If reference_child is child, return early
        if reference_child == Some(child_id) {
            return Ok(());
        }

        // Cycle check: child cannot be an ancestor of parent
        if self.is_ancestor_of(child_id, parent_id) {
            return Err(DomError::HierarchyRequestError(
                "Cannot insert an ancestor into its own descendant",
            ));
        }

        // Node type validation for parent
        let parent = self
            .get(parent_id)
            .ok_or(DomError::InvalidNodeId(parent_id))?;
        match &parent.data {
            NodeData::Document => {
                // Document can only contain DocumentType, Element, Comment
                let child = self
                    .get(child_id)
                    .ok_or(DomError::InvalidNodeId(child_id))?;
                match &child.data {
                    NodeData::Text(_) => {
                        return Err(DomError::HierarchyRequestError(
                            "Cannot append Text node to Document",
                        ))
                    }
                    NodeData::Element(_) => {
                        // Document can only have 1 root element
                        for c_id in self.children(parent_id) {
                            if c_id != child_id {
                                if let Some(c) = self.get(c_id) {
                                    if c.data.is_element() {
                                        return Err(DomError::HierarchyRequestError(
                                            "Document already has a root element",
                                        ));
                                    }
                                }
                            }
                        }
                    }
                    NodeData::DocumentType(_) => {
                        // Document can only have 1 DocumentType
                        for c_id in self.children(parent_id) {
                            if c_id != child_id {
                                if let Some(c) = self.get(c_id) {
                                    if c.data.is_document_type() {
                                        return Err(DomError::HierarchyRequestError(
                                            "Document already has a DocumentType",
                                        ));
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            NodeData::Element(_) => {
                // Elements can contain Element, Text, Comment (not Document, not DocumentType)
                let child = self
                    .get(child_id)
                    .ok_or(DomError::InvalidNodeId(child_id))?;
                if child.data.is_document() || child.data.is_document_type() {
                    return Err(DomError::HierarchyRequestError(
                        "Cannot insert Document or DocumentType into an Element",
                    ));
                }
            }
            NodeData::Text(_) | NodeData::Comment(_) | NodeData::DocumentType(_) => {
                return Err(DomError::HierarchyRequestError(
                    "Leaf nodes cannot have children",
                ));
            }
        }

        // Verify reference child belongs to parent
        if let Some(ref_id) = reference_child {
            let ref_node = self.get(ref_id).ok_or(DomError::InvalidNodeId(ref_id))?;
            if ref_node.parent != Some(parent_id) {
                return Err(DomError::NotFoundError(
                    "Reference child is not a child of this parent",
                ));
            }
        }

        // Detach child from previous parent if attached
        self.detach(child_id)?;

        // Now link into new parent
        match reference_child {
            None => {
                // Append as last child
                let prev_last = self.get(parent_id).and_then(|p| p.last_child);
                if let Some(last_id) = prev_last {
                    if let Some(last_node) = self.get_mut(last_id) {
                        last_node.next_sibling = Some(child_id);
                    }
                }

                if let Some(child_node) = self.get_mut(child_id) {
                    child_node.parent = Some(parent_id);
                    child_node.previous_sibling = prev_last;
                    child_node.next_sibling = None;
                }

                if let Some(parent_node) = self.get_mut(parent_id) {
                    if parent_node.first_child.is_none() {
                        parent_node.first_child = Some(child_id);
                    }
                    parent_node.last_child = Some(child_id);
                }
            }
            Some(ref_id) => {
                let prev_sibling = self.get(ref_id).and_then(|r| r.previous_sibling);

                if let Some(prev_id) = prev_sibling {
                    if let Some(prev_node) = self.get_mut(prev_id) {
                        prev_node.next_sibling = Some(child_id);
                    }
                } else {
                    // ref_id was the first_child!
                    if let Some(parent_node) = self.get_mut(parent_id) {
                        parent_node.first_child = Some(child_id);
                    }
                }

                if let Some(ref_node) = self.get_mut(ref_id) {
                    ref_node.previous_sibling = Some(child_id);
                }

                if let Some(child_node) = self.get_mut(child_id) {
                    child_node.parent = Some(parent_id);
                    child_node.previous_sibling = prev_sibling;
                    child_node.next_sibling = Some(ref_id);
                }
            }
        }

        Ok(())
    }

    /// Removes a child from a parent node.
    pub fn remove_child(&mut self, parent_id: NodeId, child_id: NodeId) -> Result<(), DomError> {
        let child = self
            .get(child_id)
            .ok_or(DomError::InvalidNodeId(child_id))?;
        if child.parent != Some(parent_id) {
            return Err(DomError::NotFoundError(
                "The node to be removed is not a child of this parent",
            ));
        }
        self.detach(child_id)
    }

    /// Replaces `old_child` with `new_child` under `parent_id`.
    pub fn replace_child(
        &mut self,
        parent_id: NodeId,
        new_child: NodeId,
        old_child: NodeId,
    ) -> Result<(), DomError> {
        if new_child == old_child {
            return Ok(());
        }
        self.insert_before(parent_id, new_child, Some(old_child))?;
        self.remove_child(parent_id, old_child)?;
        Ok(())
    }

    /// Returns an iterator over direct children IDs of a node.
    pub fn children(&self, parent_id: NodeId) -> Vec<NodeId> {
        let mut result = Vec::new();
        let mut curr = self.get(parent_id).and_then(|p| p.first_child);
        while let Some(id) = curr {
            result.push(id);
            curr = self.get(id).and_then(|n| n.next_sibling);
        }
        result
    }

    /// Serializes a node and its descendants into an indented debug tree string.
    pub fn to_debug_string(&self, root_id: NodeId, indent: usize) -> String {
        let mut out = String::new();
        let prefix = "  ".repeat(indent);

        if let Some(node) = self.get(root_id) {
            match &node.data {
                NodeData::Document => out.push_str(&format!("{}#document\n", prefix)),
                NodeData::DocumentType(doctype) => {
                    out.push_str(&format!("{}<!DOCTYPE {}>\n", prefix, doctype.name))
                }
                NodeData::Element(elem) => {
                    let mut attrs_str = String::new();
                    for (k, v) in &elem.attributes {
                        attrs_str.push_str(&format!(" {}=\"{}\"", k, v.value));
                    }
                    out.push_str(&format!("{}<{}{}>\n", prefix, elem.tag_name, attrs_str));
                }
                NodeData::Text(t) => {
                    let trimmed = t.trim();
                    if !trimmed.is_empty() {
                        out.push_str(&format!("{}\"{}\"\n", prefix, trimmed));
                    }
                }
                NodeData::Comment(c) => out.push_str(&format!("{}<!--{}-->\n", prefix, c)),
            }

            for child_id in self.children(root_id) {
                out.push_str(&self.to_debug_string(child_id, indent + 1));
            }
        }

        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tree_construction_and_traversal() {
        let mut tree = DocumentTree::new();
        let doc_id = tree.document_id();

        let doctype = tree.create_doctype("html", "", "");
        tree.append_child(doc_id, doctype).unwrap();

        let html = tree.create_element("html", Namespace::Html);
        tree.append_child(doc_id, html).unwrap();

        let body = tree.create_element("body", Namespace::Html);
        tree.append_child(html, body).unwrap();

        let p = tree.create_element("p", Namespace::Html);
        tree.append_child(body, p).unwrap();

        let text = tree.create_text("Hello, Tulpar!");
        tree.append_child(p, text).unwrap();

        let children = tree.children(doc_id);
        assert_eq!(children.len(), 2);
        assert_eq!(children[0], doctype);
        assert_eq!(children[1], html);

        let body_children = tree.children(body);
        assert_eq!(body_children.len(), 1);
        assert_eq!(body_children[0], p);

        let debug_str = tree.to_debug_string(doc_id, 0);
        assert!(debug_str.contains("<!DOCTYPE html>"));
        assert!(debug_str.contains("<html>"));
        assert!(debug_str.contains("<body>"));
        assert!(debug_str.contains("<p>"));
        assert!(debug_str.contains("\"Hello, Tulpar!\""));
    }

    #[test]
    fn test_cycle_rejection() {
        let mut tree = DocumentTree::new();
        let doc_id = tree.document_id();

        let div1 = tree.create_element("div", Namespace::Html);
        let div2 = tree.create_element("div", Namespace::Html);

        tree.append_child(doc_id, div1).unwrap();
        tree.append_child(div1, div2).unwrap();

        // Attempting to insert div1 inside div2 should fail with HierarchyRequestError!
        let result = tree.append_child(div2, div1);
        assert!(result.is_err());
        assert!(matches!(
            result.unwrap_err(),
            DomError::HierarchyRequestError(_)
        ));
    }

    #[test]
    fn test_leaf_nodes_reject_children() {
        let mut tree = DocumentTree::new();
        let text = tree.create_text("I am a text node");
        let elem = tree.create_element("span", Namespace::Html);

        let result = tree.append_child(text, elem);
        assert!(result.is_err());
        assert!(matches!(
            result.unwrap_err(),
            DomError::HierarchyRequestError(_)
        ));
    }

    #[test]
    fn test_insert_before_and_detach() {
        let mut tree = DocumentTree::new();
        let doc_id = tree.document_id();
        let html = tree.create_element("html", Namespace::Html);
        tree.append_child(doc_id, html).unwrap();

        let p1 = tree.create_element("p1", Namespace::Html);
        let p2 = tree.create_element("p2", Namespace::Html);
        let p3 = tree.create_element("p3", Namespace::Html);

        tree.append_child(html, p1).unwrap();
        tree.append_child(html, p3).unwrap();
        // Insert p2 before p3
        tree.insert_before(html, p2, Some(p3)).unwrap();

        let children = tree.children(html);
        assert_eq!(children, vec![p1, p2, p3]);

        // Remove p2
        tree.remove_child(html, p2).unwrap();
        let children_after = tree.children(html);
        assert_eq!(children_after, vec![p1, p3]);
    }

    #[test]
    fn test_rev_01_self_reference_insert_before_no_op() {
        let mut tree = DocumentTree::new();
        let p = tree.create_element("div", Namespace::Html);
        let c = tree.create_element("span", Namespace::Html);
        tree.append_child(tree.document_id(), p).unwrap();
        tree.append_child(p, c).unwrap();

        // Inserting child before itself must be a safe no-op
        tree.insert_before(p, c, Some(c)).unwrap();
        let children = tree.children(p);
        assert_eq!(children, vec![c]);
    }

    #[test]
    fn test_rev_02_default_document_tree_is_valid() {
        let tree = DocumentTree::default();
        assert_eq!(tree.document_id().as_u64(), 0);
        let doc_node = tree.get(tree.document_id());
        assert!(doc_node.is_some());
        assert!(doc_node.unwrap().data.is_document());
    }
}
