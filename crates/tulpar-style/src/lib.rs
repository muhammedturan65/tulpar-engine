//! CSS Cascade, Inheritance, and Computed Style calculation.

pub mod cascade;
pub mod computed;
pub mod resolver;
pub mod values;

pub use cascade::Cascade;
pub use computed::ComputedStyle;
pub use resolver::StyleResolver;
pub use values::{
    AlignContent, AlignItems, AlignSelf, BoxShadow, BoxSizing, BreakValue, Clear, Color,
    ContainerType, Display, FlexDirection, FlexWrap, Float, GridAutoFlow, GridPlacement, GridTrack,
    JustifyContent, Length, Overflow, Position, RectLengths, TextShadow, WritingMode,
};
