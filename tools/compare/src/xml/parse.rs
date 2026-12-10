//! `parseXML` (`reference/xml/parse.mjs`): each file's bytes read as a tree, and each element's tag, attributes in
//! order, text and children compared, a level at a time.

use serde_json::Value;

use crate::cases::{Tally, list};

/// The attributes as the reference's object lists them: names that are array indexes first, from the lowest, then
/// the rest in written order, with `__proto__` gone (setting it to text changes nothing). No lookup by name can tell
/// these orders apart, and the port keeps them as written.
fn in_object_order(attrs: &[(String, String)]) -> Vec<&(String, String)> {
    let index = |name: &str| {
        let canonical = name == "0" || (!name.starts_with('0') && name.bytes().all(|byte| byte.is_ascii_digit()));
        name.parse::<u32>().ok().filter(|&value| canonical && value != u32::MAX)
    };
    let mut indexed: Vec<_> = attrs.iter().filter_map(|pair| index(&pair.0).map(|value| (value, pair))).collect();
    indexed.sort_by_key(|&(value, _)| value);
    let rest = attrs.iter().filter(|(name, _)| index(name).is_none() && name != "__proto__");
    indexed.into_iter().map(|(_, pair)| pair).chain(rest).collect()
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_else(|| panic!("not text: {value}"))
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let bytes: Vec<u8> = text(&case["bytes"])
            .chars()
            .map(|character| u8::try_from(u32::from(character)).unwrap_or_else(|_| panic!("case {index}: not a byte")))
            .collect();
        let tree = xml::parse(&bytes);
        let mut pending = vec![(&tree, &case["tree"])];
        while let Some((port, reference)) = pending.pop() {
            tally.text(index, "tag", &port.tag, text(&reference["tag"]));
            let attrs = list(&reference["attrs"]);
            let ordered = in_object_order(&port.attrs);
            tally.number(index, "attributes", ordered.len() as f64, attrs.len() as f64);
            for ((name, value), pair) in ordered.into_iter().zip(attrs) {
                tally.text(index, "attribute name", name, text(&pair[0]));
                tally.text(index, "attribute value", value, text(&pair[1]));
            }
            tally.text(index, "text", &port.text, text(&reference["text"]));
            let children = list(&reference["children"]);
            tally.number(index, "children", port.children.len() as f64, children.len() as f64);
            pending.extend(port.children.iter().zip(children));
        }
    }
}
