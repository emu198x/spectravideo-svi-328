# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.49.2](https://github.com/emu198x/spectravideo-svi-328/compare/emu198x-runtime-spectravideo-svi-328-v0.49.1...emu198x-runtime-spectravideo-svi-328-v0.49.2) - 2026-12-30

### Performance

- run the Spectravideo with 60% less processor time

## [0.49.1](https://github.com/emu198x/spectravideo-svi-328/compare/emu198x-runtime-spectravideo-svi-328-v0.49.0...emu198x-runtime-spectravideo-svi-328-v0.49.1) - 2026-12-30

### Dependencies

- updated the following local packages: emu198x-common-spectravideo-svi-328, emu198x-machine-spectravideo-svi-328-ntsc, emu198x-machine-spectravideo-svi-328-pal

## [0.49.0](https://github.com/emu198x/spectravideo-svi-328/compare/emu198x-runtime-spectravideo-svi-328-v0.48.9...emu198x-runtime-spectravideo-svi-328-v0.49.0) - 2026-12-22

### Added

- [**breaking**] recognise ROMs by checksum and move to shell 0.45

## [0.48.9](https://github.com/emu198x/spectravideo-svi-328/compare/emu198x-runtime-spectravideo-svi-328-v0.48.8...emu198x-runtime-spectravideo-svi-328-v0.48.9) - 2026-12-02

### Added

- *(svi)* record and export BASIC cassette saves

### Changed

- First release under the `emu198x-runtime-spectravideo-svi-328` name. Until now the crate was
  `runtime-spectravideo-svi-328`, versioned with the Emu198x suite and unpublished.
- Advance live-machine snapshots to version 3 and rehydrate the Z80 walker sequence before resumed execution; version 2 cannot preserve accepted interrupt response identity

## [0.2.0](https://github.com/emu198x/emu198x/releases/tag/runtime-spectravideo-svi-328-v0.2.0) - 2026-06-04

### Added

- Z80 group on the shared debug tools (9 machines + Sord M5)
- *(parity)* Jupiter Ace / Acorn Atom / Oric Atmos / SVI-328 operational parity

### Other

- *(release)* independent per-machine versioning, baseline 0.2.0
- rustfmt the workspace clean
