//! Shared test fixtures: tiny class files and JAR builders.

#![allow(clippy::unwrap_used)]

use std::io::{Cursor, Write};

use zip::ZipWriter;
use zip::write::SimpleFileOptions;

/// Minimal valid class file: one `Utf8` and one `Class` entry named `A`.
pub(super) const VALID_CLASS: &[u8] = &[
    0xca, 0xfe, 0xba, 0xbe, // magic
    0x00, 0x00, // minor version
    0x00, 0x34, // major version (Java 8)
    0x00, 0x03, // constant pool count
    0x01, 0x00, 0x01, b'A', // Utf8 "A"
    0x07, 0x00, 0x01, // Class #1
    0x00, 0x21, // access flags: public | super
    0x00, 0x02, // this class
    0x00, 0x00, // super class
    0x00, 0x00, // interfaces
    0x00, 0x00, // fields
    0x00, 0x00, // methods
    0x00, 0x00, // attributes
];

pub(super) const BROKEN_CLASS: &[u8] = b"not a class file";

pub(super) fn jar(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));

    for (name, contents) in entries {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(contents).unwrap();
    }

    zip.finish().unwrap().into_inner()
}

pub(super) fn mixed_jar() -> Vec<u8> {
    jar(&[
        ("com/example/Valid.class", VALID_CLASS),
        ("com/example/Broken.class", BROKEN_CLASS),
    ])
}

/// A `Long` occupies two constant-pool slots, so the entry after it is #3.
pub(super) fn class_with_two_slot_constant() -> Vec<u8> {
    vec![
        0xca, 0xfe, 0xba, 0xbe, // magic
        0x00, 0x00, // minor version
        0x00, 0x34, // major version (Java 8)
        0x00, 0x05, // constant pool count
        0x05, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, // Long #1
        0x01, 0x00, 0x01, b'A', // Utf8 "A" #3
        0x07, 0x00, 0x03, // Class #4
        0x00, 0x31, // access flags: public | final | super
        0x00, 0x04, // this class
        0x00, 0x00, // super class
        0x00, 0x00, // interfaces
        0x00, 0x00, // fields
        0x00, 0x00, // methods
        0x00, 0x00, // attributes
    ]
}

/// Every constant-pool tag that carries a fixed-size payload.
pub(super) fn class_with_numeric_constants() -> Vec<u8> {
    vec![
        0xca, 0xfe, 0xba, 0xbe, // magic
        0x00, 0x00, // minor version
        0x00, 0x34, // major version (Java 8)
        0x00, 0x07, // constant pool count
        0x01, 0x00, 0x01, b'A', // Utf8 "A" #1
        0x03, 0x00, 0x00, 0x00, 0x2a, // Integer #2
        0x04, 0x3f, 0x80, 0x00, 0x00, // Float #3
        0x06, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x2a, // Double #4
        0x07, 0x00, 0x01, // Class #6
        0x00, 0x21, // access flags: public | super
        0x00, 0x06, // this class
        0x00, 0x00, // super class
        0x00, 0x00, // interfaces
        0x00, 0x00, // fields
        0x00, 0x00, // methods
        0x00, 0x00, // attributes
    ]
}

/// A method whose attribute body has to be skipped by its declared length.
pub(super) fn class_with_method_attribute() -> Vec<u8> {
    vec![
        0xca, 0xfe, 0xba, 0xbe, // magic
        0x00, 0x00, // minor version
        0x00, 0x34, // major version (Java 8)
        0x00, 0x06, // constant pool count
        0x01, 0x00, 0x01, b'A', // Utf8 "A" #1
        0x07, 0x00, 0x01, // Class #2
        0x01, 0x00, 0x01, b'm', // Utf8 "m" #3
        0x01, 0x00, 0x03, b'(', b')', b'V', // Utf8 "()V" #4
        0x01, 0x00, 0x04, b'C', b'o', b'd', b'e', // Utf8 "Code" #5
        0x00, 0x21, // access flags: public | super
        0x00, 0x02, // this class
        0x00, 0x00, // super class
        0x00, 0x00, // interfaces
        0x00, 0x00, // fields
        0x00, 0x01, // methods
        0x00, 0x01, // method access flags: public
        0x00, 0x03, // name index
        0x00, 0x04, // descriptor index
        0x00, 0x01, // attribute count
        0x00, 0x05, // "Code"
        0x00, 0x00, 0x00, 0x02, // body length
        0x00, 0x00, // body
        0x00, 0x00, // class attributes
    ]
}

/// A class with one `Methodref` to `a/B.c:()V`.
pub(super) fn class_with_methodref() -> Vec<u8> {
    vec![
        0xca, 0xfe, 0xba, 0xbe, // magic
        0x00, 0x00, // minor version
        0x00, 0x34, // major version (Java 8)
        0x00, 0x09, // constant pool count
        0x01, 0x00, 0x03, b'a', b'/', b'B', // Utf8 "a/B" #1
        0x07, 0x00, 0x01, // Class #2
        0x01, 0x00, 0x10, b'j', b'a', b'v', b'a', b'/', b'l', b'a', b'n', b'g', b'/', b'O', b'b',
        b'j', b'e', b'c', b't', // Utf8 "java/lang/Object" #3
        0x07, 0x00, 0x03, // Class #4
        0x01, 0x00, 0x01, b'c', // Utf8 "c" #5
        0x01, 0x00, 0x03, b'(', b')', b'V', // Utf8 "()V" #6
        0x0c, 0x00, 0x05, 0x00, 0x06, // NameAndType #7
        0x0a, 0x00, 0x02, 0x00, 0x07, // Methodref #8
        0x00, 0x21, // access flags: public | super
        0x00, 0x02, // this class
        0x00, 0x04, // super class
        0x00, 0x00, // interfaces
        0x00, 0x00, // fields
        0x00, 0x00, // methods
        0x00, 0x00, // attributes
    ]
}
