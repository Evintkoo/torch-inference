# Rule-test generator and claims lint

`generate_rule_tests.py` generates one self-contained, repo-wide, language-agnostic conformance test per numbered rule document and one trail-integrity test per reference trail, written into the rule domain next to the document it enforces.

## Usage

```sh
uv run --locked python torviello-enforcer/tools/generate_rule_tests.py
```

Do not import the generator from tests. Generated tests must remain self-contained. Generated files are placed in `torviello-enforcer/<domain>/` beside the rule documents.

## Claims lint

`claims_lint.py` fails when public text (the root and engine READMEs, `torviello-docs/docs`, and the landing sources) pairs an accelerator term (Metal, Vulkan, GPU, ...) with a performance number or speedup and does not link a dated report under `evaluations/reports/` in the same paragraph (ticket 0003, NFR2). Its test is `test_claims_lint.py`; it also scans the repository on every `pytest` run.

```sh
uv run python torviello-enforcer/tools/claims_lint.py            # scan the public surfaces
uv run python torviello-enforcer/tools/claims_lint.py README.md  # scan given files
```

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
