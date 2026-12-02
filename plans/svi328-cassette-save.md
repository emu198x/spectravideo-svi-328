# SVI-328 cassette SAVE

1. In the shared board's `src/tests.rs`, type a BASIC program and CSAVE on the
   original ROM. Sample PC4 and PC5 at the existing board cadence and check that
   the save produces a motor-gated signal. Compare the measured framing with
   the service manual and MAME's SVI cassette implementation.
2. Use the trace to choose a recording and CAS encoding design. Agree reset,
   media attachment, and snapshot compatibility before adding retained state.
3. Qualify the chosen design through the runtime export command and a fresh ROM
   session running CLOAD and RUN. Check a mid-save restore and source immutability.
