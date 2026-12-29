//! Replacements in a text, collected first and applied together.

use std::ops::Range;

use crate::json::{quoted, Node};

#[derive(Default)]
pub(crate) struct Edits(Vec<(Range<usize>, String)>);

impl Edits {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn replace(&mut self, span: Range<usize>, text: String) {
        self.0.push((span, text));
    }

    /// Write `value` under `key` of an object: in place of the value there, or
    /// after the last entry.
    pub fn set(&mut self, text: &str, object: &Node, key: &str, value: String) {
        if let Some(node) = object.get(key) {
            return self.replace(node.span.clone(), value);
        }
        let entry = format!("{}:{value}", quoted(key));
        match object.entries().last() {
            Some((_, last)) => {
                let entry = format!(",{}{entry}", space_inside(text, object));
                self.replace(last.span.end..last.span.end, entry);
            }
            None => self.replace(object.span.clone(), format!("{{{entry}}}")),
        }
    }

    pub fn apply(self, text: &str) -> String {
        self.apply_within(text, 0..text.len())
    }

    /// The part of `text` in `span`, which holds all the edits, after them.
    pub fn apply_within(mut self, text: &str, span: Range<usize>) -> String {
        // Insertions at one place keep their order, the sort is stable:
        self.0.sort_by_key(|(span, _)| span.start);
        let mut out = String::with_capacity(span.len());
        let mut at = span.start;
        for (replaced, new) in self.0 {
            out.push_str(&text[at..replaced.start]);
            out.push_str(&new);
            at = replaced.end;
        }
        out.push_str(&text[at..span.end]);
        out
    }
}

/// The white space before each entry of an object or array, which says how
/// deep the file indents it. Nothing where the file has no line breaks.
pub(crate) fn space_inside<'a>(text: &'a str, node: &Node) -> &'a str {
    let inside = &text[node.span.start + 1..node.span.end];
    &inside[..inside.len() - inside.trim_start().len()]
}

/// The white space one level deeper.
pub(crate) fn deeper(space: &str) -> String {
    if space.contains('\n') { format!("{space}  ") } else { String::new() }
}

/// An object or array of written entries, each behind `space`; the closing
/// bracket stands behind `outer`.
pub(crate) fn block(brackets: [char; 2], entries: &[String], outer: &str, space: &str) -> String {
    let entries: Vec<String> = entries.iter().map(|entry| format!("{space}{entry}")).collect();
    format!("{}{}{outer}{}", brackets[0], entries.join(","), brackets[1])
}
