//! The published dumps of the SVI-328 firmware, by chip, size and SHA-1.
//!
//! The names and checksums are those of MAME's ROM set `svi328`.
//! `emu198x-shell` finds a chip by them whatever its file is called, on its own
//! or in a set's zip.

use emu198x_shell::{DumpPart, KnownFirmware};

use crate::profiles::{BIOS_FIRMWARE_ID, Model};

/// BASIC 1.11, 1.1 and 1.0.
const KNOWN: &[KnownFirmware] = &[
    KnownFirmware::new(
        BIOS_FIRMWARE_ID,
        &[DumpPart::whole(
            "svi111.rom",
            0x8000,
            "10349ce675f6d6d47f0976e39cb7188eba858d89",
        )],
    ),
    KnownFirmware::new(
        BIOS_FIRMWARE_ID,
        &[DumpPart::whole(
            "svi110.rom",
            0x8000,
            "7d8daf52f78371ca2c9443e04827c8e1f98c8f2c",
        )],
    ),
    KnownFirmware::new(
        BIOS_FIRMWARE_ID,
        &[DumpPart::whole(
            "svi100.rom",
            0x8000,
            "07758272df475e5e06187aa3574241df1b14035b",
        )],
    ),
];

pub(crate) const fn known_firmware(model: Model) -> &'static [KnownFirmware] {
    match model {
        Model::Svi328Ntsc | Model::Svi328Pal => KNOWN,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_dump_is_for_an_image_its_model_takes() {
        for model in Model::ALL {
            let sources = model.firmware_sources();
            for entry in known_firmware(model) {
                assert!(
                    sources.iter().any(|source| source.id == entry.id),
                    "{model:?}: {}",
                    entry.id
                );
                assert_eq!(entry.image_size(), 0x8000, "{model:?}: {}", entry.id);
                for part in entry.parts {
                    assert!(part.offset + part.length <= part.size, "{}", part.chip);
                    assert_eq!(part.sha1.len(), 40, "{}", part.chip);
                }
            }
        }
    }
}
