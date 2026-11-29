---
name: the-algorithm
description: The algorithm, the mandatory five-step order for all software development in this repo (requirements, delete, simplify, accelerate, automate), and the outer loop every other skill runs inside. Use before building, changing, fixing, refactoring or planning any code, feature, tooling or process.
---

# The algorithm

All software work in this repo runs through **the algorithm**: five steps, in order, each closed before the next opens. It is the outer loop. Every other skill is a tool used _inside_ one of its steps.

The order is the point. The classic failure is running it backwards: automating, then accelerating, then optimizing a part that should have been deleted. Whenever you find yourself in a later step with an earlier one still open, go back to the earlier step.

## 1. Make the requirements less dumb

Write each requirement as one line: **what**, **owner**, **why**.

- The owner is a named person: the user who asked, or the author of the issue. Requirements owned by "the team", "best practice", "the framework" or "we'll need it later" have no owner. Take an ownerless requirement to the user as a question.
- Treat every requirement as partly wrong, including the user's and your own. Give requirements from smart people the hardest look, because they get questioned least.
- Give each a verdict: **kept**, **shrunk** or **dropped**. Correctness, security, the law and physics are constraints. Everything else is a recommendation.
- To shrink or drop someone's requirement, propose it to its owner with the reason. The owner decides.

**Done when** every requirement has an owner, a why and a verdict.

## 2. Delete the part or process

Remove before you add. Candidates: code paths, files, features, flags, config, dependencies, layers of abstraction, tests that assert nothing, docs that restate the code, process steps, and parts of your own plan.

- The best part is no part. The best code is no code.
- Delete aggressively. Aim to add back about 10% of what you delete. If nothing ever comes back, you are deleting too little.
- Inside the task's scope, delete. Outside it, list the deletion as a **proposal** for the owner.

**Done when** you have a deletion list: what went, and for every candidate you kept, the step-1 requirement that saves it.

## 3. Simplify and optimize

Design and build only what survived steps 1 and 2.

- Use the fewest parts, concepts and moving pieces. Reuse what already exists before you create something new. Inline before you abstract. Give each job one obvious way.
- Spend optimization effort only on parts that survived deletion.

**Done when** every new part traces to a step-1 requirement and no simpler version would meet those requirements.

## 4. Accelerate cycle time

Shorten the loop: running tests, building, getting feedback from the running app, review, deploy.

- Speed up only a loop that survived steps 1 to 3 and is slow enough to matter. A process that should not exist goes back to step 2.
- Measure the loop before and after.

**Done when** each loop you sped up has a before → after number, or you have recorded why no loop needed it.

## 5. Automate

Last: scripts, CI, hooks, code generation, scheduled jobs.

- Automate only a manual process that has already worked and survived steps 1 to 4. Automation freezes a process in place, so freeze only the right one.

**Done when** each automation replaces a manual step that already worked, or you have recorded why nothing needed automating.

## Orchestration

- Every task enters at step 1, bug fixes included: the bug report is the requirement.
- Other skills run inside the step they serve. Requirements: grilling, research, specs, domain modeling. Delete: tech-debt and architecture reviews. Simplify: design, prototyping, TDD, implementation, debugging. Accelerate: feedback loops, profiling. Automate: CI, hooks, deploy checklists. Code review checks the ledger as well as the code.
- When you delegate to a subagent, pass it the requirements with their owners and name the step it works in. Its report feeds your ledger.
- Going backwards is always allowed. When new information changes a requirement, return to step 1. Skipping forward is never allowed.

## Scale

Run all five steps on every task. Scale how deep each step goes, never how many steps you run. A typo fix takes one line per step. A new system gets a written list of requirements and a real hunt for deletions.

## The ledger

End every piece of work (final reply, PR description, and the commit message of any non-trivial commit) with the ledger:

```
The algorithm
1. Requirements: <requirement> | <owner> | <kept|shrunk|dropped>
2. Deleted: <what>  (added back: <what, why>)
3. Simplified: <what was built, and what got simpler>
4. Accelerated: <loop, before → after> | n/a: <why>
5. Automated: <what> | n/a: <why>
Proposed: <deletions or requirement changes awaiting their owner>  (omit when none)
```

CI fails any PR whose description lacks a filled-in ledger. Check yours before opening the PR: `.agents/skills/the-algorithm/check-ledger.sh < description.md`.
