//! Postcard-encoded snapshot envelope for the SVI-328 runtime.
//!
//! Serialises the **live machine** (Z80, TMS9918 VDP, AY-3-8910 PSG, 8255 PPI,
//! ROM, RAM, and banking) so a restore resumes exactly, rather than the old
//! bootstrap envelope that cold-booted from the ROM/cart. Mirrors the SG-1000 /
//! Game Boy shape: a borrowing envelope for encode (no clone), an owning
//! envelope for decode.

use crate::machine::SviMachine as Svi328;
use emu198x_common_spectravideo_svi_328::CassetteRecording;
use emu198x_shell::{MachineCore, MachineError, MachineTime};
use serde::{Deserialize, Serialize};

use crate::runtime::Svi328Runtime;

/// Version 8 appends the recorder to the version-7 machine envelope.
const SNAPSHOT_VERSION: u16 = 8;
const LEGACY_SNAPSHOT_VERSION: u16 = 7;

/// Borrowing envelope used during encode — avoids cloning the live machine.
#[derive(Serialize)]
struct SviRuntimeSnapshotRef<'a> {
    version: u16,
    time: u64,
    model_id: &'a str,
    machine: Option<&'a Svi328>,
}

/// Owning envelope used during decode.
#[derive(Deserialize)]
struct SviRuntimeSnapshot {
    version: u16,
    time: u64,
    model_id: String,
    machine: Option<Svi328>,
}

pub(crate) fn encode(runtime: &Svi328Runtime) -> Result<Vec<u8>, MachineError> {
    let snapshot = SviRuntimeSnapshotRef {
        version: SNAPSHOT_VERSION,
        time: runtime.time().get(),
        model_id: runtime.model().model_id(),
        machine: runtime.machine(),
    };
    let recording = runtime.machine().map(Svi328::cassette_recording);
    postcard::to_allocvec(&(snapshot, recording)).map_err(|reason| MachineError::InvalidSnapshot {
        reason: format!("encode failed: {reason}"),
    })
}

pub(crate) fn decode(runtime: &mut Svi328Runtime, bytes: &[u8]) -> Result<(), MachineError> {
    let (version, _) = postcard::take_from_bytes::<u16>(bytes).map_err(|reason| {
        MachineError::InvalidSnapshot {
            reason: format!("decode failed: {reason}"),
        }
    })?;
    if !matches!(version, SNAPSHOT_VERSION | LEGACY_SNAPSHOT_VERSION) {
        return Err(MachineError::InvalidSnapshot {
            reason: format!("unsupported snapshot version {version}; expected 7 or 8"),
        });
    }
    let decode_error = |reason| MachineError::InvalidSnapshot {
        reason: format!("decode failed: {reason}"),
    };
    let (snapshot, tail) =
        postcard::take_from_bytes::<SviRuntimeSnapshot>(bytes).map_err(decode_error)?;
    let (recording, tail) = if version == SNAPSHOT_VERSION {
        let (recording, tail) =
            postcard::take_from_bytes::<Option<CassetteRecording>>(tail).map_err(decode_error)?;
        if recording.is_some() != snapshot.machine.is_some() {
            return Err(MachineError::InvalidSnapshot {
                reason: "snapshot recorder does not match the machine's presence".into(),
            });
        }
        (recording, tail)
    } else {
        (None, tail)
    };
    if !tail.is_empty() {
        return Err(MachineError::InvalidSnapshot {
            reason: "trailing bytes in SVI-328 snapshot".into(),
        });
    }
    debug_assert_eq!(snapshot.version, version);
    if snapshot.model_id != runtime.model().model_id() {
        return Err(MachineError::InvalidSnapshot {
            reason: format!(
                "snapshot model {} does not match runtime model {}",
                snapshot.model_id,
                runtime.model().model_id()
            ),
        });
    }
    if snapshot.machine.as_ref().is_some_and(|m| {
        m.region()
            != match runtime.model() {
                crate::profiles::Model::Svi328Ntsc => {
                    emu198x_common_spectravideo_svi_328::SviRegion::Ntsc
                }
                crate::profiles::Model::Svi328Pal => {
                    emu198x_common_spectravideo_svi_328::SviRegion::Pal
                }
            }
    }) {
        return Err(MachineError::InvalidSnapshot {
            reason: "snapshot board does not match its runtime profile".into(),
        });
    }
    runtime.set_time(MachineTime::new(snapshot.time));
    let mut machine = snapshot.machine;
    if let Some(machine) = &mut machine {
        machine.cpu_mut().rehydrate_walker_sequence();
        if let Some(recording) = recording {
            machine.set_cassette_recording(recording);
        }
    }
    runtime.set_machine(machine);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{SNAPSHOT_VERSION, decode};
    use crate::profiles::Model;
    use crate::runtime::Svi328Runtime;
    use emu198x_shell::MachineError;

    #[test]
    fn decode_rejects_future_version_before_payload_decode() {
        let mut runtime = Svi328Runtime::blank(Model::Svi328Ntsc);
        let future_version = SNAPSHOT_VERSION + 1;
        let bytes = postcard::to_allocvec(&future_version).expect("future version should encode");

        let err = decode(&mut runtime, &bytes).expect_err("future version should reject");
        match err {
            MachineError::InvalidSnapshot { reason } => {
                assert!(
                    reason.contains(&format!("unsupported snapshot version {future_version}")),
                    "unexpected reason: {reason}"
                );
            }
            other => panic!("expected InvalidSnapshot, got {other:?}"),
        }
    }

    /// Version 2 cannot preserve the accepted Z80 interrupt sequence identity.
    #[test]
    fn decode_rejects_version_2_before_payload_decode() {
        let mut runtime = Svi328Runtime::blank(Model::Svi328Ntsc);
        let bytes = postcard::to_allocvec(&2_u16).expect("legacy version should encode");

        let err = decode(&mut runtime, &bytes).expect_err("version 2 should reject");
        match err {
            MachineError::InvalidSnapshot { reason } => {
                assert!(
                    reason.contains("unsupported snapshot version 2"),
                    "unexpected reason: {reason}"
                );
            }
            other => panic!("expected InvalidSnapshot, got {other:?}"),
        }
    }
}
