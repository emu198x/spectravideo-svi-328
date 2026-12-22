# spectravideo-svi-328

The Spectravideo SVI-328 home computer: its shared wiring, the NTSC and PAL
boards, and a headless runtime, as Rust crates you can use on their own.

| Crate | What it is | Registry |
|---|---|---|
| [`emu198x-common-spectravideo-svi-328`](https://github.com/emu198x/spectravideo-svi-328/tree/main/crates/emu198x-common-spectravideo-svi-328) | The shared wiring: Z80, TMS9918-family video, AY-3-8912 sound, 8255 PPI, memory and cassette | [crates.io](https://crates.io/crates/emu198x-common-spectravideo-svi-328) |
| [`emu198x-machine-spectravideo-svi-328-ntsc`](https://github.com/emu198x/spectravideo-svi-328/tree/main/crates/emu198x-machine-spectravideo-svi-328-ntsc) | The NTSC board | [crates.io](https://crates.io/crates/emu198x-machine-spectravideo-svi-328-ntsc) |
| [`emu198x-machine-spectravideo-svi-328-pal`](https://github.com/emu198x/spectravideo-svi-328/tree/main/crates/emu198x-machine-spectravideo-svi-328-pal) | The PAL board | [crates.io](https://crates.io/crates/emu198x-machine-spectravideo-svi-328-pal) |
| [`emu198x-runtime-spectravideo-svi-328`](https://github.com/emu198x/spectravideo-svi-328/tree/main/crates/emu198x-runtime-spectravideo-svi-328) | Family metadata and the headless runtime wrapper | [crates.io](https://crates.io/crates/emu198x-runtime-spectravideo-svi-328) |

Part of [Emu198x](https://emu198x.github.io/), a family of cycle-accurate
retro-computing emulators. The Emu198x Spectravideo SVI-328 binary and the
browser fleet use these crates.

## What it models

This is a whole machine, not a single chip. `emu198x-common-spectravideo-svi-328`
wires together:

- **CPU:** a pin-driven Z80 at 3.579545 MHz.
- **Video:** a TMS9918-family VDP with 16 KB of VRAM.
- **Sound:** an AY-3-8912 at half the CPU clock. The PSG's port B also does
  the ROM and RAM banking.
- **Keyboard:** an 11-row by 8-column matrix, scanned through an Intel 8255
  PPI. The two joystick ports are read through the PSG and the PPI.
- **Memory:** the 32 KB system ROM (BASIC and OS) at `$0000`, RAM above it,
  and a cartridge bank, switched through the PSG's port B.
- **Cassette:** loading a CAS image as a waveform on the PPI, with a motor
  line. The runtime can also export a CSAVE as a CAS file.

The two machine crates bind that wiring to one board each, at compile time:
the NTSC board runs 262 scanlines a frame and the PAL board 313, at 228
T-states a scanline. A save from the other board is rejected.
The runtime crate wraps both boards for the Emu198x shell and reads version 7
and 8 saves.

The crates take the system ROM from the caller. None ships a ROM.

They model the SVI-328 as the source describes it. The source does not
distinguish chip or board revisions, and I have not checked whether any
revision behaves differently.

The runtime recognises the ROMs in MAME's `svi328` set by checksum, so it finds
them in the ROM directory as zips or loose files under any name.

## Using it

```rust
use emu198x_machine_spectravideo_svi_328_ntsc::Svi328;

// A 32 KB system ROM holding a tiny guest: JR -2, an endless loop.
let mut rom = vec![0; 0x8000];
rom[..2].copy_from_slice(&[0x18, 0xFE]);

let mut svi = Svi328::new(rom);
let tstates = svi.run_frame();
let pixels = svi.framebuffer();
```

Use `emu198x-machine-spectravideo-svi-328-pal` for the PAL board. The API
documentation is on docs.rs for the
[NTSC board](https://docs.rs/emu198x-machine-spectravideo-svi-328-ntsc),
the [PAL board](https://docs.rs/emu198x-machine-spectravideo-svi-328-pal),
the [shared wiring](https://docs.rs/emu198x-common-spectravideo-svi-328) and
the [runtime](https://docs.rs/emu198x-runtime-spectravideo-svi-328).

## How it is checked

Each row is a group of tests in the crates'
[`tests/`](https://github.com/emu198x/spectravideo-svi-328/tree/main/crates)
directories. The manufacturer's ROM is copyrighted, so tests that need it are
marked `#[ignore]` and do not run in CI. "MAME" means behaviour or tables
taken from MAME, which is an implementation, not a measurement of hardware.

| Area | Checked against |
|---|---|
| Z80 speed | A `NOP` costing four T-states. The test names no source for the figure. Both machine crates. |
| Raster size | Each board completes its native frame (228 by 262 or 313 T-states). The test names no source. Both machine crates. |
| Start-up with no manufacturer ROM | A guest ROM written for this project. It shows the machine runs code and draws a frame; it does not show the real firmware boots. Both machine crates. |
| System ROM boot | The real 32 KB ROM, which the test expects on the local machine. It asserts a non-trivial framebuffer within 300 frames. Ignored by default. Both machine crates. |
| Cassette waveform | MAME's `svi_cas.cpp`, per the source comment: a 44.1 kHz square wave, 1,600 leader periods, `$7F` sync and MSB-first bytes. Shared wiring. |
| Cassette loading | A real TOSEC title (*Mini Golf*, with the file's SHA-256 recorded in the test), and the stock BASIC ROM reloading an exported CSAVE after a mid-recording restore. Both need local files and are ignored by default. Runtime crate. |
| Keyboard matrix | No test is named. A source comment says the table is transcribed from MAME's `svi318.cpp` and was checked by pressing each key on the real BASIC ROM and reading the character from VRAM. Runtime crate. |
| Audio | The synthetic-ROM test checks the packet's rate (48,000 Hz) and channel count. It names no hardware source. Runtime crate. |
| Saves | Frozen pre-split version-7 states and observations, captured from this code at commit 94564bea3 with synthetic inputs. They name no hardware source. Runtime crate. |

No test here compares the crates with a recording from a real SVI-328.

## Known accuracy bugs

Every Emu198x chip shares one issue tracker, in the
[emulator's repository](https://github.com/emu198x/emu198x/issues?q=is%3Aissue%20is%3Aopen%20label%3Achip%3Aspectravideo-svi-328),
where this repository's issues carry the `chip:spectravideo-svi-328` label.
This list was last checked against it on 10 December 2026.

No accuracy bugs are open against this machine.

## Uncertainties

These are places where I don't know that the crates are right.

- **Cassette timing and framing.** The source cites MAME's `svi_cas.cpp` for
  the waveform. No test compares it with a recording of a real tape.
- **Clock model.** The VDP runs three dots to every two T-states, the same
  phase counter as the SG-1000 and MSX models. The source says it adopts that
  counter and cites no measurement of an SVI-328.

## Not modelled

- **The SVI-318.** It is separate work, with its own board and a 16 KiB user
  RAM map. This repository is the SVI-328 only.
  ([emu198x#259](https://github.com/emu198x/emu198x/issues/259))
- **The SVI-801 disk controller.** No floppy slot, FD1793 controller or DOS
  path exists. Cassette loading does not imply disk support.
  ([emu198x#260](https://github.com/emu198x/emu198x/issues/260))

## Reporting a difference from real hardware

Open an issue on
[emu198x/emu198x](https://github.com/emu198x/emu198x/issues/new/choose),
whether you use these crates on their own or inside the emulator. This
repository takes pull requests but not issues, so that every report is in
one place and nobody has to know which part is at fault before filing.

The most useful reports name the SVI-328 model and region, include the
program or register sequence, and say what real hardware does and how you
know: a manual page, a recording, or a test from a suite.

## Contributing

See the [contributing guide](https://github.com/emu198x/.github/blob/main/CONTRIBUTING.md).
A fix should cite the hardware source it follows and come with a test that
fails without it.

## Releases and licence

Each crate is versioned on its own and bumps only when it changes; see the
changelog in each crate's directory, for example the
[runtime's](https://github.com/emu198x/spectravideo-svi-328/blob/main/crates/emu198x-runtime-spectravideo-svi-328/CHANGELOG.md).
Releases go through release-plz: merging its release pull request tags the
crates and publishes them.

Licensed GPL-2.0-or-later.
