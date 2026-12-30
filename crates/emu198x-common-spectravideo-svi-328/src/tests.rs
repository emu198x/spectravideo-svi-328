struct TestNtsc;
struct TestPal;
impl Board for TestNtsc {
    const REGION: SviRegion = SviRegion::Ntsc;
    const VDP_REGION: VdpRegion = VdpRegion::Ntsc;
    const TSTATES_PER_FRAME: u64 = 228 * 262;
    const FRAMEBUFFER_HEIGHT: u32 = 240;
}
impl Board for TestPal {
    const REGION: SviRegion = SviRegion::Pal;
    const VDP_REGION: VdpRegion = VdpRegion::Pal;
    const TSTATES_PER_FRAME: u64 = 228 * 313;
    const FRAMEBUFFER_HEIGHT: u32 = 288;
}

use super::*;

#[test]
fn native_frame_stops_at_the_chip_wrap_after_partial_stepping() {
    fn check<B: Board>() {
        let mut machine = booted::<B>(trap_rom());
        let line = |m: &SviCore<B>| m.state.vdp.scanline();
        for _ in 0..37 {
            machine.tick_tstate();
        }
        for _ in 0..4 {
            let bytes = postcard::to_allocvec(&machine).expect("encode partial state");
            let mut direct: SviCore<B> = postcard::from_bytes(&bytes).expect("restore control");
            let start = direct.state.cpu_tstates;
            loop {
                let before = line(&direct);
                direct.tick_tstate();
                assert!(
                    direct.state.cpu_tstates - start < 200_000,
                    "control must wrap"
                );
                if line(&direct) < before {
                    break;
                }
            }
            let (ticks, completed) = machine.run_native_frame();
            assert!(completed);
            assert_eq!(
                ticks,
                direct.state.cpu_tstates - start,
                "elapsed time must match the chip event"
            );
            assert_eq!(
                line(&machine),
                0,
                "raster must wrap, not merely consume a nominal budget"
            );
            assert_eq!(machine.state.cpu_tstates, direct.state.cpu_tstates);
            // A debugger can leave us partway through the next field.
            for _ in 0..53 {
                machine.tick_tstate();
            }
        }
    }
    check::<TestNtsc>();
    check::<TestPal>();
}

/// An SVI whose 8255 has the BIOS's "initial set" mode, `$92`: port A
/// and port B in, port C out (service manual, § 8255 Control Word).
/// Test ROMs never run that code.
fn booted<B: Board>(rom: Vec<u8>) -> SviCore<B> {
    let mut sys = SviCore::<B>::new(rom);
    sys.io_write(0x97, 0x92);
    sys
}

fn trap_rom() -> Vec<u8> {
    // 32 KB ROM: NOPs with JR -2 trap at $0008.
    let mut rom = vec![0u8; 0x8000];
    rom[0x0008] = 0x18;
    rom[0x0009] = 0xFE;
    rom
}

/// Save-state must capture LIVE machine state (Z80 + TMS9918 VDP +
/// AY-3-8910 PSG + 8255 PPI + RAM + banking), not cold-boot from the ROM.
/// Serialise, advance (so the state differs), then deserialise the first
/// snapshot and confirm re-serialising it is byte-identical — every
/// stateful field round-trips, including the VDP's 16 KB VRAM.
#[test]
fn snapshot_round_trips_live_state() {
    let mut sys = booted::<TestNtsc>(trap_rom());
    sys.run_frame();
    sys.poke(0xC100, 0xA5); // a work-RAM byte to carry across the snapshot
    assert_eq!(sys.peek(0xC100), 0xA5, "0xC100 is RAM and accepts the poke");
    sys.run_frame();
    let s1 = postcard::to_allocvec(&sys).expect("encode snapshot");

    sys.run_frame(); // advance past the snapshot point
    let s2 = postcard::to_allocvec(&sys).expect("encode again");
    assert_ne!(s1, s2, "running a frame should change the serialised state");

    let restored: SviCore<TestNtsc> = postcard::from_bytes(&s1).expect("decode snapshot");
    let s3 = postcard::to_allocvec(&restored).expect("re-encode restored");
    assert_eq!(
        s1, s3,
        "restore should reproduce the snapshot state exactly"
    );
}

#[test]
fn ntsc_frame_returns_expected_tstates() {
    let mut sys = booted::<TestNtsc>(trap_rom());
    let t = sys.run_frame();
    assert_eq!(t, NTSC_TSTATES_PER_FRAME);
    assert_eq!(sys.frame_count(), 1);
}

#[test]
fn pal_frame_returns_expected_tstates() {
    let mut sys = booted::<TestPal>(trap_rom());
    let t = sys.run_frame();
    assert_eq!(t, PAL_TSTATES_PER_FRAME);
}

#[test]
fn many_frames_complete_without_panic() {
    let mut sys = booted::<TestNtsc>(trap_rom());
    for _ in 0..60 {
        sys.run_frame();
    }
    assert_eq!(sys.frame_count(), 60);
}

#[test]
fn joystick_directions_read_through_psg_port_a() {
    let mut sys = booted::<TestNtsc>(trap_rom());
    sys.io_write(0x88, 14); // select PSG register 14 (port A)

    // Idle: both sticks read all-high.
    assert_eq!(sys.io_read(0x90), 0xFF);

    // Player 1 up+left → low-nibble bits 0 and 2 low; P2 nibble idle high.
    sys.set_joystick(1, true, false, true, false, false);
    let v = sys.io_read(0x90);
    assert_eq!(v & 0x01, 0, "P1 up → bit 0 low");
    assert_eq!(v & 0x04, 0, "P1 left → bit 2 low");
    assert_eq!(v & 0x0A, 0x0A, "P1 down/right idle high");
    assert_eq!(v & 0xF0, 0xF0, "P2 nibble untouched");

    // Player 2 down → high-nibble bit 5 low, independent of P1.
    sys.set_joystick(2, false, true, false, false, false);
    let v = sys.io_read(0x90);
    assert_eq!(v & 0x20, 0, "P2 down → bit 5 low");
    assert_eq!(v & 0x01, 0, "P1 up still held");
}

#[test]
fn joystick_fire_buttons_read_on_ppi_port_a() {
    let mut sys = booted::<TestNtsc>(trap_rom());
    // Idle PPI port A: buttons high, no-cassette bit set → 0x7F.
    assert_eq!(sys.io_read(0x98), 0x7F);

    sys.set_joystick(1, false, false, false, false, true); // P1 fire
    assert_eq!(sys.io_read(0x98) & 0x10, 0, "P1 fire → PPI PA4 low");
    assert_eq!(sys.io_read(0x98) & 0x20, 0x20, "P2 fire idle high");

    sys.set_joystick(2, false, false, false, false, true); // P2 fire
    assert_eq!(sys.io_read(0x98) & 0x30, 0, "both fire → PA4+PA5 low");
}

#[test]
fn ppi_cassette_lines_report_media_and_follow_motor_control() {
    let mut sys = booted::<TestNtsc>(vec![0; 0x8000]);
    assert_eq!(sys.io_read(0x98) & 0xC0, 0x40, "empty deck: absent and low");
    sys.insert_cassette(&[vec![0x80]]);
    assert_eq!(sys.io_read(0x98) & 0xC0, 0x00, "inserted tape starts low");

    // PC4 low starts the deck. Run through MAME's 200-sample initial
    // silence and observe the first high half-wave of the leader on PA7.
    sys.io_write(0x96, 0x00);
    for _ in 0..17_000 {
        sys.tick_tstate();
    }
    assert_eq!(sys.io_read(0x98) & 0xC0, 0x80, "leader reaches PA7");

    sys.io_write(0x96, 0x10);
    let level = sys.io_read(0x98) & 0x80;
    for _ in 0..10_000 {
        sys.tick_tstate();
    }
    assert_eq!(sys.io_read(0x98) & 0x80, level, "PC4 high stops tape");
}

#[test]
fn rom_visible_at_reset() {
    let sys = booted::<TestNtsc>(trap_rom());
    // BIOS-trap byte at $0008.
    assert_eq!(sys.mem_read(0x0008), 0x18);
    // Read past ROM end → 0xFF from the unmapped fall-through.
    assert_eq!(sys.mem_read(0xFFFE), 0x00); // RAM defaults zero.
}

#[test]
fn ram_overlay_replaces_rom_at_low_window() {
    let mut sys = booted::<TestNtsc>(trap_rom());
    // Bank the lower RAM in via PSG R15 (port B), bit 1 low.
    sys.io_write(0x88, 0x0F); // select R15
    sys.io_write(0x8C, 0x01); // CART=1, BK21=0 → RAM low
    assert_eq!(sys.memory_control(), (true, false));
    sys.mem_write(0x0100, 0x42);
    assert_eq!(sys.mem_read(0x0100), 0x42);
}

#[test]
fn psg_port_b_cart_bit_controls_the_cart_overlay() {
    let mut sys = booted::<TestNtsc>(trap_rom());
    sys.insert_cart(vec![0xAA; 0x4000]);
    assert_eq!(sys.memory_control(), (false, false));
    assert_eq!(sys.mem_read(0x8000), 0x00, "cart starts disabled");

    sys.io_write(0x88, 0x0F); // select PSG R15 (port B)
    sys.io_write(0x8C, 0x02); // CART=0, BK21=1
    assert_eq!(sys.memory_control(), (false, true));
    assert_eq!(sys.mem_read(0x8000), 0xAA);
    assert_eq!(sys.mem_read(0xBFFF), 0xAA);

    sys.io_write(0x8C, 0x03); // CART=1, BK21=1
    assert_eq!(sys.memory_control(), (false, false));
    assert_eq!(sys.mem_read(0x8000), 0x00, "RAM returns when CART is high");
}

#[test]
fn ppi_control_port_does_not_change_memory_banks() {
    let mut sys = booted::<TestNtsc>(trap_rom());
    sys.insert_cart(vec![0xAA; 0x4000]);
    sys.io_write(0x97, 0x00);
    assert_eq!(
        sys.memory_control(),
        (false, false),
        "$97 is the 8255 control register, not memory control"
    );
}

#[test]
fn psg_port_b_drives_lower_ram_bank() {
    let mut sys = booted::<TestNtsc>(trap_rom());
    sys.io_write(0x88, 0x0F); // select R15
    sys.io_write(0x8C, 0x01); // CART=1, BK21=0 → RAM low
    assert!(sys.memory_control().0, "bk21 low should bank RAM in");
    sys.io_write(0x88, 0x0F);
    sys.io_write(0x8C, 0x03); // CART=1, BK21=1 → ROM low
    assert!(!sys.memory_control().0, "bk21 high should restore the ROM");
}

#[test]
fn keyboard_io_returns_selected_row() {
    let mut sys = booted::<TestNtsc>(trap_rom());
    sys.state.keyboard[5] = 0xCD;
    // Select row 5 via PPI port C ($96), read the column data at port B ($99).
    sys.io_write(0x96, 0x05);
    assert_eq!(sys.io_read(0x99), 0xCD);
}

#[test]
fn vdp_dot_ratio_is_three_per_two_tstates() {
    let mut sys = booted::<TestNtsc>(trap_rom());
    let start = sys.state.vdp.scanline();
    for _ in 0..4 {
        sys.tick_tstate();
    }
    assert_eq!(sys.state.vdp.scanline(), start);
    assert_eq!(sys.state.vdp_phase, 0);
}

#[test]
fn key_press_and_release_round_trip() {
    let mut sys = booted::<TestNtsc>(trap_rom());
    sys.press_key(3, 2);
    assert_eq!(sys.state.keyboard[3] & 0b0000_0100, 0);
    sys.release_key(3, 2);
    assert_eq!(sys.state.keyboard[3] & 0b0000_0100, 0b0000_0100);
}

#[test]
fn ay_watch_captures_psg_data_writes() {
    let mut sys = booted::<TestNtsc>(trap_rom());
    assert!(sys.ay_write_watch_records().is_none());
    let cap = sys.start_ay_write_watch();
    assert!(cap > 0);
    sys.io_write(0x88, 7); // select R7
    sys.io_write(0x8C, 0x38); // data
    sys.io_write(0x88, 8); // select R8
    sys.io_write(0x8C, 0x0F); // data
    let records = sys.ay_write_watch_records().expect("armed");
    assert_eq!(records.len(), 2);
    assert_eq!((records[0].register, records[0].value), (7, 0x38));
    assert_eq!((records[1].register, records[1].value), (8, 0x0F));
    sys.clear_ay_write_watch_records();
    assert_eq!(sys.ay_write_watch_records().expect("armed").len(), 0);
    sys.stop_ay_write_watch();
    assert!(sys.ay_write_watch_records().is_none());
}

/// #254: the PSG was ticking, but its generated samples had no path out
/// of the machine. Exercise the real SVI I/O ports so this covers both the
/// register wiring and the host-facing buffer.
#[test]
fn psg_tone_reaches_the_audio_buffer() {
    let mut sys = booted::<TestNtsc>(trap_rom());
    for (register, value) in [(0, 100), (1, 0), (7, 0x3E), (8, 15)] {
        sys.io_write(0x88, register);
        sys.io_write(0x8C, value);
    }

    sys.run_frame();
    let audio = sys.take_audio_buffer();
    let (minimum, maximum) = audio.iter().copied().fold(
        (f32::INFINITY, f32::NEG_INFINITY),
        |(minimum, maximum), sample| (minimum.min(sample), maximum.max(sample)),
    );

    assert_eq!(audio.len(), AY_SAMPLES_PER_FRAME);
    assert!(
        maximum - minimum > 0.01,
        "an enabled tone should produce a varying waveform"
    );
}

#[test]
#[ignore = "FIXTURE: needs the stock 32 KB SVI-328 BASIC ROM"]
fn stock_rom_csave_drives_motor_and_write_line() {
    let bios = std::env::var_os("EMU198X_SVI_328_BIOS").expect("set EMU198X_SVI_328_BIOS");
    let bios = std::fs::read(bios).expect("read the stock BASIC ROM");
    assert_eq!(bios.len(), 0x8000);
    let mut machine = SviCore::<TestNtsc>::new(bios);
    for _ in 0..120 {
        machine.run_frame();
    }

    // Keyboard matrix positions also used by the runtime's host key mapping.
    for key in b"10 PRINT 42\nCSAVE \"TRACE\"" {
        let (row, bit) = match key {
            b'0'..=b'7' => (0, key - b'0'),
            b'A'..=b'G' => (2, key - b'A' + 1),
            b'H'..=b'O' => (3, key - b'H'),
            b'P'..=b'W' => (4, key - b'P'),
            b'"' => (1, 3),
            b' ' => (8, 0),
            b'\n' => (6, 6),
            _ => unreachable!("unsupported fixture key"),
        };
        if *key == b'"' {
            machine.press_key(6, 0);
            machine.run_frame();
        }
        machine.press_key(row, bit);
        for _ in 0..3 {
            machine.run_frame();
        }
        machine.release_key(row, bit);
        machine.release_key(6, 0);
        for _ in 0..8 {
            machine.run_frame();
        }
    }

    // The ROM waits for the active-low ready input before writing.
    machine.insert_cassette(&[vec![0xA5]]);

    // Service/Technical Manual, 8255 Port C table. PC4 is active-low
    // motor control and PC5 carries the cassette write data.
    const MOTOR_OFF: u8 = 1 << 4;
    const WRITE: u8 = 1 << 5;
    let cassette_pins =
        |machine: &SviCore<TestNtsc>| machine.state.ppi.port_c() & (MOTOR_OFF | WRITE);
    let mut pins = cassette_pins(&machine);
    machine.press_key(6, 6);
    let start = machine.cpu_tstates();
    let mut transitions = Vec::new();
    while machine.cpu_tstates() - start < 30_000_000 {
        machine.tick_tstate();
        let elapsed = machine.cpu_tstates() - start;
        if elapsed == 180_000 {
            machine.release_key(6, 6);
        }
        let current = cassette_pins(&machine);
        if current & MOTOR_OFF != 0 && !transitions.is_empty() {
            break;
        }
        if current & MOTOR_OFF == 0 && (current ^ pins) & WRITE != 0 {
            transitions.push(elapsed);
        }
        pins = current;
    }
    assert!(
        transitions.len() > 1_000,
        "CSAVE must produce a sustained pulse train, saw {} edges",
        transitions.len()
    );
    assert_ne!(
        cassette_pins(&machine) & MOTOR_OFF,
        0,
        "the ROM stops the motor after CSAVE"
    );

    // Start at the first full short wave. Each wave takes two edges;
    // allow instruction overhead between waves.
    let leader = &transitions[1..130];
    for wave_pair in leader.windows(5).step_by(4) {
        let short = wave_pair[2] - wave_pair[0];
        let long = wave_pair[4] - wave_pair[2];
        assert!(
            (2_500..=3_100).contains(&long),
            "long wave: {long} T-states"
        );
        assert!(
            (1_200..=1_600).contains(&short),
            "short wave: {short} T-states"
        );
    }
    eprintln!(
        "CSAVE produced {} write edges, motor stopped after {} T-states",
        transitions.len(),
        machine.cpu_tstates() - start,
    );
}

/// Run two machines through the same random program: one with
/// [`SviCore::run_ahead`], one stepping every chip.
#[test]
fn running_ahead_matches_stepping_every_chip() {
    let (mut frames, mut interrupts, mut heard) = (0, 0, 0);
    let mut edges = 0;
    for seed in 1..=12_u64 {
        let mut state = 0x5EED_3713 * seed;
        let mut rng = move |n: u64| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 20) % n
        };
        let (f, i, h) = if seed % 2 == 0 {
            race::<TestNtsc>(seed, &mut rng, &mut edges)
        } else {
            race::<TestPal>(seed, &mut rng, &mut edges)
        };
        frames += f;
        interrupts += i;
        heard += h;
    }
    assert!(
        frames > 60 && interrupts > 120 && heard > 10_000 && edges > 1000,
        "too little: {frames} frames, {interrupts} interrupts, {heard} samples, {edges} tape edges"
    );
}

/// How much happened: frames, interrupts and samples that were not silent.
fn race<B: Board>(
    seed: u64,
    rng: &mut impl FnMut(u64) -> u64,
    edges: &mut u32,
) -> (u32, u32, usize) {
    let (mut frames, mut heard) = (0, 0);
    let rom = random_rom(rng);
    let make = || {
        let mut svi = SviCore::<B>::new(rom.clone());
        // The same program either side of the bank switch.
        svi.state.ram[..rom.len()].copy_from_slice(&rom);
        if seed % 3 != 0 {
            svi.state
                .cassette
                .insert(&vec![vec![0xA5; 20]; seed as usize % 3]);
        }
        svi
    };
    let (mut ahead, mut stepped) = (make(), make());
    let mut tape = false;
    for turn in 0..900 {
        let limit = [1 + rng(8), 1 + rng(300), 1 + rng(9_000)][rng(3) as usize];
        let target = ahead.state.cpu_tstates + limit;
        ahead.state.native_frame_ready = false;
        stepped.state.native_frame_ready = false;
        while ahead.state.cpu_tstates < target && !ahead.state.native_frame_ready {
            ahead.run_ahead(target - ahead.state.cpu_tstates);
        }
        while stepped.state.cpu_tstates < target && !stepped.state.native_frame_ready {
            stepped.tick_tstate();
        }
        let place = |m: &SviCore<B>| {
            (
                m.state.cpu_tstates,
                m.state.native_frame_ready,
                m.state.cadence_hc,
            )
        };
        assert_eq!(
            place(&ahead),
            place(&stepped),
            "seed {seed}, turn {turn}: where it stopped"
        );
        assert!(
            postcard::to_allocvec(&ahead).expect("saves")
                == postcard::to_allocvec(&stepped).expect("saves"),
            "seed {seed}, turn {turn}: saved state"
        );
        assert!(
            postcard::to_allocvec(&ahead.recording).expect("saves")
                == postcard::to_allocvec(&stepped.recording).expect("saves"),
            "seed {seed}, turn {turn}: recording"
        );
        *edges += u32::from(stepped.state.cassette.input_high() != tape);
        tape = stepped.state.cassette.input_high();
        assert!(
            ahead.framebuffer() == stepped.framebuffer(),
            "seed {seed}, turn {turn}: picture"
        );
        if stepped.state.native_frame_ready || rng(20) == 0 {
            frames += u32::from(stepped.state.native_frame_ready);
            let sound = stepped.take_audio_buffer();
            assert_eq!(ahead.take_audio_buffer(), sound);
            heard += sound.iter().filter(|&&sample| sample != 0.0).count();
        }
    }
    let pc = stepped.state.cpu.regs.pc;
    assert!(pc < 0x2000, "seed {seed} left its program: {pc:04X}");
    let interrupts = u32::from(u16::from_le_bytes([
        stepped.mem_read(0xE200),
        stepped.mem_read(0xE201),
    ]));
    (frames, interrupts, heard)
}

/// Random use of the VDP, PSG, tape, keyboard and memory banks, with delays and
/// HALTs, under the VDP's interrupt.
fn random_rom(rng: &mut impl FnMut(u64) -> u64) -> Vec<u8> {
    fn out(code: &mut Vec<u8>, port: u8, value: u8) {
        code.extend([0x3E, value, 0xD3, port]); // LD A,value : OUT (port),A
    }
    let mut rom = vec![0; 0x8000];
    rom[..3].copy_from_slice(&[0xC3, 0x00, 0x01]); // JP $0100
    let mut code = vec![0x31, 0xF0, 0xEF, 0xED, 0x56]; // LD SP,$EFF0 : IM 1
    out(&mut code, 0x97, 0x92); // PPI: ports A and B in, C out
    for value in [0xE0, 0x81] {
        out(&mut code, 0x81, value); // Display and VDP interrupt on
    }
    code.push(0xFB); // EI
    let start = 0x100 + code.len() as u16;
    while code.len() < 0x1A00 {
        match rng(16) {
            0 | 1 => out(&mut code, 0x80, rng(256) as u8), // VRAM
            2 | 3 => {
                // A VDP register, with its interrupt mostly on, or an address
                let register = rng(8) as u8;
                let value = match register {
                    1 => [0x60, 0x60, 0x60, 0x40][rng(4) as usize] | rng(4) as u8,
                    _ => rng(256) as u8,
                };
                let command = [0x80 | register, rng(0x80) as u8][rng(2) as usize];
                out(&mut code, 0x81, value);
                out(&mut code, 0x81, command);
            }
            4 | 5 => {
                out(&mut code, 0x88, rng(16) as u8); // A PSG register
                out(&mut code, 0x8C, rng(256) as u8 | 1); // Never the cartridge
            }
            6 | 7 => {
                let ports = [0x84, 0x85, 0x90, 0x98, 0x99, 0x9A];
                let port = ports[rng(ports.len() as u64) as usize];
                code.extend([0xDB, port, 0x32, rng(256) as u8, 0xE0]);
            }
            8 => {
                // Make sure of an interrupt, then HALT: DI : IN A,(status)
                code.extend([0xF3, 0xDB, 0x85]);
                for value in [0xE0, 0x81] {
                    out(&mut code, 0x81, value);
                }
                code.extend([0xFB, 0x76]); // EI : HALT
            }
            9 => code.push([0xF3, 0xFB, 0xFB][rng(3) as usize]), // DI or EI
            // The keyboard row, tape motor, which is mostly on, and tape output
            10 | 11 => {
                let motor = [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10][rng(8) as usize];
                out(&mut code, 0x96, motor | rng(16) as u8 | (rng(2) as u8) << 5);
            }
            // LD B,n : DJNZ
            _ => code.extend([0x06, 1 + rng(255) as u8, 0x10, 0xFE]),
        }
    }
    let [lo, hi] = start.to_le_bytes();
    code.extend([0xC3, lo, hi]);
    rom[0x100..0x100 + code.len()].copy_from_slice(&code);
    rom[0x38..0x3B].copy_from_slice(&[0xC3, 0x00, 0x1D]); // JP $1D00
    // Count the interrupt, read the VDP's status and return.
    // PUSH AF : PUSH HL : LD HL,(n) : INC HL : LD (n),HL : IN A,(status)
    let mut handler = vec![
        0xF5, 0xE5, 0x2A, 0x00, 0xE2, 0x23, 0x22, 0x00, 0xE2, 0xDB, 0x85,
    ];
    handler.extend([0xE1, 0xF1, 0xFB, 0xC9]); // POP HL : POP AF : return
    rom[0x1D00..0x1D00 + handler.len()].copy_from_slice(&handler);
    rom
}
