# Filing tickets

How to turn findings or a plan into GitHub issues that an agent can pick up. File tickets only when a person asked for them or approved the list.

The order matters: a ticket labeled `ready for agent` can be picked up at once, so nothing is marked ready until every ticket and every dependency is in place.

## 1. File all tickets

- Search open and closed issues first (`gh issue list --state all --search ..`). Do not reopen a decision an earlier issue made; link it.
- One ticket is one thing that one PR can do. Two unrelated fixes are two tickets, however small.
- For more than a few related tickets, file an epic first (label `epic`), with the goal, the ticket list and the decisions made. Its tickets are its sub-issues.
- Label by kind: `bug`, `enhancement`, `performance`, `tech-debt` or `documentation`. Do not add `ready for agent` yet.
- The title states the problem or the result, starting with the widget where there is one.
- The body stands on its own, because the agent that picks it up has not seen your conversation:
  - **Problem:** what is wrong and why it matters, with any decision a person already made.
  - **Evidence:** the commit, the file and function names (line numbers go stale), and whether you reproduced it, read it in the source or infer it.
  - **Done when:** a checklist that can be verified, naming the tests, the docs and what is out of scope.

## 2. Add the dependencies

Do this once all tickets exist, so every number is known. Use GitHub's own relations, not only text in the body. Both calls take the issue's `id`, not its number:

```sh
gh api repos/rinde/bevy_pluim/issues/NUMBER --jq .id
gh api -X POST repos/rinde/bevy_pluim/issues/EPIC/sub_issues -F sub_issue_id=ID
gh api -X POST repos/rinde/bevy_pluim/issues/BLOCKED/dependencies/blocked_by -F issue_id=BLOCKER_ID
```

A ticket is blocked by another when it needs its result, or when both rewrite the same code and one order is clearly better. Do not add a relation only because two tickets touch the same file. Read the relations back and check that they match the plan.

## 3. Mark them ready

Only when steps 1 and 2 are done for the whole set:

1. Add each ticket to the [Rails project](https://github.com/users/rinde/projects/2) with the status `Ready`, the board's "todo":
   `gh project item-add 2 --owner rinde --url ISSUE_URL`, then `gh project item-edit` with the ids from `gh project field-list 2 --owner rinde --format json`.
2. Add the label `ready for agent`. A blocked ticket gets it too; its `blocked by` relation says that it has to wait.

Leave these out:

- An epic is never `ready for agent`: it has no code of its own.
- A ticket with an open question gets `Needs refinement` instead, with the question in the body.
- A ticket that only a person can do gets `needs human` instead. If an agent can do the work but a person has to check it, add `require-human-review` next to `ready for agent`.
