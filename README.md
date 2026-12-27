![Rufur](docs/images/rufur-header.png)

# Rufur

Rufur is a Flash Player replacement, built from [Ruffle](https://ruffle.rs).

It aims to play SWF content the way the last releases of Adobe Flash Player did,
and to do it properly for Arabic: connected letter forms, correct joining, and
mixed Arabic and Latin text laid out in the right order.

Rufur is a separate project that carries Ruffle's code and its history.
It is not
a GitHub fork of Ruffle, and it is not affiliated with Adobe or with the Ruffle
project.

## Where it stands

Rufur builds and runs today because Ruffle does. This section is kept current.

### In progress

- Desktop right-to-left text and dialogs (#64): patch ready, unmerged, on the
 owner's decision.

### What has landed

- Arabic shaping: joined letter forms for device-font text, from the Unicode
 ArabicShaping tables (#11).
- Right-to-left text in the desktop UI: each run keeps its logical letter order
 and the shaper orders it, and the caret follows the character's own bidi level
 (#46, #71). The Unicode bidirectional algorithm is not in the tree; #12 tracks
 that.
- Control characters draw nothing on the device-font path, with joining
 preserved (#70), and the caret direction follows embedded-font drawing (#71).
- Control characters draw nothing on the embedded-font path either: the six
 formatting controls are skipped before they reach the font, so the text keeps
 its 90 px width instead of 120 px (#73). A fixture fails without the fix, and a
 unit test pins the measured width.
- The rustfmt repair that lets the lint job run on master again.

If you want to play Flash content today, Ruffle is the finished player and Rufur
is not yet better than it.

## Building

You need the latest stable Rust, and Java on your `PATH` (the build generates the
ActionScript 3 classes).
The per-platform package lists are in the
[Ruffle wiki](https://github.com/ruffle-rs/ruffle/wiki).

```
cargo build --release
cargo run --release --package=ruffle_desktop -- path/to/file.swf
```

The tests, the lints and the other checks CI runs are listed in
[CONTRIBUTING.md](CONTRIBUTING.md).

## The documents

- [CONTRIBUTING.md](CONTRIBUTING.md) - the gate every change passes before it lands.

## Issues and contributions

Reports and proposals both start in the issue tracker: pick the form that fits and
fill in every field.
Nothing goes straight to a pull request.

Read [CONTRIBUTING.md](CONTRIBUTING.md) first.
The bar is high on purpose: a
change is discussed before it is written, tested, built locally, and explained by
the person who opened it.
A pull request that does not meet those requirements is
closed.

## Licence

Rufur is a derivative work of Ruffle.
Ruffle is dual-licensed under MIT or
Apache-2.0, and both licences require the copyright notice and the licence text to
be preserved.
This repository keeps [LICENSE.md](LICENSE.md) unmodified, keeps the
copyright notices in the source files, and keeps the notices on any file it
reuses.

Original work: Copyright (c) 2018-2022 Ruffle LLC <ruffle@ruffle.rs> and Ruffle
contributors.
Rufur's own changes are offered under the same dual licence.

Flash and Flash Player are trademarks of Adobe.
Rufur is not affiliated with,
endorsed by, or supported by Adobe, the Ruffle project, or the Ruffle developers.
