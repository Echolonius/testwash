# Drop-in `GITHUB_STEP_SUMMARY` Recipe

Add this single step to an **existing** test job to publish a `testwash` Markdown report directly into the GitHub Actions run summary—no separate workflow file and no extra `permissions:` block (`pull-requests: write` or `security-events: write`) required.

## Prerequisites

Make sure the job's existing checkout step fetches full history so `testwash` can diff the PR base commit against `HEAD`:

```yaml
- uses: actions/checkout@v4
  with:
    fetch-depth: 0
```

## Single-Step Snippet

```yaml
- name: Publish testwash summary
  if: always() && github.event_name == 'pull_request'
  env:
    BASE_SHA: ${{ github.event.pull_request.base.sha }}
    HEAD_SHA: ${{ github.event.pull_request.head.sha }}
  run: |
    testwash --base "$BASE_SHA" --head "$HEAD_SHA" \
      --format markdown --fail-on never >> "$GITHUB_STEP_SUMMARY"
```

*(If `testwash` is not already installed on the runner, install it in an earlier step or build it with `cargo install --locked --git https://github.com/Echolonius/testwash`.)*

## Advisory vs. Blocking Toggle

| Mode | Flag | Behavior |
| :--- | :--- | :--- |
| Advisory (report only) | `--fail-on never` | Always writes the summary and exits `0` |
| Blocking (PR gate) | `--fail-on error` | Writes the summary and fails the job on error-level findings |

## What Renders in the Job Summary

When findings exist, `--format markdown` writes a scannable **outcome inventory summary header** (`**Test changes by outcome:** ...`, added in #98) directly above the per-finding table:

```markdown
### testwash: 2 finding(s) (1 error(s), 1 warning(s))

**Test changes by outcome:** ...

| Level | Rule | Location | Message |
| --- | --- | --- | --- |
...
```

When zero findings are reported, it renders `### testwash: clean` with the scanned file count.
