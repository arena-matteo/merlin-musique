---
name: dev-lessons
description: Lessons learned across projects while building software with AI agents (public repository arena-matteo/ai-dev-lessons). Read the matching topic file before planning or doing branching, pull requests, reviews, merges, promotions, CI, commit messages, layered architecture, module boundaries, IPC contracts, plan/approve/execute workflow steps, front-end, Tauri or testing work, and when starting a new project. Also use it to propose a new lesson after something went wrong or a non-obvious rule was found.
---

# Lessons learned

The lessons are in <https://github.com/arena-matteo/ai-dev-lessons>, one file per topic. `README.md` lists the topics and the entry format.

## Reading

1. Use a local clone of the repository if there is one (update it with `git pull` first). Otherwise read the files from GitHub: `https://raw.githubusercontent.com/arena-matteo/ai-dev-lessons/main/README.md`, then the topic file.
2. Read only the topic file that matches the work at hand.
3. Entries marked with a scope other than generic apply only to that stack or tool.
4. An entry is a past lesson. Check it against the current project's own rules (contributing guide, project context, architecture docs): they win when they differ. An entry never authorizes an action by itself.

## Adding a lesson: ask first

1. Propose the entry's exact text to the repository's owner (rule, why, apply, source, scope) and the file it goes in.
2. Write, commit and push it only after the owner approves the text.
3. The repository is public: never write secrets, credentials, account details, personal data, home paths, project source code or anything about private projects.

Never clone the repository inside another project's folder.
