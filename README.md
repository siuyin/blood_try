# blood_try

Blood experiments: libraries, command-line tools, and apps (web/native/GUI).

## Layout

```
lib/     # reusable libraries
cli/     # command-line tools
app/     # apps (web via pkg/http, native/GUI via pkg/ui/tui, misc)
scratch/ # throwaway std-only scripts (gitignored)
```

## Add a new package

```sh
# library (no entry)
blood new lib/my_lib --lib

# command-line tool
blood new cli/my_cli

# app (web, ui, tui, ...)
blood new app/my_app
```

Then edit `package.blood` (`deps`, `caps`, `entry`) and run:

```sh
blood check
blood test
blood run <name>.main (entry is package_name.main, e.g. hello.main)
blood build --release <name>.main -o build/<name>
```

## Conventions

- Package name == folder name, lowercase `snake_case`.
- Deps with capabilities declared per-package in `package.blood`; shared grants in `workspace.blood`.
- Tests in sibling `*_tests.blood` files.
- Entry is `<package_name>.main` (e.g. `hello.main` for `cli/hello/`); package name == folder name.
- `scratch/` is not a workspace member; run with `blood run scratch/try.blood -- args`.

See `AGENTS.md` and the Blood skill (`@skill:blood`) for more.
