# WebCal Rust Port Plan

**Goal:** Port `app/webcal` (HTTP layer) and its library dependencies
(`lib/calendar`, `lib/booklet`, `lib/datecalc_core`) to Rust.

**Location:** `impl/rust/webcal-rs/`

**Decisions (locked):**
- Single cargo crate (`webcal-rs`) with `lib` + `bin` named `webcal-rs`.
- Zero external crates: dates via a small hand-rolled civil-date module; HTTP via
  `std::net::TcpListener` (GET-only, small, static-assets-focused).
- Copy assets (`page.html`, `script.js`, `style.css`) into `impl/rust/webcal-rs/assets/`;
  embed with `include_str!`.
- Webcal only (no `cli/cal` binary in this effort; can be added later as a second
  bin sharing the lib).
- TDD throughout: port Blood tests first (red), implement minimum (green),
  then `cargo fmt --check` + `cargo clippy -- -D warnings`.
- Toolchain: `rust` docker container, cargo/rustc 1.100, clippy, rustfmt.
  Static release build per `AGENTS.md`:
  `RUSTFLAGS="-C target-feature=+crt-static" cargo build --release --target x86_64-unknown-linux-gnu`

## Scope coverage (112 Blood tests to port)

| Source | Tests | Modules covered |
|--------|-------|-----------------|
| lib/booklet/booklet_tests.blood | 8 | `booklet` |
| lib/datecalc_core/datecalc_core_tests.blood | 38 | `datecalc_core` |
| lib/calendar/calendar_tests.blood | 45 | `calendar` (primitives, panel, mini, year, booklet views) |
| app/webcal/webcal_tests.blood | 21 | `web` (HTTP handling, form, routes, port parsing) |

## Phases

### Phase 1 — Scaffold & assets (harness)
- Create `impl/rust/webcal-rs/` (`Cargo.toml`, `src/lib.rs` module stubs,
  `src/main.rs` stub).
- Copy `page.html`, `script.js`, `style.css` into `assets/`.
- `assets.rs`: `EmbeddedAsset` struct + `ASSETS` const via `include_str!`.
- Unit tests: embedded asset table matches the copied files (paths, content types,
  bodies), count == 3.
- Verify `cargo test`, `cargo clippy`, `cargo fmt` run cleanly via the `rust`
  container from `impl/rust/webcal-rs`.

### Phase 2 — `booklet` module ✅ (done)

- Ported 8 tests (padded_count ×5, booklet_plan ×3) → `src/booklet.rs`.
- Implemented `padded_count`, `BookletSide`, `booklet_plan` exactly matching Blood behavior.
- `cargo test` 12/12 (4 assets + 8 booklet), clippy `-D warnings` clean, fmt clean.
- Note: `#[allow(dead_code)]` on booklet.rs — pub API awaits `calendar` consumer in Phase 4.

### Phase 3 — date/time foundation + `datecalc_core` ✅ (done)

- Zero-dep civil-date helpers: `Date`, `Month`, `Day`, `Weekday`; `days_from_civil`/`civil_from_days` (Hinnant), `weekday_of` (Zeller), `add_offset` with i64-overflow + civil-year-range guard (1..=9999) to mirror Blood's `add_days_checked` returning `.None` for absurd offsets like `9e18`.
- Full `datecalc_core` API ported: `parse_offset`, `parse_date`, `parse_month`, `month_value`, `prev_month`, `next_month`, `month_view`, `default_month_view`, `month_calendar`, `month_calendar_view`, `format_date_display`, `format_result`, `today()` (from `SystemTime` UTC).
- 38 ported tests pass (mirroring Blood names/cases) + `today_is_reasonable` sanity test.
- `cargo test` 52/52 (4 assets + 48 datecalc_core), clippy `-D warnings` clean, fmt clean.
- `#[allow(dead_code)]` on datecalc_core.rs — pub API awaits `calendar` consumer in Phase 4.

### Phase 4 — `calendar` module ✅ (done)

- Ported full calendar PDF rendering: `weekday_name`, `weekday_short_name`, `is_weekend`, `weekday_index`, `CalendarMonthView`, `month_view`, `prev_month`, `next_month`, `RenderOptions`, `GRID_LINE_WIDTH`, all PDF primitives (`pdf_text`, `pdf_line`, `pdf_set_line_width`, `pdf_rect`, `pdf_set_color`, `pdf_set_gray`, `pdf_escape`, `pad10`), `pdf_document`, `reminder_slot`, `render_month_panel`, `render_mini_calendar`, `render_year_view`, `month_view_at`, `render_booklet_side_range`, `render_booklet_side`, `render_month_booklet`, `render_year_booklet`, `render_months_view`.
- Key detail: Blood formats f32 with shortest-round-trip and always appends ".0" to whole numbers (44.0 → "44.0", 1.0 → "1.0"). Implemented `fmt_f32()` helper to match byte-for-byte.
- All 46 ported calendar tests pass (mirroring Blood names/cases: weekday names, month view, PDF primitives, panel rendering with reminders at 12pt Helvetica, title at 44pt Times-Bold, weekend color/gray, mini-calendars, year view, booklet imposition, months view).
- `cargo test` 98/98 total (4 assets + 48 datecalc_core + 46 calendar), clippy `-D warnings` clean, fmt clean.
- `#[allow(dead_code)]`, `#[allow(unused_assignments)]`, `#[allow(clippy::too_many_arguments)]`, `#[allow(clippy::vec_init_then_push)]` on calendar.rs — pub API awaits `web` consumer in Phase 5/6.

### Phase 5 — `web` logic (pure functions, no sockets yet) ✅ (done)

- Ported pure HTTP layer from `app/webcal/main.blood`: `Method`, `HttpRequest`, `HttpResponse`, `GenerateOptions`, `pad2`, `parse_bool`, `parse_u8_or`, `parse_i32_or`, `parse_u64_or`, `query_param`, `find_asset`, `resp`, `render_form`, `handle_index`, `handle_generate_pdf`, `dispatch`, `port_from_env`.
- `handle_generate_pdf` dispatches to `calendar` module: one-month panel, 4/8-months view, whole-year view, booklet views; wraps in `pdf_document` with `Content-Disposition: attachment` header.
- 21 ported tests (mirroring Blood names/cases: pad2, parse_bool, query_param, find_asset, render_form structure, handle_index template replacement, dispatch root/404/405/asset/PDF routes, port_from_env defaults/valid/invalid/zero/empty).
- `cargo test` 119/119 total (4 assets + 48 datecalc_core + 46 calendar + 21 web), clippy `-D warnings` clean, fmt clean.
- `#[allow(dead_code)]` on web.rs — pub API awaits HTTP server in Phase 6.

### Phase 6 — HTTP server & binary
- Minimal GET HTTP/1.1 server on `std::net::TcpListener`; bind `0.0.0.0:$PORT`
  (default 8080); routes `/`, `/style.css`, `/script.js`, `/generate-pdf`;
  404 unknown path, 405 non-GET; `Content-Disposition: attachment` for PDFs;
  ### Phase 6 — HTTP server & binary ✅ (done)

- Content-Length headers.
- `src/server.rs`: minimal HTTP/1.1 server on `std::net::TcpListener`; binds `0.0.0.0:$PORT` (default 8080); routes `GET /`, `/style.css`, `/script.js`, `/generate-pdf`; 404 unknown path, 405 non-GET; `Content-Disposition: attachment` for PDFs; Content-Length headers; `Connection: close`.
- `src/server.rs` splits `serve(listener)` (testable accept loop) from `run()` (resolves PORT, binds, exits `1` on bind failure).
- `src/main.rs` wired to call `webcal_rs::run()`.
- `tests/server.rs`: 7 integration tests over real TCP connections on an ephemeral port — root HTML, CSS, JS, 404, 405, PDF defaults, PDF with options.
- `cargo test` 126/126 total (119 unit + 7 integration), clippy `-D warnings` clean, fmt clean.

### Phase 7 — Parity & release verification ✅ (done)

- Static release build: `RUSTFLAGS="-C target-feature=+crt-static" cargo build --release --target x86_64-unknown-linux-gnu` → static-pie ELF, `ldd` confirms "statically linked".
- PDF parity (byte-for-byte vs Blood `cal` binary):
  - One-month BW (Feb 2027): 7608 bytes, exact match
  - Whole year 2027: 94485 bytes, exact match
  - Booklet 4-months cross-year: 31269 bytes, exact match
- Smoke test with curl: all routes return correct status codes, content types, headers, and bodies.
- **Date math verification (1500–2100):**
  - Rust: 10 exhaustive tests added (days_in_month, month_view leading, add_offset identity/round-trip, leap boundaries, prev/next month round-trip, parse_date round-trip, format_date_display, grid dimensions) — all pass.
  - Blood: `scratch/datecmp_1500_2100.blood` — 666,499 checks covering days_in_month, add_days_checked identity/round-trip, leap boundaries, edge cases (1500/1700/1900/2100 not leap, 1600/2000 leap), weekday anchors (Jan 1 1500=Mon, 2000=Sat, 2100=Fri) — all pass, 0 failures.
  - Both implementations agree on all Gregorian calendar rules across 600 years.
- Full `cargo test`: 136/136 pass (129 unit + 7 integration), clippy `-D warnings` clean, fmt clean.
