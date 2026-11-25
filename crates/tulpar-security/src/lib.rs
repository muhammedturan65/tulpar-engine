//! Security primitives, Origin model, Same-Site logic, and Public Suffix List for Tulpar Engine.

pub mod origin;
pub mod psl;

pub use origin::Origin;
pub use psl::{get_schemeful_site, PublicSuffixList, RuleEntry, SuffixKind};
