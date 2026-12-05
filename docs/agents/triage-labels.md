# Triage Labels

The skills speak in terms of five canonical triage roles. This file maps those roles to the actual label strings used in this repo's issue tracker.

| Label in mattpocock/skills | Label in our tracker | Meaning                                  |
| -------------------------- | -------------------- | ---------------------------------------- |
| `needs-triage`             | `needs-triage`       | Maintainer needs to evaluate this issue  |
| `needs-info`               | `needs-info`         | Waiting on reporter for more information |
| `ready-for-agent`          | `ready-for-agent`    | Fully specified, ready for an AFK agent  |
| `ready-for-human`          | `ready-for-human`    | Requires human implementation            |
| `wontfix`                  | `wontfix`            | Will not be actioned                     |

When a skill mentions a role (e.g. "apply the AFK-ready triage label"), use the corresponding label string from this table.

Edit the right-hand column to match whatever vocabulary you actually use.

## Other labels

Beyond the triage roles above, the tracker also uses:

| Label                                                   | Meaning                         | Use for                                      |
| ------------------------------------------------------- | ------------------------------- | -------------------------------------------- |
| `bug`                                                   | Something isn't working         | Functional defects                           |
| `enhancement`                                           | New feature or request          | User-facing additions                        |
| `chore`                                                 | Build, lint, deps, CI           | Tooling work with no user-facing change      |
| `tech-debt`                                             | Refactor, no user-facing change | Internal restructuring, testability, cleanup |
| `spec`                                                  | A spec, parent of its tickets   | Issues broken down with `/to-tickets`        |
| `priority: high` / `priority: medium` / `priority: low` | Priority tier                   | Any issue needing a priority signal          |

A `spec` is never worked on directly, so it never carries `ready-for-agent`; its tickets do.

In addition to the above custom labels, the standard GitHub labels are also present.
