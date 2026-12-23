# Torviello Engine

Copyright (c) 2026 Torviello.

Torviello Engine is a local-first inference service. This book is the reference
for operators and engineers who install, configure, deploy, and run it.

Start with [Installation](INSTALL.md) for a release bundle, or
[Architecture](ARCHITECTURE.md) for the system blueprint. The Operations
section covers deployment profiles, configuration precedence, SLOs, and
rollback.

## Build this book

mdBook renders the site:

```sh
mdbook build docs
mdbook serve docs
```

`just docs` and `just docs-serve` wrap the same commands. The generated site is
written to `docs/book/` and is not committed.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
