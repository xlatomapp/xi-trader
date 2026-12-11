---
template: project-agents
template_version: 2.3.0
template_digest: "bd89549bf0bd53d7e5fc031ffa3196ef63040a3ac425f4d0108b8337e225c8bb"
project_owned: true
---

# Xi Trading development contract

Follow the GetDone 1.1.2 standard profile and pinned composition in `.agent/skills.lock.json`. Start with `.agent/project-context.md`, `.agent/status/project-status.md`, `.agent/current/next-step.md`, and `.agent/invariants.md`. Verify the lock and use the selected workflow before modifying code. Preserve the original LGPL-3.0 license and copyright notices; mark modified files and maintain upstream provenance. No publication, live execution, or upstream GitHub action is authorized by the baseline migration. Do not weaken or delete inherited tests to get a pass. Record actual command results and blockers, and never mark a milestone accepted until every exit criterion passes. Package a verified source archive and continuation records at the end of each iteration.

Upstream engineering guidance is retained in `upstream/reference/AGENTS.md` and `docs/developer_guide/`. Follow relevant coding and safety standards without implying upstream endorsement or running upstream release/synchronization workflows. M0 takes precedence over all new product functionality. The authoritative validation command is `bash scripts/validate-xi-baseline.bash`; the standalone Python static gate does not substitute for compiling and executing the engine.
