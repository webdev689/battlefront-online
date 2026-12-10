//! The campaigns and trade routes (`galaxy.js`'s `loadCampaignData` and `readNamed`), read apart from the object
//! database: each named element of the files CampaignFiles.xml and TradeRouteFiles.xml list, and of
//! TradeRouteLines.xml, its values and blocks by tag, with no variants.

use js::trim;

use crate::database::{FOLDER, file_list};
use crate::object::{Record, Table};
use crate::parse::parse;

/// The campaigns, trade routes and the lines routes are drawn with, each by name in capitals.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CampaignData {
    pub campaigns: Table,
    pub routes: Table,
    pub lines: Table,
}

impl CampaignData {
    /// Reads the files through `read`, as [`crate::Database::load`] does; a file missing or empty is passed over.
    pub fn load(read: &dyn Fn(&str) -> Option<Vec<u8>>) -> Self {
        Self {
            campaigns: read_named(read, &file_list(read, "CampaignFiles.xml")),
            routes: read_named(read, &file_list(read, "TradeRouteFiles.xml")),
            lines: read_named(read, &["TradeRouteLines.xml".to_owned()]),
        }
    }
}

/// Each element with a `Name`, inside each top-level element of each file: a child holding elements is a block of its
/// tag, any other a value of it, trimmed. A later element of a name takes an earlier's place.
fn read_named(read: &dyn Fn(&str) -> Option<Vec<u8>>, files: &[String]) -> Table {
    let mut table = Table::default();
    for file in files {
        let Some(bytes) = read(&format!("{FOLDER}{file}")).filter(|bytes| !bytes.is_empty()) else { continue };
        let root = parse(&bytes);
        for group in &root.children {
            for node in &group.children {
                let Some(name) = node.attr("Name").filter(|name| !name.is_empty()) else { continue };
                let mut record = Record::named(node.tag.clone(), name.to_owned());
                for child in &node.children {
                    let key = child.tag.to_lowercase();
                    if child.children.is_empty() {
                        record.push(key, trim(&child.text).to_owned());
                    } else {
                        record.push_block(key, child.clone());
                    }
                }
                table.insert(record);
            }
        }
    }
    table
}
