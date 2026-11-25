//! WHATWG HTML Tokenizer, Tree Builder, and parser integration.

pub mod entities;
pub mod parser;
pub mod token;
pub mod tokenizer;
pub mod tree_builder;

pub use parser::HtmlParser;
pub use token::{DoctypeToken, TagToken, Token};
pub use tokenizer::{Tokenizer, TokenizerState};
pub use tree_builder::{InsertionMode, TreeBuilder};
