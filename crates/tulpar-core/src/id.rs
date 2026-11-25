//! Strongly-typed IDs for Tulpar Engine core primitives.

use std::fmt;

macro_rules! define_id {
    ($name:ident, $doc:expr) => {
        #[doc = $doc]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(pub u64);

        impl $name {
            #[inline]
            pub const fn new(id: u64) -> Self {
                Self(id)
            }

            #[inline]
            pub const fn as_u64(&self) -> u64 {
                self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}({})", stringify!($name), self.0)
            }
        }
    };
}

define_id!(
    NodeId,
    "A unique identifier for a DOM Node within a document."
);
define_id!(
    FrameId,
    "A unique identifier for a browsing context / frame."
);
define_id!(PageId, "A unique identifier for a Web Page instance.");
define_id!(TabId, "A unique identifier for a Browser tab.");
define_id!(ProcessId, "An identifier for an isolated engine process.");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_id_equality_and_display() {
        let node1 = NodeId::new(42);
        let node2 = NodeId::new(42);
        let node3 = NodeId::new(43);

        assert_eq!(node1, node2);
        assert_ne!(node1, node3);
        assert_eq!(node1.as_u64(), 42);
        assert_eq!(format!("{}", node1), "NodeId(42)");
    }
}
