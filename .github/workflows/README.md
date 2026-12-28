# Workflows

Continuous integration and release workflows for the repository and its units.

## Contents

- `ci.yml` — rules-corpus and repository checks.
- `release.yml` — release publishing.
- `triage.yml` — issue triage.
- `deploy-landing.yml` — three jobs: `refresh-release-log`
  starts a deploy when release notes are edited, `publish-pages` publishes the built
  landing site to GitHub Pages on every push to `main` touching
  `torviello-landing/**` (live at
  https://evintkoo.github.io/torch-inference/) and after every published
  release, so the release log on the home page is current, and `landing-deploy` runs the
  unit's SSH deploy tooling (`torviello-landing/deploy/deploy.ts`) against
  the Oracle VM with repository secrets (`LANDING_DEPLOY_HOST`,
  `LANDING_DEPLOY_SSH_KEY`) once provisioned — manual dispatch supports
  `deploy` and `rollback` modes. Setup runbook:
  `torviello-landing/deploy/server-setup.md`.

## Validation

Workflow syntax is checked by the repository's workflow linter before merge.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
