# How Rufur is worked

Rufur is small enough that every change can be checked properly before it lands.
This page describes the gate a change passes, and why the gate is not optional.

## The gate

A change passes when both of these are true:

1. **Five rounds.** The author runs the change five times, each round the full
   suite plus the specific test, and gets the same result every time.
   A flaky
   result is a failed round, not a pass.
2. **A second pair of eyes.** Someone who did not write the change re-runs the
   suite themselves rather than trusting the author's numbers, reproduces the
   problem from scratch rather than from the issue text, and tries the cases the
   author did not think of.
   They return PASS, or PASS WITH CHANGES and what the
   changes are.

Nothing lands without both.
Not a fix that looks obvious, not a one-line change, not documentation of code
that was never run.

## The five stages

The gate is five stages, named here so a change can be walked through them in
order.
The five rounds and the second pair of eyes above are stages 3 and 5; nothing
here replaces them.

1. **Prove it** - reproduce the defect or show the gap, with evidence, before any
   code changes.
   The author does this.
2. **Fix it** - the smallest change that closes it and touches nothing unrelated.
   The author writes it.
3. **Test it** - run it the way a user would, on a real machine, not only under
   the test harness, with a test that fails before the change and passes after.
   The author runs it, and this is the
   round repeated five times.
4. **Break it** - try to break your own change: security, inputs it does not
   cover, what it could regress.
   The author does this before asking anyone
   else.
5. **Red team** - the second pair of eyes, someone who did not write the change,
   re-running everything and returning PASS or PASS WITH CHANGES.
   A reviewer who
   did not write the change runs it.

## Why the gate exists

Two things go wrong often enough to design around:

- A change that looks obviously right can turn an existing test red, because the
  author ran the suite and not the test that asserts the old behaviour.
- A green suite proves nothing about the inputs it does not use.
  If every test
  input avoids the case that breaks, the case is still broken.

The gate exists because a change is not proved until someone other than its
author has tried to break it.

## What a change has to carry

- The commands that were run, and their output.
- A test that fails without the change and passes with it.
- For rendering work, a pixel comparison against Flash Player 32 at a stated
  quality level.
- Nothing that turns an existing test red.
- For a change that lands on `master` without a pull request, the commit message
  names who reviewed it and what they returned.
  That is the second pair of eyes, put
  where the merge happens, because a direct merge leaves no other record of it.
- Markdown formatted by the repository's own formatter, run inside the
  repository.
  `panache` reads `panache.toml` only when it runs from the
  repository root, so formatting a file somewhere else silently uses its defaults
  and leaves a file that fails the check.
