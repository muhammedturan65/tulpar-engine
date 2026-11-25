//! High-level HTML parser interface parsing string input into a DocumentTree.

use crate::token::Token;
use crate::tokenizer::Tokenizer;
use crate::tree_builder::TreeBuilder;
use tulpar_dom::DocumentTree;

pub struct HtmlParser;

impl HtmlParser {
    /// Parses an HTML input string according to the WHATWG HTML standard.
    pub fn parse(input: &str) -> DocumentTree {
        let mut tokenizer = Tokenizer::new(input);
        let mut builder = TreeBuilder::new();

        loop {
            let token = tokenizer.next_token();
            let is_eof = token == Token::EndOfFile;
            builder.process_token(token, &mut tokenizer);
            if is_eof {
                break;
            }
        }

        builder.tree
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_complete_document() {
        let html = r#"<!DOCTYPE html>
<html>
<head>
  <title>Tulpar Web</title>
</head>
<body>
  <div id="content" class="box">
    <h1>Welcome</h1>
    <p>This is Tulpar Engine.</p>
  </div>
</body>
</html>"#;

        let tree = HtmlParser::parse(html);
        let debug = tree.to_debug_string(tree.document_id(), 0);

        assert!(debug.contains("<!DOCTYPE html>"));
        assert!(debug.contains("<html>"));
        assert!(debug.contains("<head>"));
        assert!(debug.contains("<title>"));
        assert!(debug.contains("\"Tulpar Web\""));
        assert!(debug.contains("<body>"));
        assert!(debug.contains("<div"));
        assert!(debug.contains("<h1>"));
        assert!(debug.contains("\"Welcome\""));
        assert!(debug.contains("<p>"));
        assert!(debug.contains("\"This is Tulpar Engine.\""));
    }

    #[test]
    fn test_implicit_tags_and_error_recovery() {
        // Missing doctype, html, head, body tags - standard specifies they must be synthesized!
        let html = "<p>First paragraph<p>Second paragraph";
        let tree = HtmlParser::parse(html);
        let debug = tree.to_debug_string(tree.document_id(), 0);

        // html and body must be synthesized
        assert!(debug.contains("<html>"));
        assert!(debug.contains("<body>"));
        assert!(debug.contains("<p>"));
        assert!(debug.contains("\"First paragraph\""));
        assert!(debug.contains("\"Second paragraph\""));
    }

    #[test]
    fn test_table_parsing_and_foster_parenting() {
        let html = "<table>hello<tr><td>Cell 1</td></tr></table>";
        let tree = HtmlParser::parse(html);
        let debug = tree.to_debug_string(tree.document_id(), 0);

        assert!(debug.contains("<table>"));
        assert!(debug.contains("<tbody>"));
        assert!(debug.contains("<tr>"));
        assert!(debug.contains("<td>"));
        assert!(debug.contains("\"Cell 1\""));
        // "hello" text was foster-parented outside the table!
        assert!(debug.contains("\"hello\""));
    }
}
