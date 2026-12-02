# SVI-328 cassette SAVE

1. In the shared board's `src/tests.rs`, type a BASIC program and CSAVE on the
   original ROM. Sample PC4 and PC5 at the existing board cadence and check that
   the save produces a motor-gated signal. Compare the measured framing with
   the service manual and MAME's SVI cassette implementation.
2. Use the trace to choose a recording and CAS encoding design. Agree reset,
   media attachment, and snapshot compatibility before adding retained state.
3. Qualify the chosen design through the runtime export command and a fresh ROM
   session running CLOAD and RUN. Check a mid-save restore and source immutability.

## Approved implementation

- Record PC5 edges in the shared board while a mounted tape asserts ready and
  PC4 holds the motor on. Complete a capture at motor-off. Keep recorded bytes
  separate from the playback image. Verify the framing against the ROM trace.
- Keep the board's existing serialized machine layout. Add a recorder payload
  to the runtime version-8 snapshot and read version 7 with an empty recorder.
  Use the runtime's existing reset and media paths to discard incomplete work.
- Use the existing CAS codec for export and the shared session's new-file
  writer. The stock ROM test must reload and run the program in a fresh
  instance and compare exports with and without a mid-save restore.

The stock ROM writes the filename header and BASIC program in separate motor
runs. The recorder waits for both before it replaces the last complete save.
The export qualification types CLOAD before mounting the new tape, since the
ROM can leave the motor line low at the BASIC prompt.
