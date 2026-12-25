# Where text direction is decided, and what a complete fix costs

This note exists because two separate defects were fixed here in December 2026
and a third one is still open. Do not confuse them.

1. The UI asked for an Arabic font by exact family name only, so on a machine
   with a differently named Arabic font every letter was `.notdef`. Fixed in
   `controller.rs`, `register_script_fallback`.
2. `reorder_bidi` reversed the characters of each RTL run and mirrored pairs by
   hand before handing the string to epaint, so harfbuzz joined letters that
   were never adjacent. Fixed in `locale.rs`: runs are emitted in visual order,
   each run keeps its logical character order, and the shaper orders it.
3. Still open: a single string that mixes directions can still place a run
   wrongly. This file is about that one.

## How it works today

`visual_order` (`locale.rs`) decides the drawn order of each line in one pass:
`order_line` walks the line's words, keeps a bracketed group together and emits
them in reading order, and `widen_arabic_word_gaps` restores the Arabic word
gap. No character is reversed and no bracket is mirrored by hand, so every word
reaches the shaper in its own logical character order.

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
