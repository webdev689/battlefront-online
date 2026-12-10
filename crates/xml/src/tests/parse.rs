use crate::{Node, PrioritySets, file_list, parse};

fn root(source: &[u8]) -> Node {
    parse(source)
}

#[test]
fn reads_elements_their_attributes_and_text() {
    let tree =
        root(b"<?xml version=\"1.0\"?><Units><Unit Name=\"X-Wing\" Kind='fighter'><Speed> 4.5 </Speed></Unit></Units>");
    let units = &tree.children[0];
    let unit = units.child("UNIT").unwrap();
    assert_eq!((unit.tag.as_str(), unit.attr("Name"), unit.attr("Kind")), ("Unit", Some("X-Wing"), Some("fighter")));
    assert_eq!(unit.attr("name"), None);
    assert_eq!(unit.val("speed"), Some("4.5"));
    assert_eq!(unit.num("Speed"), Some(4.5));
    assert_eq!(unit.num("Missing"), None);
}

#[test]
fn drops_comments_declarations_and_cdata_and_keeps_entities_as_written() {
    let tree = root(b"<a>one<!-- <b/> -->two<![CDATA[<c/>]]>three &amp; four<?pi x?></a>");
    let element = &tree.children[0];
    assert!(element.children.is_empty());
    assert_eq!(element.text, "onetwothree &amp; four");
}

#[test]
fn text_around_children_is_the_parent_s() {
    let tree = root(b"<a> x <b>in</b> y </a>");
    assert_eq!(tree.children[0].text, " x  y ");
    assert_eq!(tree.children[0].children[0].text, "in");
}

#[test]
fn an_end_tag_closes_the_nearest_open_element_of_its_name() {
    let tree = root(b"<a><b><c>x</A><d/>");
    let (first, second) = (&tree.children[0], &tree.children[1]);
    assert_eq!((first.tag.as_str(), second.tag.as_str()), ("a", "d"));
    assert_eq!(first.children[0].children[0].text, "x");
}

#[test]
fn a_stray_end_tag_closes_an_element_holding_no_others() {
    let tree = root(b"<a><b>text</x>more</a>");
    assert_eq!(tree.children[0].text, "more");
    let tree = root(b"<a><b/></x>tail</a>");
    assert_eq!(tree.children[0].text, "tail");
    assert_eq!(tree.children.len(), 1);
}

#[test]
fn elements_left_open_end_with_the_file_and_text_after_the_last_tag_is_dropped() {
    let tree = root(b"<a>one<b>two");
    assert_eq!(tree.children[0].text, "one");
    assert_eq!(tree.children[0].children[0].text, "");
}

#[test]
fn reads_attributes_as_the_reference_does() {
    let tree = root(b"<a title=\"x>y\" b=1 c = '2' c=\"3\" d=\"un\"/>");
    let attrs: Vec<(&str, &str)> =
        tree.children[0].attrs.iter().map(|(name, value)| (name.as_str(), value.as_str())).collect();
    assert_eq!(attrs, [("title", "x>y"), ("c", "3"), ("d", "un")]);
    assert!(tree.children[0].children.is_empty());
}

#[test]
fn a_less_than_sign_that_starts_no_tag_is_text() {
    let tree = root(b"<a>1 < 2 <!-- open <b>x</b></a>");
    let element = &tree.children[0];
    assert_eq!(element.text, "1 < 2 <!-- open ");
    assert_eq!(element.children[0].text, "x");
}

#[test]
fn a_tag_whose_name_holds_a_quote_is_read_with_a_shorter_name_when_only_that_closes() {
    let tree = root(b"<a\"b c=\"d>text");
    assert_eq!(tree.children[0].tag, "a");
    assert!(tree.children[0].attrs.is_empty());
    let tree = root(b"<a\"b c>");
    assert_eq!(tree.children[0].tag, "a\"b");
}

#[test]
fn reads_windows_1252_text_and_its_no_break_space() {
    let mut tree = root(b"<a>\xa0Mon Mothma\x92s\xa0</a>");
    assert_eq!(tree.child("a").map(|node| node.text.as_str()), Some("\u{a0}Mon Mothma\u{2019}s\u{a0}"));
    let mut wrapper = Node::default();
    wrapper.children = core::mem::take(&mut tree.children);
    assert_eq!(wrapper.val("A"), Some("Mon Mothma\u{2019}s"));
}

/// 200,000 elements open one in another, then what is given: deeper than a thread's stack goes a level at a time.
fn deep(inner: &str) -> Vec<u8> {
    format!("{}{inner}", "<a>".repeat(200_000)).into_bytes()
}

#[test]
fn a_file_nested_deeper_than_the_stack_goes_is_read_walked_and_dropped() {
    let read = |path: &str| match path.rsplit('/').next() {
        Some("Lists.xml" | "TargetingPrioritySetFiles.xml") => Some(deep("<File>Deep.xml</File>")),
        Some("Deep.xml") => Some(deep(r#"<Priority_Set Name="Deep"></Priority_Set>"#)),
        _ => None,
    };
    assert_eq!(file_list(&read, "Lists.xml"), ["Deep.xml"]);
    assert!(PrioritySets::load(&read).named("deep").is_some());
}
