# Torviello Engine

Copyright (c) 2026 Torviello.

Torviello Engine is a local-first inference service. This book is the reference
for operators and engineers who install, configure, deploy, and run it.

Start with [Installation](INSTALL.md) for a release bundle, or
[Architecture](ARCHITECTURE.md) for the system blueprint. The Operations
section covers deployment profiles, configuration precedence, SLOs, and
rollback.

## Build this book

The landing build renders the published site. CI also builds these pages with
mdBook as a check. To build the book locally, run from the repository root:

```sh
mdbook build torviello-docs/docs
mdbook serve torviello-docs/docs
```

The generated book is written to `torviello-docs/target/docs-book/` and is not
committed.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
