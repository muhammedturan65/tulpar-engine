//! Core DOM node representations, attributes, and namespace support.

use std::collections::HashMap;

/// Standard XML/HTML namespaces defined in the DOM standard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Namespace {
    #[default]
    Html,
    Svg,
    MathML,
    Xml,
    Xmlns,
    Custom(&'static str),
}

impl Namespace {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Html => "http://www.w3.org/1999/xhtml",
            Self::Svg => "http://www.w3.org/2000/svg",
            Self::MathML => "http://www.w3.org/1998/Math/MathML",
            Self::Xml => "http://www.w3.org/XML/1998/namespace",
            Self::Xmlns => "http://www.w3.org/2000/xmlns/",
            Self::Custom(uri) => uri,
        }
    }
}

/// An attribute on a DOM element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attribute {
    pub name: String,
    pub value: String,
    pub prefix: Option<String>,
    pub namespace: Option<Namespace>,
}

impl Attribute {
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
            prefix: None,
            namespace: None,
        }
    }

    pub fn with_namespace(
        name: impl Into<String>,
        value: impl Into<String>,
        prefix: Option<String>,
        namespace: Option<Namespace>,
    ) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
            prefix,
            namespace,
        }
    }
}

/// Information specific to a DocumentType node (<!DOCTYPE ...>).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentTypeData {
    pub name: String,
    pub public_id: String,
    pub system_id: String,
}

/// Information specific to an Element node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElementData {
    pub tag_name: String,
    pub namespace: Namespace,
    pub attributes: HashMap<String, Attribute>,
}

impl ElementData {
    pub fn new(tag_name: impl Into<String>, namespace: Namespace) -> Self {
        Self {
            tag_name: tag_name.into(),
            namespace,
            attributes: HashMap::new(),
        }
    }

    pub fn get_attribute(&self, name: &str) -> Option<&str> {
        self.attributes.get(name).map(|attr| attr.value.as_str())
    }

    pub fn set_attribute(&mut self, name: impl Into<String>, value: impl Into<String>) {
        let n = name.into();
        let attr = Attribute::new(n.clone(), value);
        self.attributes.insert(n, attr);
    }

    pub fn remove_attribute(&mut self, name: &str) -> Option<Attribute> {
        self.attributes.remove(name)
    }

    pub fn has_attribute(&self, name: &str) -> bool {
        self.attributes.contains_key(name)
    }
}

/// Specific data payload for each DOM node variant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeData {
    Document,
    DocumentType(DocumentTypeData),
    Element(ElementData),
    Text(String),
    Comment(String),
}

impl NodeData {
    pub fn is_element(&self) -> bool {
        matches!(self, Self::Element(_))
    }

    pub fn is_text(&self) -> bool {
        matches!(self, Self::Text(_))
    }

    pub fn is_document(&self) -> bool {
        matches!(self, Self::Document)
    }

    pub fn is_document_type(&self) -> bool {
        matches!(self, Self::DocumentType(_))
    }

    pub fn is_comment(&self) -> bool {
        matches!(self, Self::Comment(_))
    }

    pub fn as_element(&self) -> Option<&ElementData> {
        match self {
            Self::Element(e) => Some(e),
            _ => None,
        }
    }

    pub fn as_element_mut(&mut self) -> Option<&mut ElementData> {
        match self {
            Self::Element(e) => Some(e),
            _ => None,
        }
    }

    pub fn as_text(&self) -> Option<&str> {
        match self {
            Self::Text(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_text_mut(&mut self) -> Option<&mut String> {
        match self {
            Self::Text(s) => Some(s),
            _ => None,
        }
    }
}
