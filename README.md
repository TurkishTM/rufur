# Rufur

Rufur is a Flash Player replacement, built from [Ruffle](https://ruffle.rs).

It aims to play SWF content the way the last releases of Adobe Flash Player did,
and to do it properly for Arabic: connected letter forms, correct joining, and
mixed Arabic and Latin text laid out in the right order.

Rufur is a separate project that carries Ruffle's code and its history.
It is not
a GitHub fork of Ruffle, and it is not affiliated with Adobe or with the Ruffle
project.
Ruffle's own README is kept here as
[README-ruffle.md](README-ruffle.md).

## Where it stands

Rufur builds and runs today because Ruffle does.
What is meant to make it
different is not on `master` yet:

- **Arabic shaping.** Arabic letters are drawn in their isolated forms, so words
  do not join.
- **Bidirectional text.** Mixed Arabic and Latin text is laid out in logical
  order rather than by the Unicode bidirectional algorithm.
- **Exporter stage quality.** There is no flag to render at the quality a movie
  asks for, which a pixel comparison against Flash Player needs.

Each of those is tracked in the issue tracker, and [docs/PLAN.md](docs/PLAN.md)
says what order they come in and how each one is proved.

If you want to play Flash content today, Ruffle is the finished player and Rufur
is not yet better than it.
If you want to help build a player that renders Arabic
correctly, this is the place.

## Building

You need the latest stable Rust, and Java on your `PATH` (the build generates the
ActionScript 3 classes).
The per-platform package lists are in
[README-ruffle.md](README-ruffle.md) and the
[Ruffle wiki](https://github.com/ruffle-rs/ruffle/wiki).

```
cargo build --release
cargo run --release --package=ruffle_desktop -- path/to/file.swf
```

The tests, the lints and the other checks CI runs are listed in
[CONTRIBUTING.md](CONTRIBUTING.md).

## The documents

- [docs/PLAN.md](docs/PLAN.md) - what Rufur is for, the phases, and how a change
  is proved.
- [docs/TEAM.md](docs/TEAM.md) - the gate every change passes before it lands.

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
