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

## Static binary

Uses the musl target and the user-local musl sysroot
(`BLOOD_MUSL_SYSROOT=$HOME/.local/musl`, set in `~/.bashrc` / `~/.profile`):

```sh
blood build --release hello.main --target x86_64-unknown-linux-musl -o hello
./hello
```

Output: `./hello` — a statically linked ELF binary (gitignored via `/hello`).
Verify with `file hello` and `ldd hello`.

## Web hello

`app/web_hello` is a minimalist modern HTTP app serving embedded assets (HTML, CSS, JS,
and vendored Open Props tokens) with no runtime filesystem access. Assets are turned into
committed Blood constants by `tools/gen_assets.blood`; re-run it after editing any file in
`app/web_hello/assets/`.

```sh
# regenerate embedded assets (also done by make check/test/web-hello)
make gen-assets

# run in-process (blood run)
blood run web_hello.main
# open http://127.0.0.1:8080/

# build a static musl binary at the repo root (gitignored via /web_hello)
make web-hello
./web_hello            # listens on 0.0.0.0:8080
PORT=9090 ./web_hello  # listens on 0.0.0.0:9090
```

The server binds `0.0.0.0` (all IPv4 interfaces) on the `PORT` env var, defaulting to `8080`.
Routes: `GET /` (HTML), `/style.css`, `/open-props.css`, `/app.js`; everything else is `404`.
Open Props normalize is never fetched or embedded.

Verify the static binary:
```sh
file web_hello          # statically linked ELF
ldd web_hello           # not a dynamic executable
ss -ltn | grep web_hello  # 0.0.0.0:8080
curl -sD - http://127.0.0.1:8080/   # 200, text/html
curl -sD - http://127.0.0.1:8080/style.css   # 200, text/css
curl -sD - http://127.0.0.1:8080/nope   # 404
```

## Conventions

- Package name == folder name, lowercase `snake_case`.
- Deps with capabilities declared per-package in `package.blood`; shared grants in `workspace.blood`.
- Tests in sibling `*_tests.blood` files.
- Entry is `<package_name>.main` (e.g. `hello.main` for `cli/hello/`); package name == folder name.
- `scratch/` is not a workspace member; run with `blood run scratch/try.blood -- args`.

See `AGENTS.md` and the Blood skill (`@skill:blood`) for more.
