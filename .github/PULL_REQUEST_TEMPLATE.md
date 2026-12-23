<!--
Read CONTRIBUTING.md first. A pull request without a prior issue is closed
without review, and so is one that was not built and run locally.
-->

## What changed, and why

<!-- One change. If you found something else worth fixing, open an issue for it. -->

Closes #

## How it was tested

<!-- The commands you ran and what they printed. Paste the output, do not describe it. -->

```
cargo nextest run --profile ci --cargo-profile ci --workspace --locked --no-fail-fast -j 4 --features lzma,jpegxr,imgtests
```

<!-- The new test, and the output it gives without the change. A fix needs a test that fails before it. -->

## Platforms

<!-- Name each one you actually ran it on, and say which you did not. -->

- [ ] Linux
- [ ] Windows
- [ ] macOS
- [ ] Web
- [ ] Not platform specific

## Checklist

- [ ] There is an issue for this, and the approach was agreed there.
- [ ] This is one change. No unrelated cleanup, rename or reformatting in the diff.
- [ ] I built it locally and ran the content that shows the problem.
- [ ] I added a test that fails without this change and passes with it.
- [ ] `cargo fmt --all -- --check` passes.
- [ ] `cargo clippy --all --all-features --tests -- -D warnings` passes.
- [ ] `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --all-features` passes.
- [ ] The test suite and the doctests pass with the feature list above.
- [ ] Markdown is formatted (`panache format --check .`) if I touched any.
- [ ] Dependencies are sorted and none are unused, if I touched them.
- [ ] I can explain every line of this diff in my own words.
