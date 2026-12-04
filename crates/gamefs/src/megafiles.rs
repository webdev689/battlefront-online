//! MegaFiles.xml: the archives a part of the game (or a mod) mounts, in the order it mounts them. Read as the
//! reference reads it: each `<File>` element whose text holds no `<`, trimmed, its backslashes turned to slashes.

pub fn listed(xml: &[u8]) -> Vec<String> {
    let text: String = xml.iter().map(|&byte| char::from(byte)).collect();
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
        let name = name.trim();
        if !name.is_empty() {
            archives.push(name.replace('\\', "/"));
        }
        rest = &inside[end + "</File>".len()..];
    }
    archives
}
