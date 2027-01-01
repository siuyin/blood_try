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

## Date calc

`app/datecalc` is a server-rendered date calculator. It presents a Sunday-first month calendar grid for the
current month, an offset number field (default 75, negative values accepted), and prints the result of
`selected date + offset` in a large font above the calendar. Clicking a day selects it (and re-targets the
calendar to that day's month); Prev/Next buttons navigate between months. Weekends (Sat/Sun) are shown in red.
All date logic lives in the tested library `lib/datecalc_core`; the HTTP layer is a thin renderer over it.
Assets (Open Props tokens + custom CSS) are embedded with no runtime filesystem access.

```sh
# regenerate embedded assets (also done by make check/test/datecalc)
make gen-assets

# run in-process (blood run)
blood run datecalc.main
# open http://127.0.0.1:8080/

# build a static musl binary at the repo root (gitignored via /datecalc)
make datecalc
./datecalc            # listens on 0.0.0.0:8080
PORT=9090 ./datecalc  # listens on 0.0.0.0:9090
```

The server binds `0.0.0.0` on the `PORT` env var, defaulting to `8080`.
Routes: `GET /` (server-rendered calculator), `/style.css`, `/open-props.css`; everything else is `404`.
Query params on `GET /`: `date` (selected date, YYYY-MM-DD), `pick` (day clicked, YYYY-MM-DD),
`month` (viewed month, YYYY-M), `nav` (`prev`/`next`), `offset` (days, default 75).

Verify the static binary:
```sh
file datecalc          # statically linked ELF
ldd datecalc           # not a dynamic executable
ss -ltn | grep datecalc  # 0.0.0.0:8080
curl -s http://127.0.0.1:8080/          # calculator page
curl -s 'http://127.0.0.1:8080/?pick=2025-01-15&offset=-10'  # pick a day + offset
curl -s 'http://127.0.0.1:8080/?month=2025-1&nav=next'  # navigate to February
curl -sD - http://127.0.0.1:8080/style.css   # 200, text/css
curl -sD - http://127.0.0.1:8080/nope   # 404
```

## Conventions

- Package name == folder name, lowercase `snake_case`.
- Deps with capabilities declared per-package in `package.blood`; shared grants in `workspace.blood`.
- Tests in sibling `*_tests.blood` files.
- Entry is `<package_name>.main` (e.g. `hello.main` for `cli/hello/`); package name == folder name.
- `scratch/` is not a workspace member; run with `blood run scratch/try.blood -- args`.

## cal — Calendar PDF CLI

`cli/cal` generates calendar PDFs with single-month, full-year (`-y`/year), 4-month (`-4`), 8-month (`-8`), and 12-month booklet (`-bk`) views.

```sh
# Single month: cal [MONTH] [YEAR]  (defaults to current month/year)
./cal 11 2027                # November 2027
./cal                        # current month/year

# Whole year: -y [YEAR] or just the year argument
./cal -y 2027                # 12 months, 6 A4 pages
./cal 2027                   # same as -y 2027

# Month ranges: -4 / -8 starting at MONTH/YEAR
./cal -4 2027                # Jan–Apr 2027, 2 pages
./cal -4 11 2027             # Nov 2027–Feb 2028 (cross-year)
./cal -8 3 2027              # Mar–Oct 2027, 4 pages

# Booklet: -bk (12-month, 6 A4 sides, imposed for duplex folding)
./cal -bk 2027               # 12-month booklet, 6 A4 sides
./cal -bk                    # current year booklet

# Booklet with month ranges
./cal -bk -4 11 2027         # Nov 2027–Feb 2028 booklet, 2 sides
./cal -bk -8 3 2027          # Mar–Oct 2027 booklet, 4 sides

# Output to file
./cal -y 2027 -o cal-2027.pdf

# Help
./cal -h, --help
```

All views render months top-down (January above February, etc.). Booklet mode uses imposed page ordering for duplex folding, matching `cal2023-book.pdf`.

Build with `make cal` (static musl binary at repo root).

## Docker

Build and run `cal` in a distroless static image:

```sh
# Build the image (tagged siuyin/bcal)
docker build -t siuyin/bcal -f cli/cal/Dockerfile .

# Run cal as your host user 
```
docker run --rm --user "$UID" -v "$PWD:/out" -w /out siuyin/bcal 11 2027

```sh
docker run --rm siuyin/bcal -h
```

The image is based on `gcr.io/distroless/static-debian13:nonroot` and runs as the
nonroot user (UID 65532). The `cal` binary is statically linked (musl), so it needs
no shell or libc inside the image.

When mounting a host directory for output, run as the current host user so the
container can write to the mount. Without `--user`, the container runs as distroless
`nonroot` (UID 65532), which cannot write to host-owned directories and will fail
with `std.sys.IoError`. Without a volume mount, output is written inside the
container and lost when it exits.

See `AGENTS.md` and the Blood skill (`@skill:blood`) for more.
