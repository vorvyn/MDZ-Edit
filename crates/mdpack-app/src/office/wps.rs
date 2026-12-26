//! Kingsoft Writer binary compatibility profile, not Microsoft Works.
//! The shared story, style, table and picture streams follow MS-DOC.
//! Only package freshly encoded streams, never any from an imported file.
use craft_cfb::{CompoundFile, Version, Writer};

/// Word.Document.8 root storage class used by Writer's binary documents.
const CLASS: [u8; 16] = [6, 9, 2, 0, 0, 0, 0, 0, 0xc0, 0, 0, 0, 0, 0, 0, 0x46];

/// Minimal Writer extension directory observed in the public fixture
/// https://github.com/listeng/wps2md/blob/main/tests/sample.wps
/// Seven (offset, length) records, then two little-endian scalar defaults.
/// The meanings of the two vendor flags are undocumented. This profile does
/// not attempt to preserve or create any application-specific objects.
fn custom_data() -> Vec<u8> {
    let mut words = [0u32; 17];
    words[0] = 7;
    words[9..11].copy_from_slice(&[64, 4]);
    words[13..15].copy_from_slice(&[60, 4]);
    words[15] = 1;
    words.into_iter().flat_map(u32::to_le_bytes).collect()
}

// Word locates text through the piece table. Older WPS readers also need
// fcMin/fcMac in the FIB. Derive them from the actual Unicode piece, not a
// fixed byte offset. Fail closed if the writer changes its layout.
fn set_text_range(word: &mut [u8], table: &[u8]) -> craft_cfb::Result<()> {
    let invalid = || craft_cfb::Error::Invalid("Expected one Word 97 Unicode text piece".into());
    let read = |bytes: &[u8], pos: usize| -> craft_cfb::Result<u32> {
        let data = bytes.get(pos..pos + 4).ok_or_else(invalid)?;
        Ok(u32::from_le_bytes(data.try_into().map_err(|_| invalid())?))
    };
    let clx = read(word, 0x9a + 33 * 8)? as usize;
    let piece = table.get(clx..).ok_or_else(invalid)?;
    if piece.first() != Some(&2) || read(piece, 1)? != 16 || read(piece, 5)? != 0 {
        return Err(invalid());
    }
    let start = read(piece, 15)?;
    let units = read(piece, 9)?;
    let end = units.checked_mul(2).and_then(|len| start.checked_add(len)).ok_or_else(invalid)?;
    if start & 0xc0000000 != 0 || end as usize > word.len() || units != read(word, 0x4c)? {
        return Err(invalid());
    }
    word[0x18..0x1c].copy_from_slice(&start.to_le_bytes());
    word[0x1c..0x20].copy_from_slice(&end.to_le_bytes());
    Ok(())
}

pub(super) fn package(binary: &[u8]) -> craft_cfb::Result<Vec<u8>> {
    let file = CompoundFile::open(binary)?;
    let mut output = Writer::new(Version::V3);
    output.set_clsid(Writer::ROOT, CLASS);
    let mut word = file.read_path("WordDocument")?;
    let table = file.read_path("1Table")?;
    set_text_range(&mut word, &table)?;
    output.stream(Writer::ROOT, "WordDocument", word)?;
    output.stream(Writer::ROOT, "1Table", table)?;
    for name in ["Data", "\u{5}SummaryInformation"] {
        if file.has_stream(name) {
            output.stream(Writer::ROOT, name, file.read_path(name)?)?;
        }
    }
    output.stream(Writer::ROOT, "WpsCustomData", custom_data())?;
    Ok(output.finish())
}
