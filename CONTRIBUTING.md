# Contributing to Rufur

This is not a wish list.
It is what a change has to meet to be reviewed at all.
Read it before you open anything, and expect every point to be applied.

## Talk before you build

Open an issue first.
Say what is wrong or missing, how to reproduce it, and on
which platform.
Agree the approach in the issue before you write code.

A pull request that arrives without a prior issue is closed without review.

## What belongs here

- Rendering or behaviour that differs from Adobe Flash Player 32.
- Arabic: shaping, joining, character boundaries, and bidirectional layout.
- Rendering fidelity: masked text, gradients, stage quality.
- The exporter, the test suite, and these documents.

## What does not belong here

- Ruffle's own bugs and feature requests.
  They go to the Ruffle project, not
  here, and Rufur's tracker is not a second queue for them.
- The application work that predates this repository.
  It is not part of Rufur,
  none of it is in this tree, and it is not open to contributions.
- Anything that requires decompiling Flash Player, Adobe Animate or similar.
  The
  rule Ruffle states applies here too: a change has to come from observed
  behaviour or from a licence-compatible source, and it has to be re-licensable
  under MIT or Apache-2.0.

## One change per pull request

One issue, one change, one pull request.
Unrelated cleanups, renames,
reformatting, or a dependency bump riding along with a fix are rejected.
If you
find something else worth fixing on the way, open another issue.

## Tests are not optional

- A bug fix comes with a test that fails without the change and passes with it.
- A feature comes with tests for the behaviour it adds.
- Rendering work comes with a visual fixture: a `{name}.expected.png` produced
  by Flash Player 32, at a stated quality level, with the comparison written
  down.

A pull request without tests is not reviewed.

## Build it and run it before you send it

A pull request that has not been built and run locally is closed.
Building is
covered in the [README](README.md); the short version:

```
cargo build --release
cargo run --release --package=ruffle_desktop -- path/to/file.swf
```

Run the SWF that reproduces your issue, not only the test suite.

## The checks CI runs

Every one of these has to pass, and you can run all of them yourself first.
On
Linux, add `,freetype` to the feature list.

```
cargo fmt --all -- --check
cargo clippy --all --all-features --tests -- -D warnings
cargo clippy --all --all-features -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --all-features

cargo nextest run --profile ci --cargo-profile ci --workspace --locked \
    --no-fail-fast -j 4 --features lzma,jpegxr,imgtests
cargo test --doc --profile ci --workspace --locked --no-fail-fast -j 4 \
    --features lzma,jpegxr,imgtests

cd fuzz/
cargo fmt --all -- --check
cargo clippy --all -- -D warnings
cd ..
```

`cargo nextest` is installed with `cargo install cargo-nextest --locked`.
If you
touched Markdown, run `panache format --check .` (panache 3.20.0).
If you touched
dependencies, run `cargo sort --workspace --grouped --check --no-format . fuzz`,
`cargo machete`, and `cargo deny check`.

Changes to Markdown only do not run the Rust jobs; the workflow skips them.
That
is not permission to leave the prose unformatted.

## What goes in the description

- What changed, and why.
- The issue it closes.
- The commands you ran, and their output.
- The platforms you ran them on, named: Linux, Windows, macOS, and the
  architecture.
- What you did not test.

A description that does not say how the change was verified is sent back.

## Review

You answer for the diff.
Maintainers may ask about any part of it, and the person
who opened the change answers in their own words.
If you cannot explain a line,
take it out.
Reviews are answered by the person who opened the change.

A review can take a while.
One polite reminder after a week of silence is fine; a
comment every day is not.

## Large changes

A refactor that touches a lot of code needs a discussion and usually a sequence
of small merged changes first.
Nothing lands as one large change that nobody has
run.

## Closing

Maintainers close anything that does not meet these requirements, without a long
explanation.
That applies to a change that was never discussed, a change with no
test, a change that was not built, and a change nobody can explain.

## Commits

Start the subject with the area it touches: `core:`, `render:`, `exporter:`,
`tests:`, `docs:`, `ci:`.
Keep it to one sentence.

## Licence

By contributing, you offer your contribution under MIT or Apache-2.0, the same as
the rest of the project.
Keep the existing copyright headers on files you touch,
and add one to a file you create.
