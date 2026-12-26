# Where text direction is decided, and what a complete fix costs

This note exists because two separate defects were fixed here in December 2026
and a third one is still open. Do not confuse them.

1. The UI asked for an Arabic font by exact family name only, so on a machine
   with a differently named Arabic font every letter was `.notdef`. Fixed in
   `controller.rs`, `register_script_fallback`.
2. `reorder_bidi` reversed the characters of each RTL run and mirrored pairs by
   hand before handing the string to epaint, so harfbuzz joined letters that
   were never adjacent. Fixed in `locale.rs`: runs are emitted in visual order
   and each run keeps its logical character order, so the shaper joins the
   letters that are adjacent in the string. One part of the old belief survived
   that fix: a bracketed group was still emitted with its marks swapped, on the
   assumption that epaint would mirror the pair back. It does not, so that was
   wrong too, and it is corrected in the section below.
3. Still open: a single string that mixes directions can still place a run
   wrongly. This file is about that one.

## How it works today

`visual_order` (`locale.rs`) decides the drawn order of each line in one pass:
`order_line` walks the line's words, keeps a bracketed group together and emits
them in reading order, and `widen_arabic_word_gaps` restores the Arabic word
gap. Nothing is reversed inside a token: every word reaches the shaper in its
own logical character order. A bracketed group is emitted opening mark, group,
closing mark, because epaint does not mirror anything and the string has to
arrive in the order a reader meets it. An earlier version of this file claimed
the marks were emitted in mirrored order on purpose, on the belief that epaint
would reorder and mirror them back; it does neither, so that emission drew the
pair backwards.

A mark with no partner is the one thing here that is mirrored rather than
ordered. UAX #9 L4 draws a character as its mirror image when its resolved
direction is right to left, and a lone mark has no position to carry that job,
so its shape has to. `mirror_lone_marks` resolves the direction the way N1 and
N2 collapse for a right-to-left paragraph - left to right only when the nearest
strong characters on both sides are left to right - and swaps the shape of an
unpaired round bracket or guillemet that resolves right to left. Both
neighbours are read from the logical line, because the atoms are emitted in
reverse and the character before a mark in the output is the one that follows
it in the text.

epaint then lays the result out as **one harfbuzz buffer per text job**:
`epaint/src/text/text_layout.rs:1663` calls `buffer.guess_segment_properties()`,
which takes the direction from the text it is given. There is no bidi pass in
epaint, so the whole job is shaped in one direction.

For a single-direction run that is exactly right, which is why the About dialog
and the file dialog now read correctly. For a job whose runs disagree it is
wrong twice over: the glyphs of the minority run come out in the wrong order,
and an Arabic run shaped as LTR loses the joining context at its boundary.

Most of the desktop UI escapes this by accident: egui gives each label and each
value its own text job, so each gets its own buffer. Anything that builds one
string out of an Arabic label and a Latin value will not.

## Known gaps in the ordering that ships today

None of these is fixed, and nothing above should be read as saying otherwise.

- `[ ]` and `{ }` are not treated as pairs. The closing half of either is read
  as trailing punctuation of the token before it, so the pair comes apart and
  both halves keep their logical sides: `مرتفع [GPU]` draws as
  `][GPU مرتفع`. Round brackets and guillemets are paired and keep their
  logical sides; these two are not paired at all, and a lone one is not
  mirrored either, since this ordering does not pair them.
- Nested parentheses are right when the inner pair is spaced away from the word
  before it, and still wrong when it shares a token with it. Spaced, at two and
  three levels: `نص (مثل (GPU)) آخر` draws as `آخر ((GPU) مثل) نص`,
  `نص (مثل (GPU) آخر) ثم` as `ثم (آخر (GPU) مثل) نص`, and `نص (a (b (c))) آخر`
  as `آخر (((c) b) a) نص`. The first of those was checked against Chrome, which
  draws the same string. Unspaced, `نص (a(b)) آخر` draws as `آخر ()a(b) نص`:
  the inner pair sits inside the same token as `a`, and `parse_atoms` only looks
  at the start of a token for an opening bracket, so it is never seen. The
  spaced form of the same line, `نص (a (b)) آخر`, draws as `آخر ((b) a) نص`,
  which is what the unspaced form has to produce.
  `locale::rtl_text_tests::known_gap_nested_group_without_spaces` is marked
  ignored and asserts the string above, so it starts passing when `parse_atoms`
  learns to see the inner pair.
- `visual_order` no longer takes the locale, and the job-level fix below needs
  it again: a job's base direction comes from the locale the job is drawn in,
  not from the content of the string. The parameter was removed because
  nothing read it, not because passing it was a mistake.

## What a complete fix needs

Split at the job level, not in `locale.rs`. In `epaint/src/text/text_layout.rs`,
before the buffer is created:

- run a bidi pass over the job's text with the job's base direction and get
  `visual_runs`;
- create one harfbuzz buffer per run, set its direction from the run's level,
  and shape each separately;
- concatenate the shaped runs in visual order, carrying the pen advance across
  the boundary and keeping each run's glyph-to-cluster mapping so cursors and
  selection still resolve to byte offsets in the original string.

## What that costs

- epaint gains a `unicode-bidi` dependency. That is small, and it would be the
  only copy in the tree now that the desktop's own ordering needs none.
- The real cost is `Galley`. A `Row` currently assumes one shaping pass and one
  ordered glyph list, and everything downstream assumes glyph order maps onto
  byte order in a single string: row breaking and justification, `CCursor` and
  `PCursor` mapping, text selection, and the interaction code in egui that turns
  a click position into a character index. Per-run buffers mean a row has to
  carry a list of runs, and every cursor conversion has to translate between a
  logical byte offset and a (run, glyph) pair.
- That touches `Galley`, `Row`, `layout`, `cursor` and `text_selection`, in
  epaint and egui both. It is not a patch, it is a small project, and it should
  go upstream rather than into a fork.

## The cheaper path, if the UI only ever needs single-line labels

Keep one buffer per job and have the caller emit one text shape per bidi run,
placing them left to right itself. That is enough for the desktop's labels and
dialogs, needs no change to epaint, and fails as soon as text has to wrap across
a run boundary. If the UI grows anything that wraps mixed text, take the real
fix instead.
