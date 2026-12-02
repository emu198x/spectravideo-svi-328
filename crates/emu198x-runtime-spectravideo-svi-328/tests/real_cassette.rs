//! Real-media SVI cassette regression.
//!
//! This test deliberately keeps the copyrighted ROM and cassette outside the
//! repository. `EMU198X_SVI_328_CAS` may name either a loose `.cas` image or
//! the per-title TOSEC `.zip`; the shell expands the latter before the runtime
//! sees it. The known-good reference is TOSEC's
//! `Mini Golf (1984)(Spectravideo)[CLOAD + RUN].zip`, whose sole member is an
//! 8,126-byte CAS with SHA-256
//! `2655f460ba707e9f9aa37bf80b277f6667041fdbca4e97c1ea64c93302c53f86`.
//!
//! Run with:
//! ```text
//! EMU198X_SVI_328_CAS=/path/to/title.zip cargo test --release \
//!   -p emu198x-runtime-spectravideo-svi-328 --test real_cassette -- --ignored --nocapture
//! ```

use std::path::PathBuf;

use emu198x_runtime_spectravideo_svi_328::{Model, Svi328Runtime};
use emu198x_shell::{
    HeadlessSession, InputEvent, MediaImage, MediaKind, MediaSet, ResetKind, read_media_asset,
};

fn required_path(variable: &str) -> PathBuf {
    std::env::var(variable).map_or_else(
        |_| panic!("set {variable} to the required local fixture"),
        PathBuf::from,
    )
}

fn press_key(session: &mut HeadlessSession<Svi328Runtime>, name: &str) {
    session.queue_input(InputEvent::Key {
        name: name.to_owned().into(),
        pressed: true,
    });
    session.run_frames(3).expect("run with key held");
    session.queue_input(InputEvent::Key {
        name: name.to_owned().into(),
        pressed: false,
    });
    session.run_frames(8).expect("run after key release");
}

fn type_command(session: &mut HeadlessSession<Svi328Runtime>, command: &str) {
    for character in command.chars() {
        let name = match character {
            '\n' => "return".to_owned(),
            ' ' => "space".to_owned(),
            '"' => "quote".to_owned(),
            character if character.is_ascii_alphanumeric() || character == ',' => {
                character.to_string()
            }
            _ => panic!("unsupported test character {character:?}"),
        };
        if character == '"' {
            session.queue_input(InputEvent::Key {
                name: "shift".into(),
                pressed: true,
            });
        }
        press_key(session, &name);
        if character == '"' {
            session.queue_input(InputEvent::Key {
                name: "shift".into(),
                pressed: false,
            });
            session.run_frames(1).expect("release shift");
        }
    }
}

fn foreground_pixels(frame: &[u32]) -> usize {
    let mut counts = std::collections::HashMap::new();
    for &pixel in frame {
        *counts.entry(pixel).or_insert(0usize) += 1;
    }
    frame.len() - counts.values().copied().max().unwrap_or_default()
}

#[test]
#[ignore = "FIXTURE: needs the SVI-328 BIOS and a real CAS/TOSEC title ZIP"]
fn firmware_loads_and_runs_a_real_tosec_cassette() {
    let bios_path = std::env::var("EMU198X_SVI_328_BIOS").map_or_else(
        |_| {
            let home = std::env::var("HOME").expect("HOME should locate the default BIOS");
            PathBuf::from(home).join(".emu198x/roms/spectravideo-svi-328/svi-328.rom")
        },
        PathBuf::from,
    );
    let bios = std::fs::read(&bios_path).expect("read the 32 KB SVI-328 BIOS");
    let loaded = read_media_asset(&required_path("EMU198X_SVI_328_CAS"), MediaKind::Tape)
        .expect("read the loose CAS or its per-title ZIP");
    assert_eq!(
        loaded.bytes.len(),
        8_126,
        "this evidence gate is pinned to the known Mini Golf CAS"
    );
    assert!(
        loaded
            .archive_member
            .as_deref()
            .is_none_or(|member| member.ends_with(".cas")),
        "a ZIP input should resolve to its CAS member"
    );

    let runtime = Svi328Runtime::new(Model::Svi328Ntsc, bios).expect("construct the runtime");
    // The runtime advances one complete native frame for any positive target,
    // so one tick is the exact headless-session pacing unit here.
    let mut session = HeadlessSession::new(runtime, 1);
    session.run_frames(300).expect("boot to SV-BASIC");
    let boot_foreground = foreground_pixels(
        session
            .machine()
            .machine()
            .expect("machine should be live")
            .framebuffer(),
    );
    let boot_frame = session
        .machine()
        .machine()
        .expect("machine should be live")
        .framebuffer()
        .to_vec();

    let mut media = MediaSet::new();
    media.push(MediaImage::new("tape-1", MediaKind::Tape, &loaded.bytes));
    session.load_media(&media).expect("insert real CAS media");
    type_command(&mut session, "CLOAD\n");
    session
        .run_frames(4_000)
        .expect("run long enough for the 1,200-baud cassette load");
    type_command(&mut session, "RUN\n");
    session.run_frames(300).expect("run the loaded title");

    let running_frame = session
        .machine()
        .machine()
        .expect("machine should remain live")
        .framebuffer();
    let running_foreground = foreground_pixels(running_frame);
    let changed_pixels = boot_frame
        .iter()
        .zip(running_frame)
        .filter(|(before, after)| before != after)
        .count();
    eprintln!(
        "boot foreground={boot_foreground}, running foreground={running_foreground}, changed={changed_pixels}, vdp={:02x?}, pc={:#06x}",
        session.machine().machine().expect("live").vdp().registers(),
        session.machine().machine().expect("live").cpu().regs.pc,
    );
    let registers = session
        .machine()
        .machine()
        .expect("machine should remain live")
        .vdp()
        .registers();
    assert!(
        changed_pixels > running_frame.len() / 2,
        "RUN should replace the SV-BASIC screen with Mini Golf: changed={changed_pixels}/{}",
        running_frame.len()
    );
    assert_eq!(
        registers[0] & 0x02,
        0x02,
        "Mini Golf should switch the TMS9918 out of the BIOS text mode"
    );
}

#[test]
#[ignore = "FIXTURE: needs the stock SVI-328 BASIC ROM"]
fn firmware_reloads_exported_csave_after_a_mid_recording_restore() {
    for model in Model::ALL {
        replay_csave(model);
    }
}

fn replay_csave(model: Model) {
    use format198x_spectravideo_svi_cas::{CasImage, decode, encode};
    use std::fs;

    let bios = fs::read(required_path("EMU198X_SVI_328_BIOS")).expect("stock BASIC ROM");
    // Own a private directory so failed assertions also clean up the exports.
    struct TestFiles(PathBuf);
    impl Drop for TestFiles {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let directory =
        std::env::temp_dir().join(format!("svi328-csave-{model:?}-{}", std::process::id()));
    fs::create_dir(&directory).expect("create private export directory");
    let files = TestFiles(directory);
    let source_path = files.0.join("source.cas");
    let direct_path = files.0.join("direct.cas");
    let resumed_path = files.0.join("resumed.cas");
    let source =
        encode(&CasImage::new(vec![vec![0xA5]]).expect("source block")).expect("source CAS");
    fs::write(&source_path, &source).expect("write source tape");

    let boot = || {
        let runtime = Svi328Runtime::new(model, bios.clone()).expect("boot runtime");
        let mut session = HeadlessSession::new(runtime, 1);
        session.run_frames(120).expect("boot to BASIC");
        session
    };
    let mount = |session: &mut HeadlessSession<Svi328Runtime>, path: &std::path::Path| {
        let asset = read_media_asset(path, MediaKind::Tape).expect("open CAS");
        let mut media = MediaSet::new();
        media.push(MediaImage::new("tape-1", MediaKind::Tape, &asset.bytes));
        session.load_media(&media).expect("mount CAS");
    };

    let mut original = boot();
    mount(&mut original, &source_path);
    type_command(&mut original, "10 POKE 49152,42\nCSAVE \"TRACE\"\n");
    // Break after the leader and sync, at the stock v1.1 ROM's first
    // payload-byte entry. Resuming without the captured prefix would lose
    // the leader, even though the guest is still inside CSAVE.
    let board = original.machine_mut().machine_mut().expect("live recorder");
    let deadline = board.cpu_tstates() + 9_000_000;
    while board.cpu().regs.pc != 0x20e3 && board.cpu_tstates() < deadline {
        board.step_instruction();
    }
    assert_eq!(
        board.cpu().regs.pc,
        0x20e3,
        "CSAVE reaches the header payload"
    );
    assert!(
        original
            .export_media("tape-1", "cas", &direct_path)
            .is_err()
    );
    assert!(!direct_path.exists());
    let snapshot = original.snapshot_bytes().expect("snapshot mid-recording");
    original.run_frames(350).expect("complete the recording");
    original
        .export_media("tape-1", "cas", &direct_path)
        .expect("export direct CSAVE");
    let direct = fs::read(&direct_path).expect("read host export");
    let image = decode(&direct).expect("decode exported CAS");
    assert_eq!(image.blocks().len(), 2);
    assert_eq!(&image.blocks()[0][..10], &[0xd3; 10]);
    assert_eq!(&image.blocks()[0][10..16], b"trace ");

    let mut resumed = boot();
    resumed
        .restore_snapshot(&snapshot)
        .expect("restore mid-recording");
    resumed
        .run_frames(350)
        .expect("complete restored recording");
    resumed
        .reset(ResetKind::Soft)
        .expect("reset after recording");
    resumed
        .export_media("tape-1", "cas", &resumed_path)
        .expect("export resumed CSAVE");
    assert_eq!(
        fs::read(&resumed_path).expect("read resumed export"),
        direct
    );
    assert!(resumed.export_media("tape-1", "cas", &source_path).is_err());
    assert_eq!(fs::read(&source_path).expect("read mounted source"), source);

    let mut loader = boot();
    // BASIC can leave the motor line active at the prompt. Mount just
    // before issuing the command so the leader is still ahead of the head.
    type_command(&mut loader, "CLOAD");
    mount(&mut loader, &resumed_path);
    press_key(&mut loader, "return");
    loader.run_frames(500).expect("load both blocks");
    assert_ne!(
        loader
            .machine()
            .machine()
            .expect("live loader")
            .peek(0xc000),
        42
    );
    type_command(&mut loader, "RUN\n");
    loader.run_frames(30).expect("run the saved program");
    assert_eq!(
        loader
            .machine()
            .machine()
            .expect("live loader")
            .peek(0xc000),
        42
    );
}
