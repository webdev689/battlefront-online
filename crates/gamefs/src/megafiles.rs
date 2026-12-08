//! MegaFiles.xml: the archives a part of the game (or a mod) mounts, in the order it mounts them. Read as the
//! browser's reference reads it (`scanRoot` in `mods.js`): its text decoded as UTF-8, then each match of
//! `<File>\s*([^<]+?)\s*<\/File>`, its backslashes turned to slashes.

/// The archives a list names, in order.
pub fn listed(xml: &[u8]) -> Vec<String> {
    let text = js::utf8(xml);
    let mut archives = Vec::new();
    let mut rest = text.as_str();
    while let Some(start) = rest.find("<File>") {
        let inside = &rest[start + "<File>".len()..];
        let Some(end) = inside.find("</File>") else { break };
        let name = &inside[..end];
        if name.contains('<') {
            // Not this one: the next `<File>` may start inside it.
            rest = inside;
            continue;
        }
        // The match takes at least one character: of white space alone, the last.
        let trimmed = js::trim(name);
        let name =
            if trimmed.is_empty() { &name[name.char_indices().last().map_or(0, |(at, _)| at)..] } else { trimmed };
        if !name.is_empty() {
            archives.push(name.replace('\\', "/"));
        }
        rest = &inside[end + "</File>".len()..];
    }
    archives
}
