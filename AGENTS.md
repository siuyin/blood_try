# blood_try workspace

This is a Blood workspace. Each category (`lib/`, `cli/`, `app/`) holds packages,
each with its own `package.blood` and `.blood` source files.

Common commands (run from this repo root):
- `blood check`        — type-check every member
- `blood test`         — run tests in every member
- `blood test cli/<name>/` — run tests in one package
- `blood run <name>.main` — run a program by entry symbol (entry is `package_name.main`)
- `blood build --release <name>.main -o build/<name>` — build a binary
- `blood lint --fix`   — lint and auto-fix
- `blood guide` / `blood guide <topic>` — offline language references
- `blood pkg search <q>` — offline package catalog; add deps with `blood pkg add <name>`
- `blood run scratch/try.blood -- args` — throwaway std-only script

Rules:
- One package per folder; package name == folder name, lowercase snake_case.
- Declare deps/caps in each package's `package.blood`; put shared grants in `workspace.blood`.
- Tests live in sibling `*_tests.blood` files.
- Entry is `<package_name>.main` (e.g. `hello.main` for `cli/hello/`); package name == folder name.
- `scratch/` is gitignored and not a workspace member; use it for std-only scripts.

Read the Blood skill for conventions: @skill:blood (skills/blood/SKILL.md).

When working with Blood source files, backup files with `.bak` extension may be created.
Remove them when no longer needed to keep the workspace clean.


## Lint

Run `blood lint` to check for code quality issues. All changes must pass `blood lint` with zero warnings and zero advisories before submission. If warnings appear, fix them per the lint diagnostics, or note them as known issues in the submission.

