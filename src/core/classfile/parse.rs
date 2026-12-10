//! Minimal class-file parsers: header-only and full `java-class-rs` parse.

use std::result::Result as StdResult;

use java_class_rs::{ClassAccessFlags, ClassFile, parse_classfile};

/// The class header fields the `classes` listing reports.
pub(super) struct ClassHeader {
    pub(super) major_version: u16,
    pub(super) minor_version: u16,
    pub(super) access_flags: ClassAccessFlags,
}

/// Cursor over raw class bytes that fails instead of panicking on short input.
struct ClassReader<'a> {
    bytes: &'a [u8],
    offset: usize,
}

impl<'a> ClassReader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, offset: 0 }
    }

    fn take(&mut self, length: usize) -> StdResult<&'a [u8], String> {
        let end = self
            .offset
            .checked_add(length)
            .ok_or_else(truncated_class)?;
        let slice = self
            .bytes
            .get(self.offset..end)
            .ok_or_else(truncated_class)?;
        self.offset = end;

        Ok(slice)
    }

    fn u8(&mut self) -> StdResult<u8, String> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> StdResult<u16, String> {
        let bytes = self.take(2)?;

        Ok(u16::from_be_bytes([bytes[0], bytes[1]]))
    }

    fn u32(&mut self) -> StdResult<u32, String> {
        let bytes = self.take(4)?;

        Ok(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }
}

fn truncated_class() -> String {
    String::from("class file is truncated")
}

/// Skip a field or method: access flags, name and descriptor indexes, then its
/// attribute table.
fn skip_member(reader: &mut ClassReader<'_>) -> StdResult<(), String> {
    reader.take(6)?;

    skip_attributes(reader)
}

/// Skip an attribute table without decoding any attribute body.
fn skip_attributes(reader: &mut ClassReader<'_>) -> StdResult<(), String> {
    let count = reader.u16()?;

    for _ in 0..count {
        // Attribute name index, then a 4-byte body length the parser skips.
        reader.take(2)?;
        let length =
            usize::try_from(reader.u32()?).map_err(|_| String::from("attribute is too large"))?;
        reader.take(length)?;
    }

    Ok(())
}

/// Parse only the class header: versions and access flags.
///
/// The constant pool, members and attributes are walked for length only. That
/// validates the same structure `parse_classfile` does without decoding names
/// or copying attribute bodies, which is most of the cost of a full parse.
pub(super) fn parse_class_header(bytes: &[u8]) -> StdResult<ClassHeader, String> {
    let mut reader = ClassReader::new(bytes);

    if reader.take(4)? != [0xca, 0xfe, 0xba, 0xbe] {
        return Err(String::from("missing 0xCAFEBABE magic number"));
    }

    let minor_version = reader.u16()?;
    let major_version = reader.u16()?;

    // Long and Double occupy two constant-pool slots.
    let pool_count = u32::from(reader.u16()?);
    let mut index = 1u32;
    while index < pool_count {
        let slots = match reader.u8()? {
            1 => {
                let length = usize::from(reader.u16()?);
                reader.take(length)?;
                1
            }
            5 | 6 => {
                reader.take(8)?;
                2
            }
            7 | 8 | 16 | 19 | 20 => {
                reader.take(2)?;
                1
            }
            3 | 4 | 9 | 10 | 11 | 12 | 17 | 18 => {
                reader.take(4)?;
                1
            }
            15 => {
                reader.take(3)?;
                1
            }
            other => return Err(format!("unknown constant pool tag {other}")),
        };
        index += slots;
    }

    let access_flags = ClassAccessFlags::from_bits_truncate(reader.u16()?);

    // this_class and super_class.
    reader.take(4)?;

    let interfaces = reader.u16()?;
    reader.take(usize::from(interfaces) * 2)?;

    let fields = reader.u16()?;
    for _ in 0..fields {
        skip_member(&mut reader)?;
    }

    let methods = reader.u16()?;
    for _ in 0..methods {
        skip_member(&mut reader)?;
    }

    skip_attributes(&mut reader)?;

    Ok(ClassHeader {
        major_version,
        minor_version,
        access_flags,
    })
}

pub(super) fn parse_full_class(bytes: &[u8]) -> StdResult<ClassFile, String> {
    parse_classfile(bytes)
        .map(|(_, class_file)| class_file)
        .map_err(|error| error.to_string())
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used)]
mod tests {
    use java_class_rs::parse_classfile;

    use crate::core::classfile::fixtures::{
        VALID_CLASS, class_with_every_constant_tag, class_with_method_attribute,
        class_with_numeric_constants, class_with_two_slot_constant,
    };

    use super::parse_class_header;

    #[test]
    fn header_parse_matches_the_full_parser() {
        let two_slot = class_with_two_slot_constant();
        let numeric = class_with_numeric_constants();
        let attributed = class_with_method_attribute();
        let every_tag = class_with_every_constant_tag();

        for bytes in [
            VALID_CLASS,
            two_slot.as_slice(),
            numeric.as_slice(),
            attributed.as_slice(),
            every_tag.as_slice(),
        ] {
            let (_, full) = parse_classfile(bytes).unwrap();
            let header = parse_class_header(bytes).unwrap();

            assert_eq!(header.major_version, full.major_version);
            assert_eq!(header.minor_version, full.minor_version);
            assert_eq!(header.access_flags, full.access_flags);
        }
    }

    /// The header parser skips attribute bodies by length, so it must never
    /// accept less than the full parser or disagree on a mutated class.
    fn assert_parsers_agree(bytes: &[u8]) {
        let Ok((_, full)) = parse_classfile(bytes) else {
            return;
        };

        let header = parse_class_header(bytes)
            .expect("the full parser accepted a class the header parser rejects");

        assert_eq!(header.major_version, full.major_version);
        assert_eq!(header.minor_version, full.minor_version);
        assert_eq!(header.access_flags, full.access_flags);
    }

    #[test]
    fn header_parse_agrees_on_every_truncation() {
        let every_tag = class_with_every_constant_tag();
        let attributed = class_with_method_attribute();

        for bytes in [VALID_CLASS, every_tag.as_slice(), attributed.as_slice()] {
            for end in 0..=bytes.len() {
                assert_parsers_agree(&bytes[..end]);
            }
        }
    }

    #[test]
    fn header_parse_agrees_on_every_single_byte_mutation() {
        let every_tag = class_with_every_constant_tag();
        let attributed = class_with_method_attribute();

        for bytes in [VALID_CLASS, every_tag.as_slice(), attributed.as_slice()] {
            for index in 0..bytes.len() {
                let mut mutated = bytes.to_vec();
                mutated[index] ^= 0xFF;

                assert_parsers_agree(&mutated);
            }
        }
    }

    #[test]
    fn header_parse_rejects_truncated_and_unknown_constant_pool() {
        let truncated = &VALID_CLASS[..10];
        assert!(parse_class_header(truncated).is_err());
        assert!(parse_classfile(truncated).is_err());

        let mut bad_tag = VALID_CLASS.to_vec();
        bad_tag[10] = 0xEE;
        assert!(parse_class_header(&bad_tag).is_err());
        assert!(parse_classfile(&bad_tag).is_err());
    }
}
