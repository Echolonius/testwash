# CI Drop-In Recipes

Copy-paste starter jobs for running `testwash` on pull/merge requests:

- **GitLab CI:** [`gitlab-ci.yml`](gitlab-ci.yml) (merge into `.gitlab-ci.yml`)
- **CircleCI:** [`circleci-config.yml`](circleci-config.yml) (merge into `.circleci/config.yml`)
- **Buildkite:** [`buildkite-pipeline.yml`](buildkite-pipeline.yml) (merge into `.buildkite/pipeline.yml`)
- **Azure Pipelines:** [`azure-pipelines.yml`](azure-pipelines.yml) (merge into `azure-pipelines.yml`)
- **Bitbucket Pipelines:** [`bitbucket-pipelines.yml`](bitbucket-pipelines.yml) (merge into `bitbucket-pipelines.yml`)
- **Drone CI:** [`drone.yml`](drone.yml) (merge into `.drone.yml`)

For GitHub Actions, see [`../../README.md#github-action--integrations`](../../README.md#github-action--integrations) and [`../github-step-summary.md`](../github-step-summary.md).

## GitLab Code Quality

To publish a [Code Quality report](https://docs.gitlab.com/ci/testing/code_quality/), replace the `script` in [the GitLab job](gitlab-ci.yml) and add the report artifact.

```yaml
  script:
    - git fetch origin "$CI_MERGE_REQUEST_TARGET_BRANCH_NAME"
    - testwash --base FETCH_HEAD --head HEAD --fail-on error --format gitlab-codequality --output gl-code-quality-report.json
  artifacts:
    reports:
      codequality: gl-code-quality-report.json
```

Errors appear as `major` and warnings as `minor`. The job above fails on errors and still produces the report. A clean diff produces `[]`. GitLab compares the report with a baseline from the target branch to show new and resolved findings. The example job runs only in merge request pipelines, so keep a target branch report available for that comparison.
