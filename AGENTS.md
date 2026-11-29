# Agents

## The algorithm

All software development in this repo follows **the algorithm** (`.agents/skills/the-algorithm/SKILL.md`): requirements → delete → simplify → accelerate → automate, in that order, closing with the ledger. Load it before any task that changes code, config, tooling or process. It is the outer loop: every other skill runs inside one of its steps.

## Skills

`.agents/skills/` is the source of truth for skills. `.claude/skills/` is an exact copy, because Claude Code reads only that folder. After editing a skill, sync the copy with `rm -rf .claude/skills && cp -r .agents/skills .claude/skills`. CI fails when the two differ.
