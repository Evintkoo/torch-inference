<div align="center">

# Torviello

**The execution layer for AI.**
An inference engine that runs on your own hardware, from a laptop to a server.

[Website](https://evintkoo.github.io/torch-inference/) ·
[Docs](https://evintkoo.github.io/torch-inference/docs/) ·
[Benchmark](https://evintkoo.github.io/torch-inference/benchmark/) ·
[Releases](https://github.com/Evintkoo/torch-inference/releases) ·
[Contributing](CONTRIBUTING.md)

</div>

---

## Try image models on your own computer

Torviello Serve is one download with a page in your browser: pick a model, drop a
photo, see what is in it. It is part of the releases from version 1.4.0 on; until
1.4.0 is on the [releases page](https://github.com/Evintkoo/torch-inference/releases),
there is nothing to download. How to install it and what it does not do yet:
[install guide](torviello-docs/docs/INSTALL.md#torviello-serve).

## Quick start: the engine

Download the engine for your platform from the [latest release](https://github.com/Evintkoo/torch-inference/releases/latest), check it, and run it.

| Platform | Package |
|---|---|
| macOS, Apple silicon | `torviello-engine-macos-arm64.tar.gz` |
| Linux, x86_64 | `torviello-engine-linux-x86_64.tar.gz` |
| Windows, x86_64 | `torviello-engine-windows-x86_64.msi` |

```sh
curl -LO https://github.com/Evintkoo/torch-inference/releases/latest/download/torviello-engine-macos-arm64.tar.gz
tar -xzf torviello-engine-macos-arm64.tar.gz && cd share/torviello
../../bin/torviello-engine
```

The engine listens on `127.0.0.1:8000`. Check it with `curl http://127.0.0.1:8000/health/live`.
Checksums, the macOS Gatekeeper note and the health checks are in the [install guide](torviello-docs/docs/INSTALL.md).

> The engine is a single CPU binary with no libtorch; it loads the `reference` model format, and TorchScript or ONNX models need that backend compiled in (see the install guide). Only the macOS bundle has been started on a clean host so far; the Linux and Windows bundles are built and manifest-verified.

## Status

This repository holds the product units, the requirements, the normative engineering rules and a buildable scaffold. A directory, requirement, rule or scaffold does not by itself establish product implementation or conformance.

- Benchmark numbers on the site are **local-only** results, not a competitive claim. The goal of being the fastest and lightest engine is earned, not asserted: [RP-016 to RP-017](torviello-enforcer/requirements/runtime-and-platform.md) require a pinned competitor set, identical hardware, one harness and published evidence, and [PERF-06](torviello-enforcer/performance/rules/06-competitive-performance-and-footprint.md) governs the claim. [OD-005 to OD-006](torviello-enforcer/requirements/open-decisions.md) must be resolved before any public "fastest" or "lightest" statement.
- No SBOM, provenance attestation or release decision is recorded for the scaffold beyond what the release workflow produces. Passing structural and scaffold tests is not product conformance.
- The rule corpus has a structural audit in the [assurance register](torviello-enforcer/governance/assurance-register.md). It covers document structure, stable IDs, requirement mappings and local links, not legal, operational or human-procedure conformance.

## Repository map

| Unit | What it holds |
|---|---|
| [`torviello-engine/`](torviello-engine/) | Core inference runtime. *Inference built for AI-native systems.* |
| [`torviello-serve/`](torviello-serve/) | Model serving layer |
| [`torviello-bench/`](torviello-bench/) | Benchmark harnesses and performance evidence |
| [`torviello-landing/`](torviello-landing/web/) | Public landing page and benchmark page |
| [`torviello-docs/`](torviello-docs/docs/) | Documentation, rendered into the site |
| [`torviello-design/`](torviello-design/) | Brand identity, design tokens, UI components |
| [`torviello-media/`](torviello-media/) | Product demo and marketing video |
| [`torviello-cloud/`](torviello-cloud/) | Reserved shape for a managed offering; not implemented |
| [`torviello-roles/`](torviello-roles/README.md) | Role contracts and the ticket store; tracked work starts here |
| [`torviello-skills/`](torviello-skills/) | Tested agent skills, registered by symlinks in `.claude/skills/` |
| [`torviello-enforcer/`](torviello-enforcer/README.md) | Normative rules, enforcement tests and governance |

Each unit has the same lifecycle shape (`domain/`, `specifications/`, `contracts/`, `src/`, `tests/`, `evaluations/`) with a `README.md` and `AGENTS.md` in every directory. Every unit is packageable as an independent, versioned artifact under [GOV-12](torviello-enforcer/governance/rules/12-independent-unit-packaging.md): manifests, versions and build commands live inside the unit, never at the root.

<details>
<summary><strong>Root hygiene: where each artifact lives</strong></summary>

The repository root stays clean. Its committed file set is fixed: license and legal files, `AGENTS.md`, `README.md`, `CODEOWNERS`, `CONTRIBUTING.md`, `SECURITY.md`, `NOTICE`, `justfile`, build manifests and lockfiles, tool configs, and dotfiles. Nothing else is created at the root.

| Artifact | Home |
|---|---|
| Product demo, marketing video, brand media | `torviello-media/` |
| Brand identity, design tokens, UI components, visual assets | `torviello-design/` |
| Documentation site content | `torviello-docs/` |
| Landing page and marketing site content | `torviello-landing/` |
| Benchmark harnesses and performance evidence | `torviello-bench/` |
| Inference runtime and serving work | `torviello-engine/`, `torviello-serve/` |
| Role contracts and tickets | `torviello-roles/` |
| Agent skills | `torviello-skills/` (symlinks in `.claude/skills/`, GOV-12.06) |
| Deployment and operations artifacts (images, compose or deploy manifests, runtime configuration, dashboards, packaged outputs) | the owning unit, never the root |

If no unit owns an artifact, record an owner decision on a ticket before creating a home for it; the root is never the default. The legacy root directories were consolidated into their units (`monitoring/` into `torviello-serve/`, `benchmarks/` into `torviello-bench/`, `web/` into `torviello-landing/`, `models/`, `config/`, `containers/`, `packaging/` and `services/` into `torviello-engine/`, `docs/` into [`torviello-docs/docs/`](torviello-docs/docs/), and policies and evidence records into [`torviello-enforcer/governance/`](torviello-enforcer/governance/)). What remains at the root is the fixed file set, the product units, the normative layer (`torviello-enforcer/`, `requirements/`), the named `canvas/` blueprint exception, and gitignored build outputs (`dist/`, `target/`, `node_modules/`, `notes/`).

</details>

## Contributing

**Read first.** [Requirements](torviello-enforcer/requirements/README.md) hold product and engineering outcomes and open decisions. The [enforcer](torviello-enforcer/README.md) holds the contributor and agent controls. The first vertical slice is [load-config-and-list-models.feature](torviello-engine/specifications/features/load-config-and-list-models.feature), with its model in [torviello-engine/domain](torviello-engine/domain/README.md). Resolve OD-001 to OD-004 in [open decisions](torviello-enforcer/requirements/open-decisions.md) before implementation goes beyond the current scaffold.

**Workflow.** Behavior-changing work follows one connected flow ([GOV-06](torviello-enforcer/governance/rules/06-domain-driven-design.md) to [GOV-10](torviello-enforcer/governance/rules/10-evaluation-driven-development.md)): DDD sets the domain model, SDD the testable requirements, CDD the machine-readable contracts, TDD drives the code from failing tests, and EDD checks the result against release thresholds. Implementation and tests trace to a contract, specification or business rule, and none of them is weakened to make a change pass.

**Work tracking.** Tracked work lives in [torviello-roles](torviello-roles/README.md). Start a session with the brief, then create or select a ticket before committed work and log dated evidence in it, per [GOV-11](torviello-enforcer/governance/rules/11-work-item-tracking-and-role-memory.md).

```sh
uv run --directory torviello-roles python -m torviello_roles brief
uv run --directory torviello-roles python -m torviello_roles check   # validate the store
```

**Checks.** Use [`uv`](https://docs.astral.sh/uv/) 0.13.1 or newer. The Python project lives in `torviello-enforcer/`.

```sh
uv sync --locked --project torviello-enforcer
uv run --locked --project torviello-enforcer pytest
```

**Documentation assurance.** Every engine requirement, feature, check, contract, domain document, evaluation, README and `AGENTS.md` is governed by the [HPA-4 assurance standard](torviello-enforcer/requirements/assurance-standard.md). Acceptance is binary: one fatal criterion in the [engine acceptance criteria](torviello-engine/specifications/acceptance-criteria.md) fails the artifact. Document presence is not evidence; evidence is revision-pinned, reproducible and retained.

## License

Source-available under the Torviello Source-Available License 1.0. Commercial use needs a license. See [LICENSE](LICENSE) and [NOTICE](NOTICE).

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
