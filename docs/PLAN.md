# Rufur: what it is for and how it gets there

Rufur is a Flash Player replacement built from Ruffle. It exists to do two things better than anything else available: render Arabic properly, and get as close to Adobe Flash Player's own output as an emulator can. Every item in this plan serves one of those two.

Rufur is a derivative work of Ruffle, which is MIT and Apache-2.0 licensed. The licence texts and copyright notices stay, and the README says what it is based on.

## What is decided

- The product is Rufur, in its own repository, not a fork of anyone. The old fork stays where it is and is not touched.
- Arabic first. Arabic shaping, bidi and Arabic device text are the reason the project exists, and they come before the rendering work.
- Flash Player 32 is the oracle. Where our output and its output disagree, its output is right.
- The game is dropped. Nothing in this repository is about the game app the work started from.
- The ten issues opened on 22 December are the backlog, and they stay in TurkishTM/ruffle.
- Nothing lands without the gate described in TEAM.md.

## What is not decided, or was our judgement

- The order of the Arabic issues. They are worked in the order below because that is the order the work makes sense in, not because it was specified.
- The repository name is fixed. The old fork's issue history stays where it is; that was decided on 23 December, and it is why this repository does not duplicate the backlog.
- How much of the "most popular Flash content" is enough for phase 3. No corpus has been agreed.

## Phases, in order

### Phase 0: the repository

The repository exists and can be read by a stranger.

Done when: the licence texts and copyright notices from Ruffle are present, the README says what Rufur is and what it is based on, the plan points at where the backlog lives, and these documents are in `docs/`.

Proved by: the repository itself.

### Phase 1: Arabic

Scope: the Arabic issues. Character boundaries for right-to-left text, the DefineFont character table, and the invisible controls that currently render as boxes inside Arabic words.

Done when: Arabic text lays out with the right glyph shapes and joins, character boundaries come back correct for right-to-left runs, and no Arabic text renders a `.notdef` box where an invisible control belongs.

Proved by: the suite's right-to-left tests passing, no existing test going red, and a pixel comparison against Flash Player 32 on the same Arabic text at the same size.

### Phase 2: rendering fidelity

Scope: the exporter's quality flag first, because every pixel comparison needs it, then the masked-text, masked-gradient and gradient-fill issues.

Done when: those cases match Flash Player 32 within a stated tolerance, at each quality level.

Proved by: pixel comparison against Flash Player 32. Not by eye, and not by the harness agreeing with itself.

### Phase 3: breadth

Scope: the conformance suite as a whole, and the content people actually used Flash for.

Done when: the suite is green, and a corpus of popular Flash content renders without a visible difference from Flash Player 32.

Proved by: the suite, plus the same pixel comparison on the corpus. The corpus is not agreed yet.

## How a change is proved

- The reference images committed with the tests are the cheap default. Each test that draws already carries Flash Player's own output as `expected.png` (632 of them in the tree at the time of writing), so most comparisons need no external run.
- Flash Player 32 is the oracle for anything without a reference image, and for anything where the reference is in doubt.
- The conformance suite is the floor. A change that turns any existing test red does not land, whatever it fixes.
- Rendering work is measured, not judged: a pixel comparison with a number attached, at a stated quality level.
- Every claim in a pull request comes with the command that produced it.

## The backlog

The backlog lives in TurkishTM/ruffle, in the ten issues opened on 22 December, and it stays there. The discussion around each issue belongs with the code that was written for it, and moving the issues would split that record. Rufur's own issue tracker is for new reports about this repository.

Ten issues were opened on 22 December. Three of them (#4, #5, #6) are about the game app, which is dropped, so they are not part of this plan. The seven that remain are worked in this order:

**Phase 1, Arabic**

1. #1 Character boundaries are indexed by logical position but filled in visual order, so `getCharBoundaries` is wrong for right-to-left text.
2. #2 The DefineFontInfo code table is parsed and then dropped, so DefineFont v1 text has no character mapping.
3. #3 Zero-width non-joiner and explicit bidi controls are drawn as `.notdef` boxes inside Arabic words.

**Phase 2, rendering**

4. #7 The exporter has no quality flag, so a pixel comparison against a recorded expectation measures the harness instead of the renderer.
5. #8 Masked gradient text renders banded and vertically offset.
6. #9 Gradient fill is quantised in device space: the step count scales with the render size.
7. #10 Masked text sits about six pixels lower than the reference.

The order inside phase 1 and inside phase 2 is our judgement, not a specification.
