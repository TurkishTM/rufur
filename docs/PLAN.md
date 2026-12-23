# Rufur: what it is for and how it gets there

Rufur is a Flash Player replacement built from Ruffle.
It exists to do two things better than anything else available: render Arabic
properly, and get as close to Adobe Flash Player's own output as an emulator can.
Every item in this plan serves one of those two.

Rufur is a derivative work of Ruffle, which is MIT and Apache-2.0 licensed.
The licence texts and copyright notices stay, and the README says what it is
based on.

## What is decided

- Arabic first.
  Arabic shaping, bidi and Arabic device text are the reason the project exists,
  and they come before the rendering work.
- Flash Player 32 is the oracle.
  Where our output and its output disagree, its output is right.
- One change at a time, each proved before the next one starts.
- The backlog is this repository's issue tracker.

## What is not decided

- How much of the "most popular Flash content" is enough for phase 3.
  No corpus has been agreed.
- The order inside phase 1 and inside phase 2.
  It is the order the work makes sense in, not something that was specified.

## Phases, in order

### Phase 0: the repository

Done when: the licence texts and copyright notices from Ruffle are present, the
README says what Rufur is and what it is based on, and these documents are in
`docs/`.

Proved by: the repository itself.

### Phase 1: Arabic

Scope: shaping and joining, character boundaries for right-to-left text, the
DefineFont character table, and the invisible controls that currently render as
boxes inside Arabic words.

Done when: Arabic text lays out with the right glyph shapes and joins, character
boundaries come back correct for right-to-left runs, and no Arabic text renders a
`.notdef` box where an invisible control belongs.

Proved by: the right-to-left fixtures this phase adds passing, no existing test
going red, and a pixel comparison against Flash Player 32 on the same Arabic text
at the same size.

### Phase 2: rendering fidelity

Scope: the exporter's quality flag first, because every pixel comparison needs it,
then the masked-text, masked-gradient and gradient-fill cases.

Done when: those cases match Flash Player 32 within a stated tolerance, at each
quality level.

Proved by: pixel comparison against Flash Player 32.
Not by eye, and not by the harness agreeing with itself.

### Phase 3: breadth

Scope: the conformance suite as a whole, and the content people actually used
Flash for.

Done when: the suite is green, and a corpus of popular Flash content renders
without a visible difference from Flash Player 32.

Proved by: the suite, plus the same pixel comparison on the corpus.
The corpus is not agreed yet.

## How a change is proved

- The reference images committed with the tests are the cheap default.
  Each test that draws already carries Flash Player's own output as
  `expected.png` (632 of them in the tree at the time of writing), so most
  comparisons need no external run.
- Flash Player 32 is the oracle for anything without a reference image, and for
  anything where the reference is in doubt.
- The conformance suite is the floor.
  A change that turns any existing test red does not land, whatever it fixes.
- Rendering work is measured, not judged: a pixel comparison with a number
  attached, at a stated quality level.
- Every claim in a pull request comes with the command that produced it.
