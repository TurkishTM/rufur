# How Rufur is worked

Rufur is small enough that every change can be checked properly before it lands. This page describes the roles that make that happen, the gate every change passes, and why the gate is not optional.

## The roles

**The build lane.** Takes one item from the backlog, writes the change, runs the tests, and produces the evidence: the commands, the numbers, and the comparison. It works one item at a time and does not move to the next until the current one is proved.

**The red team.** Its only job is to break the work. It re-runs the suite itself rather than trusting the author's numbers, reproduces the bug from scratch rather than from the issue text, and tries the cases the author did not think of. It returns one of two verdicts: PASS, or PASS WITH CHANGES and what the changes are.

**The council.** For decisions with no obvious right answer, such as how to structure a change or which of two fixes to take. It argues the options and picks one, and the pick has to be defensible on evidence rather than on preference.

**The gate watch.** Checks, on a short cycle, that nothing has gone up without the gate, that no lane has gone quiet with work in flight, and that no commit claims something its own evidence does not support.

**The notes keeper.** Maintains `docs/ali-notes.md`, the record of what Ali asked for and when, and `docs/PLAN.md`, this project's plan. It writes only what it can point at.

## The gate

A change passes the gate when both of these are true:

1. **Five rounds.** The author runs the change five times, each round the full suite plus the specific test, and gets the same result every time. A flaky result is a failed round, not a pass.
2. **A red team verdict.** PASS, or PASS WITH CHANGES followed by the changes being made and the red team checking them.

Nothing lands without both. Not a fix that looks obvious, not a one-line change, not documentation of code that was never run.

## Why the gate exists

On the night this project was set up, two pull requests showed exactly what happens without it.

**Seldaek/monolog #2158.** The change throttled a file check from once per record to once per second, which removed a real cost that a user had reported on network filesystems. It looked right, and it turned the project's own test suite red: an existing test asserted that a rotated log file is reopened on the very next record, and any throttle breaks that assertion by construction. The author had run the suite and had not run the test. The red team ran it and found the failure.

**wireservice/csvkit #1431.** The change fixed how input files are read so that a line ending inside a quoted field survives. The project's own suite stayed green, because every test input used line feeds only. But `in2csv`, `csvcut`, `csvsort` and `csvjoin` all started writing an Excel-style carriage-return line ending as two newlines inside a cell, a visible regression in the tool most people point at spreadsheet exports. The red team found it by running the tools on a real file, and it was fixed in the same pull request.

The lesson from both is the same: the author's suite is not evidence that nothing broke, and a green run on inputs that avoid the problem proves nothing about the inputs that hit it. The gate exists because a change is not proved until someone other than its author has tried to break it.

## What a change has to carry

- The commands that were run, and their output.
- A test that fails without the change and passes with it.
- For rendering work, a pixel comparison against Flash Player 32 at a stated quality level.
- Nothing that turns an existing test red.
