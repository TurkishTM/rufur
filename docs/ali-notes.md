# Ali's notes on the Rufur project

A record of what Ali asked for on this project, in the order he asked for it. Kept in English because he asked for his notes to be kept in English, as commits on the repo. All times are Cairo time (EET).

This record began when the project was a Ruffle fork; on 23 December at 04:50 the product became Rufur, and that entry explains it.

This is only a record of his instructions: no plans, no design, no analysis. Where a later instruction changes an earlier one, the earlier entry stays in place and is marked as superseded. Where something he said is ambiguous, it is written here as ambiguous and the question is left open.

## Before the project: ten issues in TurkishTM/ruffle

On 22 December 2026, ten issues were opened in TurkishTM/ruffle on his account, #1 to #10. They are the record of the work as it stood then. On 23 December at 04:40 he pointed to them as the progress file he meant: "I have it on GitHub."

- #1 char_end_pos is indexed by logical position but filled in visual order: getCharBoundaries is wrong for RTL
- #2 DefineFontInfo code table is parsed then dropped, so DefineFont v1 text has no character mapping
- #3 ZWNJ and explicit bidi controls are drawn as .notdef boxes inside Arabic words
- #4 App: the game hangs on the phone build (top priority)
- #5 App: the map area renders black while part of the UI is visible
- #6 App: missing GameBoxEnterFrame class is stubbed
- #7 exporter has no --quality flag, so every pixel comparison against a recorded expectation measures the harness
- #8 Masked gradient text renders banded and vertically offset (MaskTest-2)
- #9 Gradient fill is quantised in device space: step count scales with render size (MaskTest-2)
- #10 Masked text sits about 6 px lower than the reference in MaskTest-2

Issues #4, #5 and #6 are about the game app. On 23 December at 04:43 he said to forget the game (recorded below).

## 22 December 2026, 16:19 - Today is the rest of the Ruffle work

- The rest of the Ruffle work is what he wants today.
- Twenty agents, plus one agent whose job is to wake them.
- All of them work on the same items in the Ruffle task list, and everything they produce goes to a team that tries to break it, in a loop.
- Install Rust on all of them so they can run the tests.
- He asked whether each agent could have 25 agents under it, as separate things.

## 22 December 2026, 16:24 - "Ruffle" means our own Arabic Ruffle

He corrected the agent: Ruffle is ours, the Arabic Ruffle we were working on the day before.

## 22 December 2026, 16:25 to 16:26 - Issues and small PRs on our own repo

- He asked why the agent was not opening issues on our repo and committing to it.
- Make issues and small PRs, and push when the work has passed the five rounds and the red team.

## 22 December 2026, 16:27 - Gemini and DeepSeek work too

Gemini and DeepSeek run with the rest of the team.

## 22 December 2026, 16:29 - Use the API keys in the vault

The API keys are in the vault; use them.

## 22 December 2026, 19:38 (voice note) - Drop the game, stay on Ruffle

"Forget the game I have. I want you to work on Ruffle only."

## 22 December 2026, 20:31 - Save the Ruffle progress in a progress file

- Save all the progress and the analysis on Ruffle in a progress file, so that when we come back to it everything is in order.
- Point all the models, the teams, the council and the API at the diasso scan topic.
- He wants a real experiment that shows what we mean, with a clear screenshot, in a real application.

## 22 December 2026, 23:44 - Upstream Ruffle is dropped; Ruffle now means our fork

"Leave Ruffle alone completely. For us, Ruffle is now the fork we are going to make, our own private copy only."

From this point in these notes, "Ruffle" means our own copy, not upstream Ruffle.

**Superseded on 23 December at 04:50** (see that entry): it is no longer a fork at all, it is a new version under the name rufur.

## 23 December 2026, 03:56 - PRs must pass the five stages with the red team

"The PRs have to pass the five stages with the red team."

## 23 December 2026, 04:38 to 04:40 - Back to Ruffle, and the progress file is on GitHub

- Go back to working on Ruffle. Ruffle is ours.
- There is a progress file: read it, solve the problems, and work with the council, the red team and the five stages.
- The progress file is on his GitHub.

## 23 December 2026, 04:43 (voice note) - A new project: the fork is the product

He said, in substance:

"What game? Focus on what I am telling you. You are going to work on our fork on GitHub; this is a completely new project. Forget the game we were making, forget all of that. Take from it only Ruffle: we are going to modify it. We will add Arabic language support and fix all the problems that were there before. We will make it exactly like Flash Player: we want to solve all of its problems and make it like the latest version of Flash Player."

This supersedes the game work and the earlier framing of the project as an app. From here the project is the fork itself.

## 23 December 2026, 04:44 (voice note) - Open it, work on it, test it

"Yes, open the fork and work on it and test it and everything; I want you to do good work."

## 23 December 2026, 04:45 (voice note) - Commit straight away, and merge the PRs

"Commit right away, and accept the PRs and merge them on Ruffle."

Open question: which PRs he means. Nothing in his messages names them; in context they read as PRs in our own fork. He has not said what to do if the fork has none.

How this was reconciled with the 22 December 16:26 entry (not Ali's words, recorded here so the two entries are not left contradicting each other): the five rounds and the red team still gate everything. What "commit straight away" removes is the wait for approval before work lands, so finished and tested work goes in immediately instead of queuing. "Accept the PRs" was about that workflow, not about a queue of PRs waiting to be merged, and there were none open in the fork when he said it.

## 23 December 2026, 04:45 (voice note) - Flash Player 32 as the reference

"Get Flash Player 32 from the archive site, or download the latest working version of Flash Player, and use it, and look at the comparisons against it on the most popular things that need Flash Player, the things that used to break the old Flash Player and then became fine."

## 23 December 2026, 04:46 - Five stages, the council and the red team

"Work the five stages, the council and the red team."

## 23 December 2026, 04:47 - Keep these notes

"Make an agent that follows this Ruffle work and saves all my notes in English as a commit on the repo."

That is this file. He did not say how often it should be updated; it is updated when he says something new.

## 23 December 2026, 04:48 - Every five minutes, follow every agent

"Give it this job too: every five minutes it follows the work of all the agents, whether the council of all the experts or the red team, and it runs the five stages on every PR."

This is the second job of the agent that keeps these notes. Silence is the normal outcome of a cycle. It reports when a PR is up without the gate, when a lane has gone quiet with work in flight, when an agent claims something its own evidence does not support, and when a Ruffle commit has no test behind it.

## 23 December 2026, 04:50 - Not a fork any more: a new version called rufur

"No, make this not a fork of anyone any more; make it a new version of Ruffle under the name rufur, so that it stands out for its Arabic support and offers the closest alternative to Flash Player."

This supersedes the 22 December 23:44 entry. It is no longer a fork of anyone and no longer our private copy of upstream: it is a new version, named rufur, and what sets it apart is Arabic support and being the closest thing to Flash Player.

How this was settled (not Ali's words, recorded here because the file would otherwise leave it open): a new repository under his account, TurkishTM/ruffle becomes TurkishTM/rufur's source of the code, and TurkishTM/ruffle stays where it is and is not touched. It still holds the ten issues that are the project's record, and deleting a repository is irreversible, so nothing is removed. These notes move to rufur once it exists: a fresh docs/ali-notes.md there carries this whole record forward, and this file gets a closing entry saying where the project went.

## Standing instructions, as they stand now

- The project is a new version of Ruffle called rufur, not a fork of anyone (23 December 04:50, superseding the fork framing of 22 December 23:44). The game is out and upstream Ruffle is out (22 December 19:38 and 23:44, 23 December 04:43).
- Arabic support is first class, every known problem gets fixed, and the fork should be like the latest Flash Player (23 December 04:43).
- Flash Player 32 is the reference to compare against, on the most popular Flash content (23 December 04:45).
- Everything passes the five stages with the red team (22 December 16:26, 23 December 03:56, 04:39, 04:46).
- Issues and small PRs on our own repo, not one large change (22 December 16:25 to 16:26).
- Finished and tested work lands immediately instead of waiting for approval (23 December 04:45). The five rounds and the red team still gate it, as reconciled under that entry.
- Every five minutes this agent follows every agent's work, the council and the red team, and runs the five stages on every PR (23 December 04:48).
- Twenty agents and one waker, Rust on each of them for the tests, and Gemini and DeepSeek also work (22 December 16:19 to 16:29).
- His notes are kept in English in this file, as commits (23 December 04:47).
- Upstream Ruffle is out of scope; the work is Rufur only (23 December 13:33).
- No AI disclosure on anything unless he says so (23 December 13:33), which supersedes the llm label rule of 19 December. A project that requires the disclosure is out; we do not contribute there.

## 23 December 2026, 04:53 - Put the plan and the team file in the new repository

"Right, and upload to the new repository the progress file for the plan we agreed on, and the agent file that has what is running this night." At 04:54 he added: "Deal with it."

The two documents he is asking for are the plan (`docs/PLAN.md`) and the team file (`docs/TEAM.md`).

## 23 December 2026, 13:33 - Forget their Ruffle, focus on Rufur, and no AI disclosure unless he says so

"Forget their Ruffle and stay focused on our Rufur, which is our fork from Ruffle."

So upstream Ruffle is out of scope for the work, not just out of the product. He still describes Rufur as our fork from Ruffle: the code comes from Ruffle, and it is ours, not theirs.

Then, as point (a):

"Do not say about anything that you used AI unless I tell you."

This supersedes the earlier instruction to label the work as LLM-assisted, which he gave on 19 December, before this record began ("do it all with the llm label and follow the template"). From here, nothing we publish carries an AI disclosure unless he says so.

How this was settled on the same day (not Ali's words, recorded because the whole contribution pipeline now runs on it): a project whose own rules require an AI disclosure is out. We do not contribute there at all. His "anything" is read as that, not as "we would disclose if a project forced us": we stay away instead. Two patches were dropped on that basis on 23 December.

## Standing constraint on the name (ours, not his words)

Rufur is a derivative work of Ruffle, which is MIT and Apache-2.0. The licence texts and the copyright notices stay, and the README says what it is based on. Ali agreed to this at 04:52, replying to the proposal: "Yes, that is right, do that." 
