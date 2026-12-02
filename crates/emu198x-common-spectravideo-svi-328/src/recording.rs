//! Decode the stock BASIC ROM's PC5 output into CAS payload blocks.

use serde::{Deserialize, Serialize};

// At most one 64 KiB payload, with nine waves per byte and room for its leader.
const MAX_EDGES: usize = 1_200_000;
const SYNC: [Option<bool>; 8] = [
    Some(false),
    Some(true),
    Some(true),
    Some(true),
    Some(true),
    Some(true),
    Some(true),
    Some(true),
];
const LEADER_BITS: usize = 256;

/// Live cassette output and the latest complete recording, stored separately
/// from the board's version-7 machine layout by the family runtime.
#[derive(Default, Serialize, Deserialize)]
pub struct CassetteRecording {
    edges: Vec<u64>,
    overflow: bool,
    header: Option<Vec<u8>>,
    complete: Option<Vec<Vec<u8>>>,
}

impl CassetteRecording {
    pub(crate) fn edge(&mut self, tstate: u64) {
        if self.edges.len() < MAX_EDGES {
            self.edges.push(tstate);
        } else {
            self.overflow = true;
        }
    }

    pub(crate) fn motor_off(&mut self) {
        if self.edges.is_empty() {
            return;
        }
        let block = (!self.overflow)
            .then(|| decode_block(&self.edges))
            .flatten();
        self.edges.clear();
        self.overflow = false;
        match block {
            Some(block) if is_header(&block) => self.header = Some(block),
            Some(block) => {
                if let Some(header) = self.header.take() {
                    self.complete = Some(vec![header, block]);
                }
            }
            None => self.header = None,
        }
    }

    pub(crate) fn cancel_capture(&mut self) {
        self.edges.clear();
        self.overflow = false;
        self.header = None;
    }

    /// Take the completed recording for transfer across a soft reset.
    pub(crate) fn take_completed(&mut self) -> Self {
        Self {
            complete: self.complete.take(),
            ..Self::default()
        }
    }

    /// Return the CAS payload blocks when a full recording is available.
    #[must_use]
    pub fn completed_blocks(&self) -> Option<&[Vec<u8>]> {
        if self.edges.is_empty() && self.header.is_none() {
            self.complete.as_deref()
        } else {
            None
        }
    }
}

fn is_header(block: &[u8]) -> bool {
    // Stock BASIC header: ten type bytes, six filename bytes, FF 00.
    block.len() == 18 && block.starts_with(&[0xd3; 10]) && block.ends_with(&[0xff, 0])
}

fn decode_block(edges: &[u64]) -> Option<Vec<u8>> {
    // A leader may begin with a partial wave. Try both edge phases and require
    // the alternating leader and 0x7f sync before interpreting payload. The
    // stock ROM probe measures half-waves near 660 and 1,325 T-states, with
    // extra instruction overhead on some long halves.
    (0..2).find_map(|phase| {
        let bits: Vec<_> = edges
            .get(phase..)?
            .windows(3)
            .step_by(2)
            .map(|wave| {
                let first = wave[1].checked_sub(wave[0])?;
                let second = wave[2].checked_sub(wave[1])?;
                match (first, second) {
                    (560..=850, 560..=850) => Some(true),
                    (1_150..=1_700, 1_150..=1_700) => Some(false),
                    _ => None,
                }
            })
            .collect();
        let sync = bits.windows(LEADER_BITS + SYNC.len()).position(|window| {
            window[LEADER_BITS..] == SYNC
                && window[..LEADER_BITS]
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .all(|pair| *pair == [Some(false), Some(true)])
        })?;
        let payload = &bits[sync + LEADER_BITS + SYNC.len()..];
        let (frames, remainder) = payload.as_chunks::<9>();
        if frames.is_empty() || !remainder.is_empty() {
            return None;
        }
        frames
            .iter()
            .map(|byte| {
                if byte[0] != Some(false) {
                    return None;
                }
                byte[1..]
                    .iter()
                    .try_fold(0_u8, |value, bit| Some((value << 1) | u8::from((*bit)?)))
            })
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record_block(recorder: &mut CassetteRecording, block: &[u8]) {
        let mut ticks = 0;
        recorder.edge(ticks);
        let mut wave = |bit| {
            for _ in 0..2 {
                ticks += if bit { 660 } else { 1_325 };
                recorder.edge(ticks);
            }
        };
        for _ in 0..400 {
            for bit in [false, true] {
                wave(bit);
            }
        }
        for bit in [false, true, true, true, true, true, true, true] {
            wave(bit);
        }
        for byte in block {
            wave(false);
            for bit in (0..8).rev() {
                wave(byte & (1 << bit) != 0);
            }
        }
        recorder.motor_off();
    }

    #[test]
    fn only_a_complete_header_and_body_pair_can_be_exported() {
        let mut header = vec![0xd3; 10];
        header.extend_from_slice(b"trace \xff\x00");
        let body = vec![0x12, 0x34, 0x00];
        let expected = [header.clone(), body.clone()];
        let mut recording = CassetteRecording::default();
        record_block(&mut recording, &header);
        assert!(recording.completed_blocks().is_none());

        recording.cancel_capture();
        record_block(&mut recording, &body);
        assert!(recording.completed_blocks().is_none());

        record_block(&mut recording, &header);
        record_block(&mut recording, &body);
        assert_eq!(recording.completed_blocks(), Some(expected.as_slice()));

        record_block(&mut recording, &header);
        assert!(recording.completed_blocks().is_none());
        assert_eq!(
            recording.take_completed().completed_blocks(),
            Some(expected.as_slice())
        );
    }
}
