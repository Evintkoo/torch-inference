# Operator console tooling

The React console sources (`src/`) with their own manifest, lockfile, TypeScript, ESLint and
Prettier settings, inside the `torviello-landing` unit and never at the repository root. Run from this directory: `npm ci`, `npm run lint`, `npm run build`,
`npm test`.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
