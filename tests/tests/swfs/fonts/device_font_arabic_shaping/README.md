# device_font_arabic_shaping

A device-font `TextField` holding Arabic, exercised through both of the paths
that read the layout: `getCharIndexAtPoint`, which reads each character's
bounds, and the caret, which asks the character table which boundary a click is
nearest.

`input.json` clicks the fields one frame at a time, at a point inside each half of
the cells that matter and past both ends of the text, and `Test.as` reports
`selectionBeginIndex` for all four fields on every frame after the first.

## The expected output is not Flash's

Flash Player 32 does not shape Arabic in a classic device-font `TextField`, so it
cannot be the reference for what the caret should do in shaped text. The caret
frames in `output.txt` are this build's own behaviour, blessed from this build
rather than recorded from a player, and they encode a design decision:

- the caret for a position sits on the leading edge of the character that
  follows it, which is its left edge in a left-to-right run and its right edge
  in a right-to-left one;
- a click takes the boundary on the side of the cell it falls on;
- where a character has no width of its own because it was absorbed into a
  ligature, several positions can share one caret, and the one nearest the
  character under the pointer is the answer;
- an edge of a cell is not always a place a caret is drawn, because the
  characters either side of it need not be neighbours in the text, and then the
  nearest caret is the answer - inside the line, not only past its ends.

The width and bounds frames are a different matter: `flash-reference/` holds
the real projector's recording of the same three fields, and it differs from
this file on every Arabic line (20px against 15px), which is the divergence
this change is about. The two sit side by side so a reader can see it.

The trace has one line per frame per field, so a change to any of those
decisions moves a line.
