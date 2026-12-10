//! An element of the game's XML (the reference's `XNode`): its tag, attributes, child elements and text.

use js::{finite, parse_float, trim};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Node {
    pub tag: String,
    /// In the order first written; a repeated name keeps its first place and its last value.
    pub attrs: Vec<(String, String)>,
    pub children: Vec<Node>,
    /// All the text directly inside the element, around its children, as written.
    pub text: String,
}

/// Dropped a level at a time, as a file can nest elements deeper than the stack would go dropping them one in another.
impl Drop for Node {
    fn drop(&mut self) {
        let mut pending = core::mem::take(&mut self.children);
        while let Some(mut node) = pending.pop() {
            pending.append(&mut node.children);
        }
    }
}

impl Node {
    pub(crate) fn new(tag: String, attrs: Vec<(String, String)>) -> Self {
        Self { tag, attrs, children: Vec::new(), text: String::new() }
    }

    /// An attribute, by its name as written (`Name` is not `name`).
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|(named, _)| named == name).map(|(_, value)| value.as_str())
    }

    /// The first child of a tag, whatever its letter case.
    pub fn child(&self, tag: &str) -> Option<&Node> {
        self.all(tag).next()
    }

    /// Every child of a tag, whatever its letter case.
    pub fn all(&self, tag: &str) -> impl Iterator<Item = &Node> {
        let tag = tag.to_lowercase();
        self.children.iter().filter(move |child| child.tag.to_lowercase() == tag)
    }

    /// The trimmed text of the first child of a tag.
    pub fn val(&self, tag: &str) -> Option<&str> {
        self.child(tag).map(|child| trim(&child.text))
    }

    /// The number the first child of a tag starts with, when it is a finite one.
    pub fn num(&self, tag: &str) -> Option<f64> {
        finite(parse_float(self.val(tag).unwrap_or("")))
    }
}
