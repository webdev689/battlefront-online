use std::sync::Arc;

use super::{abc, abx, function, returns};
use crate::dump::{LUA_5_0, Layout, write_chunk_as};
use crate::{ChunkError, Constant, Local, MAX_DEPTH, Opcode, Proto, read_chunk, write_chunk};

/// A chunk's function holding a function of its own, every kind of constant 5.0 writes, and what messages read.
fn sample() -> Proto {
    let mut inner = function(vec![abc(Opcode::GetUpvalue, 0, 0, 0), abc(Opcode::Return, 0, 2, 0)]);
    (inner.upvalue_count, inner.parameter_count, inner.is_vararg, inner.line_defined) = (1, 1, true, 3);
    inner.upvalue_names = vec![(*b"count").into()];
    inner.lines = vec![4, 5];
    let mut outer = function(vec![abx(Opcode::Closure, 0, 0), abc(Opcode::Move, 0, 1, 0), returns()]);
    outer.source = Some(Arc::from(&b"@Data/Scripts/Story.lua"[..]));
    outer.constants = vec![Constant::Nil, Constant::Number(-2.5), Constant::String((*b"Find_Player").into())];
    outer.locals = vec![Local { name: (*b"count").into(), start: 0, end: 2 }];
    outer.functions = vec![inner.into()];
    outer
}

#[test]
fn a_chunk_is_read_whole_and_its_functions_take_its_name() {
    let outer = sample();
    let read = read_chunk(&write_chunk(&outer)).unwrap();
    assert_eq!(read.functions[0].source, outer.source);
    let mut expected = outer;
    Arc::make_mut(&mut expected.functions[0]).source.clone_from(&expected.source);
    assert_eq!(read, expected);
}

#[test]
fn the_variants_the_reference_reads_are_read() {
    let mut outer = sample();
    outer.constants.push(Constant::Boolean(true));
    for layout in [
        Layout { version: 0x51, ..LUA_5_0 },
        Layout { letter: b'p', ..LUA_5_0 },
        Layout { big_endian: true, ..LUA_5_0 },
        Layout { number_size: 4, ..LUA_5_0 },
    ] {
        let read = read_chunk(&write_chunk_as(&outer, layout)).unwrap();
        assert_eq!(read.constants, outer.constants);
        assert_eq!((&read.code, &read.functions[0].code), (&outer.code, &outer.functions[0].code));
    }
    // A number of 4 bytes is a float, made a double.
    let mut fraction = function(vec![returns()]);
    fraction.constants = vec![Constant::Number(0.1)];
    let read = read_chunk(&write_chunk_as(&fraction, Layout { number_size: 4, ..LUA_5_0 })).unwrap();
    assert_eq!(read.constants, [Constant::Number(f64::from(0.1_f32))]);
}

#[test]
fn bytes_after_the_chunk_are_left_unread_as_5_0_leaves_them() {
    let mut bytes = write_chunk(&sample());
    bytes.extend(b"junk");
    assert!(read_chunk(&bytes).is_ok());
}

#[test]
fn a_damaged_header_is_refused_in_5_0s_words() {
    let bytes = write_chunk(&sample());
    let damaged = |at: usize, byte: u8| {
        let mut bytes = bytes.clone();
        bytes[at] = byte;
        read_chunk(&bytes).unwrap_err()
    };
    assert_eq!(damaged(1, b'X'), ChunkError::BadSignature);
    assert_eq!(damaged(3, b'b'), ChunkError::BadSignature);
    assert_eq!(damaged(4, 0x52).describe("Story"), "Story too new: read version 5.2; expected at most 5.1");
    assert_eq!(damaged(4, 0x40).describe("Story"), "Story too old: read version 4.0; expected at least 5.0");
    assert_eq!(damaged(7, 8).to_string(), "virtual machine mismatch in binary string: size of size_t is 4 but read 8");
    assert_eq!(damaged(13, 16), ChunkError::SizeMismatch { what: "number", expected: 8, read: 16 });
    assert_eq!(damaged(20, 0x40), ChunkError::UnknownNumberFormat);
}

#[test]
fn a_chunk_cut_short_anywhere_is_refused() {
    let bytes = write_chunk(&sample());
    for end in 0..bytes.len() {
        assert_eq!(read_chunk(&bytes[..end]), Err(ChunkError::UnexpectedEnd), "cut at {end}");
    }
}

#[test]
fn damaged_counts_and_constants_are_refused() {
    let mut proto = function(vec![returns()]);
    proto.constants = vec![Constant::Nil];
    let bytes = write_chunk(&proto);
    // The function's line, after the header and its empty name; its constant's kind, after its flags and counts.
    let line_at = 22 + 4;
    let kind_at = line_at + 4 + 4 + 4 * 3 + 4;
    let mut negative = bytes.clone();
    negative[line_at + 3] = 0x80;
    assert_eq!(read_chunk(&negative), Err(ChunkError::BadInteger));
    let mut kind = bytes;
    kind[kind_at] = 9;
    assert_eq!(read_chunk(&kind).unwrap_err().describe("x"), "bad constant type (9) in x");
    let mut names = function(vec![returns()]);
    names.upvalue_names = vec![(*b"a").into()];
    assert_eq!(read_chunk(&write_chunk(&names)), Err(ChunkError::BadUpvalueNames { read: 1, expected: 0 }));
}

#[test]
fn functions_nest_200_deep_at_most() {
    let nested = |depth: usize| {
        let mut deepest = function(vec![returns()]);
        for _ in 1..depth {
            let mut outer = function(vec![returns()]);
            outer.functions = vec![deepest.into()];
            deepest = outer;
        }
        read_chunk(&write_chunk(&deepest))
    };
    assert!(nested(MAX_DEPTH).is_ok());
    assert_eq!(nested(MAX_DEPTH + 1), Err(ChunkError::TooDeep));
}
