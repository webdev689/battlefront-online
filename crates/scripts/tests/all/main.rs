//! The script API's tables, against values the reference gives; the engine hash's cases are those of the reference's
//! `test-engine-hash.mjs`.

#![cfg(test)]

use scripts::{EngineHash, StoryFlags, crc32, story_parameter};

#[test]
fn crc32_is_zlib_s() {
    assert_eq!(crc32("ABC"), 0xa383_0348);
    assert_eq!(crc32(""), 0);
}

fn events() -> (EngineHash<String>, Vec<u32>) {
    let mut hash = EngineHash::new();
    let mut sizes = Vec::new();
    for index in 0..70 {
        let name = format!("EVENT_{index}");
        hash.add(name.clone(), crc32(&name));
        sizes.push(hash.buckets());
    }
    (hash, sizes)
}

#[test]
fn the_table_grows_eightfold_then_to_fit() {
    let (mut hash, sizes) = events();
    assert_eq!([sizes[7], sizes[8], sizes[64]], [8, 64, 512]);
    assert!(!hash.add("EVENT_3".to_owned(), 0), "a duplicate keeps its place");
}

#[test]
fn each_bucket_is_one_run_in_ascending_crc() {
    let (hash, _) = events();
    let order = hash.order();
    let mut seen = Vec::new();
    for (index, id) in order.iter().enumerate() {
        let (bucket, crc) = hash.place_of(id).unwrap();
        let previous = index.checked_sub(1).map(|before| hash.place_of(&order[before]).unwrap());
        match previous {
            Some((before, before_crc)) if before == bucket => assert!(before_crc < crc),
            _ => {
                assert!(!seen.contains(&bucket));
                seen.push(bucket);
            }
        }
    }
}

#[test]
fn the_order_added_again_to_a_table_of_its_size_is_kept_and_a_deleted_id_leaves() {
    let (mut hash, _) = events();
    let order = hash.order();
    let mut again = EngineHash::new();
    again.set_buckets(hash.buckets());
    for name in &order {
        again.add(name.clone(), crc32(name));
    }
    assert_eq!(again.order(), order);
    assert!(hash.delete(&"EVENT_10".to_owned()));
    assert!(!hash.order().contains(&"EVENT_10".to_owned()) && !hash.contains(&"EVENT_10".to_owned()));
    assert!(!hash.delete(&"EVENT_10".to_owned()));
}

#[test]
fn flags_are_kept_by_their_names_in_capitals_set_ones_by_31_bytes() {
    let mut flags = StoryFlags::default();
    flags.set("Rebel_Spies", "3");
    flags.set("rebel_spies", " 7x");
    flags.set(&"A".repeat(32), "5");
    flags.set("straße", "2.9");
    assert_eq!(flags.snapshot(), [(1_748_364_338, 7), (1_502_423_053, 5), (2_163_207_719, 2)]);
    assert_eq!([flags.get("REBEL_SPIES"), flags.get(&"A".repeat(32)), flags.get("STRASSE")], [Some(7), None, Some(2)]);
}

#[test]
fn an_increment_wraps_at_32_bits_and_needs_a_flag_set() {
    let mut flags = StoryFlags::default();
    flags.set("Rebel_Spies", "7");
    flags.set("straße", "2");
    assert!(flags.increment("Rebel_Spies", "2147483647"));
    assert_eq!(flags.get("Rebel_Spies"), Some(-2_147_483_642));
    assert!(!flags.increment("none", "1"));
    assert!(flags.increment("straße", "x"));
    assert_eq!(flags.get("straße"), Some(2));
}

#[test]
fn restored_flags_keep_the_first_place_and_the_last_value() {
    assert_eq!(StoryFlags::restore(&[(1, 2), (3, 4), (1, 5)]).snapshot(), [(1, 5), (3, 4)]);
}

#[test]
fn story_parameters_are_found_by_name() {
    assert_eq!(story_parameter("FLASH_WEATHER"), Some(12));
    assert_eq!(story_parameter("CORRUPTION_NONE"), Some(-1));
    assert_eq!(story_parameter("flash_weather"), None);
}
