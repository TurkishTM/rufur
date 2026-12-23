# Rufur

Rufur is a Flash Player alternative. It plays SWF content, and it aims to behave the
way the last releases of Adobe Flash Player did, including for Arabic text.

Rufur is built on [Ruffle](https://ruffle.rs), the open-source Flash Player emulator
written in Rust. It is a separate repository carrying Ruffle's code and history, not
a GitHub fork of it. Ruffle's own README is kept as [README-ruffle.md](README-ruffle.md).

## What Rufur adds on top of Ruffle

- **Arabic shaping.** Arabic letters are rendered in their contextual forms, joined
  the way the script requires, instead of as isolated letters.
- **Bidirectional text.** The Unicode bidirectional algorithm is applied to classic
  text fields, so mixed Arabic and Latin text is ordered correctly, including
  right-to-left paragraph direction and the explicit direction and isolate controls.
- **Exporter `--quality`.** A render can be made at the stage quality a movie asks
  for, so a pixel comparison against a recorded expectation measures the player and
  not the harness.

## Status

Early. The desktop player builds and runs, and the conformance suite runs against it.
The Arabic and bidirectional work is in progress and is not complete.

## Building

```
cargo build --release
```

Build requirements are the same as Ruffle's; see [README-ruffle.md](README-ruffle.md)
and the [Ruffle wiki](https://github.com/ruffle-rs/ruffle/wiki) for the per-platform
list.

## Licence

Rufur is a derivative work of Ruffle. Ruffle is dual-licensed under MIT or
Apache-2.0, and both licences require the copyright notice and the licence text to be
preserved. This repository therefore keeps [LICENSE.md](LICENSE.md) unmodified, keeps
the copyright notices in the source files, and keeps the notices on any file it
reuses.

Original work: Copyright (c) 2018-2022 Ruffle LLC <ruffle@ruffle.rs> and Ruffle
contributors. Rufur's own changes are offered under the same dual licence.

## Not affiliated

Rufur is not affiliated with, endorsed by, or supported by Adobe, the Ruffle project,
or the Ruffle developers. Flash and Flash Player are trademarks of Adobe.
