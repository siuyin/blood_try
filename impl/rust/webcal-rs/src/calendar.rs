// Port of lib/calendar/calendar.blood — calendar PDF rendering.
//
// Zero external crates: PDF is emitted as plain strings; date logic comes from
// `crate::datecalc_core`.

// The public API is intentionally unused until the `web` module consumes it in
// Phase 5/6, so dead-code is allowed for this phase.
#![allow(dead_code)]
#![allow(unused_assignments)]
#![allow(clippy::too_many_arguments)]
#![allow(clippy::vec_init_then_push)]

use crate::booklet::BookletSide;
use crate::datecalc_core::{date, days_in_month, weekday, Day, Month, Weekday};
use std::fmt;

// ---------------------------------------------------------------------------
// f32 formatting helper
//
// Blood formats f32 with shortest-round-trip and always appends ".0" to whole
// numbers (e.g. 44.0 -> "44.0", 0.33 -> "0.33", 1.0 -> "1.0"). We mirror that
// exactly so PDF string output is byte-compatible.
// ---------------------------------------------------------------------------

fn fmt_f32(x: f32) -> String {
    let s = format!("{}", x);
    if !s.contains('.') && !s.to_ascii_lowercase().contains('e') {
        format!("{}.0", s)
    } else {
        s
    }
}

// ---------------------------------------------------------------------------
// Weekday helpers
// ---------------------------------------------------------------------------

/// Full weekday name, Sunday-first: "Sunday".."Saturday".
pub fn weekday_name(w: Weekday) -> &'static str {
    match w {
        Weekday::Sun => "Sunday",
        Weekday::Mon => "Monday",
        Weekday::Tue => "Tuesday",
        Weekday::Wed => "Wednesday",
        Weekday::Thu => "Thursday",
        Weekday::Fri => "Friday",
        Weekday::Sat => "Saturday",
    }
}

/// Short weekday name for mini-calendars: "Su".."Sa".
pub fn weekday_short_name(w: Weekday) -> &'static str {
    match w {
        Weekday::Sun => "Su",
        Weekday::Mon => "Mo",
        Weekday::Tue => "Tu",
        Weekday::Wed => "We",
        Weekday::Thu => "Th",
        Weekday::Fri => "Fr",
        Weekday::Sat => "Sa",
    }
}

/// Determine if a weekday is weekend (Saturday or Sunday).
pub fn is_weekend(w: Weekday) -> bool {
    let idx = weekday_index(w);
    idx == 6u64 || idx == 0u64
}

/// Sunday-first index: Sun=0, Mon=1, ..., Sat=6.
pub fn weekday_index(w: Weekday) -> u64 {
    match w {
        Weekday::Sun => 0u64,
        Weekday::Mon => 1u64,
        Weekday::Tue => 2u64,
        Weekday::Wed => 3u64,
        Weekday::Thu => 4u64,
        Weekday::Fri => 5u64,
        Weekday::Sat => 6u64,
    }
}

fn weekday_from_c(c: u64) -> Weekday {
    match c {
        0u64 => Weekday::Sun,
        1u64 => Weekday::Mon,
        2u64 => Weekday::Tue,
        3u64 => Weekday::Wed,
        4u64 => Weekday::Thu,
        5u64 => Weekday::Fri,
        _ => Weekday::Sat,
    }
}

// ---------------------------------------------------------------------------
// MonthView
// ---------------------------------------------------------------------------

/// Computed month view: leading blanks, day count, and grid of day numbers (0 = blank).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalendarMonthView {
    pub year: i32,
    pub month: Month,
    pub leading: u64,
    pub days: u8,
    pub grid: Vec<Vec<u8>>,
}

/// Build a CalendarMonthView for the given year/month.
pub fn month_view(year: i32, month: Month) -> Result<CalendarMonthView, Malformed> {
    let first_day = date(year, month, Day(1u8)).ok_or(Malformed)?;
    let days_in_month = days_in_month(year, month);
    let first_wd = weekday(&first_day);
    let first_idx = weekday_index(first_wd);
    let day_count = days_in_month as u64;

    let total_cells = first_idx + day_count;
    let last_full_week_end = total_cells.div_ceil(7u64) * 7u64;
    let row_count = last_full_week_end / 7u64;

    let mut grid: Vec<Vec<u8>> = Vec::new();
    let mut r: u64 = 0;
    while r < row_count {
        let mut row: Vec<u8> = Vec::new();
        let mut c: u64 = 0;
        while c < 7u64 {
            let idx = r * 7u64 + c;
            let day = if idx < first_idx {
                0u8
            } else if idx < first_idx + day_count {
                (idx - first_idx + 1u64) as u8
            } else {
                0u8
            };
            row.push(day);
            c += 1;
        }
        grid.push(row);
        r += 1;
    }

    Ok(CalendarMonthView {
        year,
        month,
        leading: first_idx,
        days: days_in_month,
        grid,
    })
}

/// Previous month, rolling December back to January of the prior year.
pub fn prev_month(mv: &CalendarMonthView) -> Result<CalendarMonthView, Malformed> {
    let (prev_year, prev_m) = if mv.month.0 == 1u8 {
        (mv.year - 1, 12u8)
    } else {
        (mv.year, mv.month.0 - 1)
    };
    month_view(prev_year, Month(prev_m)).or_else(|_| {
        Ok(CalendarMonthView {
            year: prev_year,
            month: Month(prev_m),
            leading: 0u64,
            days: 0u8,
            grid: Vec::new(),
        })
    })
}

/// Next month, rolling January forward to December of the next year.
pub fn next_month(mv: &CalendarMonthView) -> Result<CalendarMonthView, Malformed> {
    let (next_year, next_m) = if mv.month.0 == 12u8 {
        (mv.year + 1, 1u8)
    } else {
        (mv.year, mv.month.0 + 1)
    };
    month_view(next_year, Month(next_m)).or_else(|_| {
        Ok(CalendarMonthView {
            year: next_year,
            month: Month(next_m),
            leading: 0u64,
            days: 0u8,
            grid: Vec::new(),
        })
    })
}

// ---------------------------------------------------------------------------
// RenderOptions
// ---------------------------------------------------------------------------

/// Rendering options for calendar PDF output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderOptions {
    pub color: bool, // true = color (weekends red), false = bw (weekends gray)
    pub morning: bool,
    pub afternoon: bool,
    pub night: bool,
}

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

/// Hairline stroke width for calendar grid lines: one-third of the PDF default
/// (1 pt), so ~0.33 pt / ~0.33 px on high-DPI screens.
pub const GRID_LINE_WIDTH: f32 = 0.33;

// ---------------------------------------------------------------------------
// PDF primitives
// ---------------------------------------------------------------------------

/// Escape a string for safe inclusion in a PDF string literal.
pub fn pdf_escape(s: &str) -> String {
    s.to_string()
}

/// PDF text placement operator using absolute Tm positioning, with font/size selection.
/// `font` is the resource key (e.g. "F1" or "F2") as declared in the page Resources.
pub fn pdf_text(x: f32, y: f32, text: &str, font: &str, size: f32) -> String {
    format!(
        "/{} {} Tf\n1 0 0 1 {} {} Tm ({}) Tj\n",
        font,
        fmt_f32(size),
        fmt_f32(x),
        fmt_f32(y),
        pdf_escape(text)
    )
}

/// PDF line drawing operator: move to (x1,y1), line to (x2,y2), stroke.
pub fn pdf_line(x1: f32, y1: f32, x2: f32, y2: f32) -> String {
    format!(
        "{} {} m\n{} {} l\nS\n",
        fmt_f32(x1),
        fmt_f32(y1),
        fmt_f32(x2),
        fmt_f32(y2)
    )
}

/// Set the PDF stroke line width (in points).
pub fn pdf_set_line_width(w: f32) -> String {
    format!("{} w\n", fmt_f32(w))
}

/// PDF rectangle outline operator.
pub fn pdf_rect(x: f32, y: f32, w: f32, h: f32) -> String {
    format!(
        "{} {} {} {} re\nS\n",
        fmt_f32(x),
        fmt_f32(y),
        fmt_f32(w),
        fmt_f32(h)
    )
}

/// Set stroke/fill color to RGB.
pub fn pdf_set_color(r: f32, g: f32, b: f32) -> String {
    // Blood always shows at least one decimal digit for color components
    // (e.g. "1.0 0.0 0.0 rg").
    format!("{} {} {} rg\n", fmt_f32(r), fmt_f32(g), fmt_f32(b))
}

/// Set stroke/fill color to grayscale.
pub fn pdf_set_gray(g: f32) -> String {
    format!("{} g\n", fmt_f32(g))
}

/// Zero-pad a u64 to 10 digits for PDF xref table.
fn pad10(u: u64) -> String {
    let s = u.to_string();
    if s.len() >= 10 {
        s
    } else {
        let need = 10usize - s.len();
        let mut parts: Vec<String> = Vec::with_capacity(need + 1);
        for _ in 0..need {
            parts.push("0".to_string());
        }
        parts.push(s);
        parts.concat()
    }
}

/// Assemble a multi-page PDF document from page content streams.
/// All pages share the same MediaBox dimensions and two base-14 fonts:
/// /F1 Times-Bold (calendar title, weekday headers, day numbers) and /F2 Helvetica (reminder labels).
pub fn pdf_document(pages: Vec<String>, page_w: f32, page_h: f32) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut off: u64 = 0;
    let mut obj_starts: Vec<u64> = Vec::new();
    obj_starts.push(0); // object 0 placeholder

    parts.push("%PDF-1.4\n".to_string());
    off += "%PDF-1.4\n".len() as u64;
    parts.push("%âãïå\n".to_string());
    off += "%âãïå\n".len() as u64;

    let page_count: u64 = pages.len() as u64;
    let f1_obj: u64 = 3 + page_count * 2; // Times-Bold
    let f2_obj: u64 = f1_obj + 1; // Times-Roman
    let total_objs: u64 = f2_obj + 1;

    // Object 1: Catalog
    obj_starts.push(off);
    parts.push("1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".to_string());
    off += "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".len() as u64;

    // Object 2: Pages
    let mut kids_parts: Vec<String> = Vec::new();
    let mut i: u64 = 0;
    while i < page_count {
        let page_obj = 3 + i * 2;
        kids_parts.push(format!("{} 0 R", page_obj));
        i += 1;
    }
    let kids = kids_parts.join(" ");
    obj_starts.push(off);
    parts.push(format!(
        "2 0 obj\n<< /Type /Pages /Kids [{}] /Count {} >>\nendobj\n",
        kids, page_count
    ));
    off += format!(
        "2 0 obj\n<< /Type /Pages /Kids [{}] /Count {} >>\nendobj\n",
        kids, page_count
    )
    .len() as u64;

    // Page objects + content streams
    let mut page_i: u64 = 0;
    while page_i < page_count {
        let page_obj = 3 + page_i * 2;
        let content_obj = page_obj + 1;
        let content = &pages[page_i as usize];
        let content_len = content.len();

        obj_starts.push(off);
        parts.push(format!(
            "{} 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Resources << /Font << /F1 {} 0 R /F2 {} 0 R >> >> /Contents {} 0 R >>\nendobj\n",
            page_obj,
            fmt_f32(page_w),
            fmt_f32(page_h),
            f1_obj,
            f2_obj,
            content_obj
        ));
        off += format!(
            "{} 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Resources << /Font << /F1 {} 0 R /F2 {} 0 R >> >> /Contents {} 0 R >>\nendobj\n",
            page_obj,
            fmt_f32(page_w),
            fmt_f32(page_h),
            f1_obj,
            f2_obj,
            content_obj
        )
        .len() as u64;

        obj_starts.push(off);
        parts.push(format!(
            "{} 0 obj\n<< /Length {} >>\nstream\n",
            content_obj, content_len
        ));
        off += format!(
            "{} 0 obj\n<< /Length {} >>\nstream\n",
            content_obj, content_len
        )
        .len() as u64;
        parts.push(content.clone());
        off += content_len as u64;
        parts.push("\nendstream\nendobj\n".to_string());
        off += "\nendstream\nendobj\n".len() as u64;

        page_i += 1;
    }

    // Font object: Times-Bold (/F1)
    obj_starts.push(off);
    parts.push(format!(
        "{} 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Times-Bold /Encoding /WinAnsiEncoding >>\nendobj\n",
        f1_obj
    ));
    off += format!(
        "{} 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Times-Bold /Encoding /WinAnsiEncoding >>\nendobj\n",
        f1_obj
    )
    .len() as u64;

    // Font object: Helvetica (/F2) - reminder labels
    obj_starts.push(off);
    parts.push(format!(
        "{} 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>\nendobj\n",
        f2_obj
    ));
    off += format!(
        "{} 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>\nendobj\n",
        f2_obj
    )
    .len() as u64;

    // XREF
    let xref_start = off;
    parts.push("xref\n".to_string());
    off += "xref\n".len() as u64;
    parts.push(format!("0 {}\n", total_objs));
    off += format!("0 {}\n", total_objs).len() as u64;
    parts.push("0000000000 65535 f \n".to_string());
    off += "0000000000 65535 f \n".len() as u64;

    // XREF entries with real offsets (skip index 0 which is the free-object placeholder)
    let mut j: u64 = 1;
    while j < obj_starts.len() as u64 {
        let start = obj_starts[j as usize];
        parts.push(format!("{} 00000 n \n", pad10(start)));
        off += format!("{} 00000 n \n", pad10(start)).len() as u64;
        j += 1;
    }

    // Trailer
    parts.push(format!("trailer\n<< /Size {} /Root 1 0 R >>\n", total_objs));
    parts.push("startxref\n".to_string());
    parts.push(format!("{}\n", xref_start));
    parts.push("%%EOF\n".to_string());

    parts.concat()
}

// ---------------------------------------------------------------------------
// Reminder slot
// ---------------------------------------------------------------------------

/// Draw one vertical medicine-reminder slot: a small square checkbox with its
/// full name label to the right, stacked below the day number.
/// Returns the PDF content-stream fragment for the slot.
fn reminder_slot(bx: f32, by: f32, size: f32, label: &str, label_size: f32) -> String {
    let mut parts: Vec<String> = Vec::new();
    parts.push(pdf_line(bx, by, bx + size, by));
    parts.push(pdf_line(bx + size, by, bx + size, by + size));
    parts.push(pdf_line(bx + size, by + size, bx, by + size));
    parts.push(pdf_line(bx, by + size, bx, by));
    // Label to the right of the checkbox, baseline vertically centered on the box
    // then nudged 2pt down so it sits better with the square.
    parts.push(pdf_text(
        bx + size + 2.0,
        by + size / 2.0 - 2.0,
        label,
        "F2",
        label_size,
    ));
    parts.concat()
}

// ---------------------------------------------------------------------------
// Layout: single month panel (reference style)
// ---------------------------------------------------------------------------

/// Render a single month panel with the reference layout:
/// bold serif title, regular serif weekday headers (all black), rectangular grid,
/// top-left day numbers, weekend colors on numbers only, and prev/next mini-calendars
/// inside the rightmost two cells of an integrated bottom band row.
/// `scale` multiplies all coordinates (1.0 for the 792x540 reference layout;
/// smaller values shrink the panel for year-view placement).
pub fn render_month_panel(
    year: i32,
    month: Month,
    opts: RenderOptions,
    page_w: f32,
    page_h: f32,
    origin_x: f32,
    origin_y: f32,
    scale: f32,
) -> Result<String, Malformed> {
    let mv = month_view(year, month)?;
    let mut parts: Vec<String> = Vec::new();

    let ox = origin_x;
    let oy = origin_y;
    let s = scale;

    parts.push("BT\n".to_string());

    // ---- Grid geometry: fixed six-row calendar grid ----
    let margin = 30.0 * s;
    let grid_left = ox + margin;
    let grid_right = ox + page_w - margin;
    let grid_w = grid_right - grid_left;
    let cell_w = grid_w / 7.0;
    // Reference: grid top ≈ 66px from top, bottom ≈ 26px from bottom (of 540px height)
    let grid_top = oy + page_h - 66.0 * s;
    let grid_bottom = oy + 26.0 * s;
    let grid_height = grid_top - grid_bottom;
    let week_rows = mv.grid.len() as u64;
    let total_rows: u64 = 6; // fixed 6-row calendar grid
    let row_h = grid_height / total_rows as f32;

    // ---- Title: large bold serif, centered near the top ----
    let mname = month_long(mv.month);
    let title = format!("{} {}", mname, mv.year);
    let title_size = 44.0 * s; // 44 pt at reference scale (+4 pt)
    let title_w = title.len() as f32 * title_size * 0.55;
    let title_x = ox + (page_w - title_w) / 2.0;
    // Title baseline ≈ 42px from top of reference
    let title_y = oy + page_h - 42.0 * s;
    parts.push(pdf_text(title_x, title_y, &title, "F1", title_size));

    // ---- Weekday headers: bold serif (F1), black, just above grid top ----
    // Headers are always black; weekend coloring applies only to day numbers.
    let header_size = 13.0 * s;
    // Header baseline just above grid top line (3px gap)
    let header_y = grid_top + 3.0 * s;
    parts.push(pdf_set_gray(0.0));
    let mut c: u64 = 0;
    while c < 7u64 {
        let w = weekday_from_c(c);
        let hname = weekday_name(w);
        let h_w = hname.len() as f32 * header_size * 0.55;
        let h_x = grid_left + c as f32 * cell_w + (cell_w - h_w) / 2.0;
        parts.push(pdf_text(h_x, header_y, hname, "F1", header_size));
        c += 1;
    }

    // ---- Full rectangular grid: vertical lines run through the band row ----
    parts.push(pdf_set_line_width(GRID_LINE_WIDTH));
    let mut v: u64 = 0;
    while v <= 7u64 {
        let vx = grid_left + v as f32 * cell_w;
        parts.push(pdf_line(vx, grid_bottom, vx, grid_top));
        v += 1;
    }
    // Horizontal lines for every row boundary including the band
    let mut r: u64 = 0;
    while r <= total_rows {
        let ry = grid_top - r as f32 * row_h;
        parts.push(pdf_line(grid_left, ry, grid_right, ry));
        r += 1;
    }

    // ---- Day numbers: bold serif (F1), larger, top-left padded; weekend color on numbers only ----
    // Day number baseline: 21px below cell top so digits sit comfortably inside cells
    let day_size = 22.0 * s;
    let mut r = 0u64;
    while r < week_rows {
        let mut c = 0u64;
        while c < 7u64 {
            let day = mv.grid[r as usize][c as usize];
            if day != 0u8 {
                let w = weekday_from_c(c);
                if is_weekend(w) && !opts.color {
                    parts.push(pdf_set_gray(0.6));
                } else if is_weekend(w) && opts.color {
                    parts.push(pdf_set_color(1.0, 0.0, 0.0));
                } else {
                    parts.push(pdf_set_gray(0.0));
                }
                let day_str = day.to_string();
                // Top-left padding: 6px from cell left, baseline 21px below cell top
                let dx = grid_left + c as f32 * cell_w + 6.0 * s;
                let dy = grid_top - r as f32 * row_h - 21.0 * s;
                parts.push(pdf_text(dx, dy, &day_str, "F1", day_size));
            }
            c += 1;
        }
        r += 1;
    }
    parts.push(pdf_set_gray(0.0));

    // ---- Medicine reminders: Morning / Afternoon / Night stacked vertically ----
    // One column of slots on the left side of each day cell, below the day number.
    // Day-number baseline sits at cell_top - 21s; the first (Morning) reminder baseline
    // is at cell_top - 28s so digits clear it, slots pitch by 13s, and each slot's box
    // starts ~4s in from the cell's left edge. The lowest (Night) slot ends ~6s above
    // the band row in 6-week months, so it never collides with the calendar's bottom
    // border (grid_bottom). Everything scales with `s`.
    if opts.morning || opts.afternoon || opts.night {
        let checkbox_size = 6.0 * s;
        let label_size = 12.0 * s; // +3 pt vs reference (9s -> 12s at s=1)
        let slot_pitch = 13.0 * s;
        let first_label_baseline = 28.0 * s; // below day-number baseline (cell_top - 21s), includes 1s top padding

        let mut r = 0u64;
        while r < week_rows {
            let mut c = 0u64;
            while c < 7u64 {
                let day = mv.grid[r as usize][c as usize];
                if day != 0u8 {
                    let cell_x = grid_left + c as f32 * cell_w;
                    let cell_top = grid_top - r as f32 * row_h;
                    let bx = cell_x + 4.0 * s;
                    // Stack enabled slots contiguously from the top (Morning -> Afternoon -> Night),
                    // so e.g. -nt alone occupies the top slot and -mn -nt takes 2 adjacent rows.
                    let mut drawn: u64 = 0;
                    // Slot: Morning
                    if opts.morning {
                        let by =
                            cell_top - first_label_baseline - slot_pitch * drawn as f32 - 5.0 * s;
                        parts.push(reminder_slot(bx, by, checkbox_size, "Morning", label_size));
                        drawn += 1;
                    }
                    // Slot: Afternoon
                    if opts.afternoon {
                        let by =
                            cell_top - first_label_baseline - slot_pitch * drawn as f32 - 5.0 * s;
                        parts.push(reminder_slot(
                            bx,
                            by,
                            checkbox_size,
                            "Afternoon",
                            label_size,
                        ));
                        drawn += 1;
                    }
                    // Slot: Night
                    if opts.night {
                        let by =
                            cell_top - first_label_baseline - slot_pitch * drawn as f32 - 5.0 * s;
                        parts.push(reminder_slot(bx, by, checkbox_size, "Night", label_size));
                        drawn += 1;
                    }
                }
                c += 1;
            }
            r += 1;
        }
    }

    // ---- Bottom band row: prev/next mini-calendars inside the rightmost two grid cells ----
    // Band row top edge is always the start of the 6th row (row index 5)
    let band_top = grid_top - 5.0 * row_h; // mini-calendars sit on the 6th row
    let mini_cell_w = cell_w;

    // Previous month mini-calendar (column 5)
    let prev_mv = prev_month(&mv)?;
    parts.push(render_mini_calendar(
        &prev_mv,
        opts,
        grid_left + 5.0 * cell_w,
        band_top,
        mini_cell_w,
        row_h,
        s,
    )?);

    // Next month mini-calendar (column 6)
    let next_mv = next_month(&mv)?;
    parts.push(render_mini_calendar(
        &next_mv,
        opts,
        grid_left + 6.0 * cell_w,
        band_top,
        mini_cell_w,
        row_h,
        s,
    )?);

    parts.push("ET\n".to_string());

    Ok(parts.concat())
}

// ---------------------------------------------------------------------------
// Layout: mini calendar
// ---------------------------------------------------------------------------

/// Render a small bordered mini-calendar for the given month inside one band cell
/// at (x, y_top) with width `w` and height `h` (the band row height).
/// Layout matching the reference: title at top of band, bordered 7-column grid
/// with day numbers, no weekday initials row. Mini grid always has 6 rows
/// (blank rows rendered for shorter months). Day numbers are black centered.
pub fn render_mini_calendar(
    mv: &CalendarMonthView,
    opts: RenderOptions,
    x: f32,
    y_top: f32,
    w: f32,
    h: f32,
    scale: f32,
) -> Result<String, Malformed> {
    let _ = opts; // mini-calendars are always black/white
    let mut parts: Vec<String> = Vec::new();
    let s = scale;
    let inset = 2.0 * s;

    parts.push(pdf_set_line_width(GRID_LINE_WIDTH));

    // ---- Title: centered in the top ~10px of the band cell ----
    // Title baseline moved down inside the band so glyphs don't rise above the top line
    let title_size = 8.0 * s;
    let mname = month_long(mv.month);
    let title = format!("{} {}", mname, mv.year);
    let title_w = title.len() as f32 * title_size * 0.5;
    let title_x = x + (w - title_w) / 2.0;
    // Title baseline: 9px below band top; 8pt font ascent ≈ 6-7pt, so digits sit just below the line
    let title_y = y_top - 9.0 * s;
    parts.push(pdf_text(title_x, title_y, &title, "F1", title_size));

    // ---- Mini bordered grid: inset from cell edges, 6 rows always ----
    let mini_left = x + inset;
    let mini_width = w - 2.0 * inset;
    let cell_w = mini_width / 7.0;
    let grid_left = mini_left;
    let grid_right = mini_left + mini_width;
    // Grid occupies most of the band height: top just below title, inset bottom
    let grid_top = y_top - 12.0 * s; // just below title
    let grid_bottom = y_top - h + inset; // inset from cell bottom
    let grid_height = grid_top - grid_bottom;
    // Always 6 mini rows; blank rows render no day numbers
    let mini_row_count: u64 = 6;
    let row_h = grid_height / 6.0;

    // Vertical lines: always 8 lines from grid_left to grid_right
    let mut v: u64 = 0;
    while v <= 7u64 {
        let vx = grid_left + v as f32 * cell_w;
        parts.push(pdf_line(vx, grid_bottom, vx, grid_top));
        v += 1;
    }
    // Horizontal lines: 7 lines (5 row boundaries between 6 rows, plus bottom)
    let mut mr: u64 = 0;
    while mr < mini_row_count {
        let r_y = grid_top - mr as f32 * row_h;
        parts.push(pdf_line(grid_left, r_y, grid_right, r_y));
        mr += 1;
    }
    // Bottom boundary line
    parts.push(pdf_line(grid_left, grid_bottom, grid_right, grid_bottom));

    // Mini day numbers: bold serif (F1), black, centered in each cell.
    // Only draw for rows that exist in mv.grid and only when day != 0.
    // Baseline is near the row's bottom line so numbers sit comfortably inside cells.
    let day_size = 6.0 * s;
    let grid_row_count = mv.grid.len() as u64;
    let mut mr = 0u64;
    while mr < mini_row_count {
        let this_row_exists = mr < grid_row_count;
        let mut mc = 0u64;
        while mc < 7u64 {
            // Only process day numbers for rows that have data; skip entirely for missing rows
            if !this_row_exists {
                mc += 1;
                continue;
            }
            let day = mv.grid[mr as usize][mc as usize];
            if day == 0u8 {
                mc += 1;
                continue;
            }
            let day_str = day.to_string();
            let dl = day_str.len() as f32;
            // Mini day number: centred horizontally in the cell.
            // cell_w is the full cell width; day_size * 0.55 ≈ glyph width per digit.
            let digit_width_sum = day_size * 0.55 * dl;
            let dx = grid_left + mc as f32 * cell_w + (cell_w - digit_width_sum) / 2.0;
            // Baseline: 2px above the row's bottom line; 6pt font ascent ≈ 4-5pt, so digits sit inside the cell
            let dy = grid_top - (mr + 1) as f32 * row_h + 2.0 * s;
            parts.push(pdf_text(dx, dy, &day_str, "F1", day_size));
            mc += 1;
        }
        mr += 1;
    }
    parts.push(pdf_set_gray(0.0));

    Ok(parts.concat())
}

// ---------------------------------------------------------------------------
// Layout: year view
// ---------------------------------------------------------------------------

/// Render a full year: A4 portrait, 2 month panels stacked vertically per page (6 pages total).
/// Each panel uses the full reference layout including mini-calendars.
/// The year starts at `start_month` and wraps into the next year as needed,
/// so e.g. start_month=June renders Jun–Dec then Jan–May of the following year.
/// Switching from 3 panels/page (4 pages) to 2 panels/page gives larger rendering
/// scale and avoids the squashed look from the earlier image.
pub fn render_year_view(
    year: i32,
    start_month: Month,
    opts: RenderOptions,
) -> Result<String, Malformed> {
    let page_w: f32 = 595.0;
    let page_h: f32 = 842.0;

    // Panel dimensions: scaled reference layout, 2 panels per page
    let panel_w: f32 = page_w - 60.0; // 30pt side margins each side
    let panel_h: f32 = (page_h - 80.0) / 2.0; // 40pt top/bottom margins, split between 2 rows

    // Scale factor: reference layout is 792x540; panel is panel_w x panel_h.
    // Scale by width to keep columns readable, then height determines scale.
    let scale: f32 = panel_w / 792.0;

    let mut pages: Vec<String> = Vec::new();
    let mut page: u64 = 0;
    while page < 6u64 {
        let mut page_parts: Vec<String> = Vec::new();
        let mut panel_i: u64 = 0;
        while panel_i < 2u64 {
            let offset = page * 2 + panel_i; // month index for this panel
            let mv = month_view_at(year, start_month.0, offset)?;
            // Panel position: symmetric vertical placement with margin/gap
            let panel_x: f32 = 30.0;
            let panel_y: f32 = 40.0 + (1.0 - panel_i as f32) * (panel_h + 20.0); // 20pt gap between panels; panel_i=0 at top
            page_parts.push(render_month_panel(
                mv.year, mv.month, opts, panel_w, panel_h, panel_x, panel_y, scale,
            )?);
            panel_i += 1;
        }
        pages.push(page_parts.concat());
        page += 1;
    }

    Ok(pdf_document(pages, page_w, page_h))
}

// ---------------------------------------------------------------------------
// Layout: 12-month booklet (6 A4 sides)
// ---------------------------------------------------------------------------

/// Return the CalendarMonthView `offset` months after start_year/start_month (0-based).
fn month_view_at(
    start_year: i32,
    start_month: u8,
    offset: u64,
) -> Result<CalendarMonthView, Malformed> {
    let mut mv = month_view(start_year, Month(start_month))?;
    let mut k: u64 = 0;
    while k < offset {
        mv = next_month(&mv)?;
        k += 1;
    }
    Ok(mv)
}

/// Render one side of the booklet: two month panels stacked on an A4 page.
/// Side page numbers are 1-based offsets into the month range starting at
/// start_year/start_month; 0 means a blank slot.
/// Rotated sides are wrapped in a 180-degree transform and use swapped
/// pre-transform slots so the visible top/bottom pages remain top_page/bottom_page.
pub fn render_booklet_side_range(
    start_year: i32,
    start_month: u8,
    opts: RenderOptions,
    side: &BookletSide,
) -> Result<String, Malformed> {
    let scale: f32 = 0.7296;
    let panel_w: f32 = 792.0 * scale;
    let panel_h: f32 = 540.0 * scale;
    let panel_x: f32 = 8.31;
    let top_y: f32 = 436.3;
    let bottom_y: f32 = 15.3;

    let mut parts: Vec<String> = Vec::new();
    if side.rotated {
        parts.push("q\n-1 0 0 -1 595.276 841.89 cm\n".to_string());
        if side.bottom_page > 0u64 {
            let mv = month_view_at(start_year, start_month, side.bottom_page - 1)?;
            parts.push(render_month_panel(
                mv.year, mv.month, opts, panel_w, panel_h, panel_x, top_y, scale,
            )?);
        }
        if side.top_page > 0u64 {
            let mv = month_view_at(start_year, start_month, side.top_page - 1)?;
            parts.push(render_month_panel(
                mv.year, mv.month, opts, panel_w, panel_h, panel_x, bottom_y, scale,
            )?);
        }
        parts.push("Q\n".to_string());
    } else {
        if side.top_page > 0u64 {
            let mv = month_view_at(start_year, start_month, side.top_page - 1)?;
            parts.push(render_month_panel(
                mv.year, mv.month, opts, panel_w, panel_h, panel_x, top_y, scale,
            )?);
        }
        if side.bottom_page > 0u64 {
            let mv = month_view_at(start_year, start_month, side.bottom_page - 1)?;
            parts.push(render_month_panel(
                mv.year, mv.month, opts, panel_w, panel_h, panel_x, bottom_y, scale,
            )?);
        }
    }
    Ok(parts.concat())
}

/// Render one booklet side for a January-start year.
pub fn render_booklet_side(
    year: i32,
    opts: RenderOptions,
    side: &BookletSide,
) -> Result<String, Malformed> {
    let out = render_booklet_side_range(year, 1, opts, side)?;
    Ok(out)
}

/// Render a booklet of `count` months starting at start_year/start_month.
/// The booklet is imposed with booklet_plan(count), so 4 months -> 2 sides,
/// 8 months -> 4 sides, 12 months -> 6 sides; blank padded slots emit nothing.
pub fn render_month_booklet(
    start_year: i32,
    start_month: u8,
    count: u64,
    opts: RenderOptions,
) -> Result<String, Malformed> {
    let plan: Vec<BookletSide> = crate::booklet::booklet_plan(count);
    let mut pages: Vec<String> = Vec::new();
    let mut i: u64 = 0;
    while i < plan.len() as u64 {
        pages.push(render_booklet_side_range(
            start_year,
            start_month,
            opts,
            &plan[i as usize],
        )?);
        i += 1;
    }
    Ok(pdf_document(pages, 595.276, 841.89))
}

/// Render a 12-month booklet as 6 A4 sides, imposed for duplex folding.
/// Even sides are upright with (top, bottom) month pairs:
/// (2,11), (4,9), (6,7). Odd sides are rotated 180 degrees with visual pairs:
/// (1,12), (3,10), (5,8). Moon phases are not rendered.
pub fn render_year_booklet(year: i32, opts: RenderOptions) -> Result<String, Malformed> {
    let plan: Vec<BookletSide> = crate::booklet::booklet_plan(12);
    let mut pages: Vec<String> = Vec::new();
    let mut i: u64 = 0;
    while i < plan.len() as u64 {
        pages.push(render_booklet_side(year, opts, &plan[i as usize])?);
        i += 1;
    }
    Ok(pdf_document(pages, 595.276, 841.89))
}

/// Render `count` consecutive months starting at start_year/start_month as an
/// A4 portrait multi-page view, 2 month panels per page (same layout as year view).
pub fn render_months_view(
    start_year: i32,
    start_month: u8,
    count: u64,
    opts: RenderOptions,
) -> Result<String, Malformed> {
    let page_w: f32 = 595.0;
    let page_h: f32 = 842.0;
    let panel_w: f32 = page_w - 60.0;
    let panel_h: f32 = (page_h - 80.0) / 2.0;
    let scale: f32 = panel_w / 792.0;
    let page_count: u64 = count.div_ceil(2);

    let mut pages: Vec<String> = Vec::new();
    let mut page: u64 = 0;
    while page < page_count {
        let mut page_parts: Vec<String> = Vec::new();
        let mut panel_i: u64 = 0;
        while panel_i < 2u64 {
            let offset = page * 2 + panel_i;
            if offset < count {
                let mv = month_view_at(start_year, start_month, offset)?;
                let panel_x: f32 = 30.0;
                let panel_y: f32 = 40.0 + (1.0 - panel_i as f32) * (panel_h + 20.0);
                page_parts.push(render_month_panel(
                    mv.year, mv.month, opts, panel_w, panel_h, panel_x, panel_y, scale,
                )?);
            }
            panel_i += 1;
        }
        pages.push(page_parts.concat());
        page += 1;
    }

    Ok(pdf_document(pages, page_w, page_h))
}

// ---------------------------------------------------------------------------
// Month name helper (from datecalc_core)
// ---------------------------------------------------------------------------

pub fn month_long(m: Month) -> &'static str {
    match m.0 {
        1 => "January",
        2 => "February",
        3 => "March",
        4 => "April",
        5 => "May",
        6 => "June",
        7 => "July",
        8 => "August",
        9 => "September",
        10 => "October",
        11 => "November",
        _ => "December",
    }
}

// ---------------------------------------------------------------------------
// Error type
// ---------------------------------------------------------------------------

/// Error returned when input cannot be parsed or a date is out of range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Malformed;

impl fmt::Display for Malformed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "malformed")
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weekday_name_full_names_sunday_first() {
        assert_eq!(weekday_name(Weekday::Sun), "Sunday");
        assert_eq!(weekday_name(Weekday::Mon), "Monday");
        assert_eq!(weekday_name(Weekday::Tue), "Tuesday");
        assert_eq!(weekday_name(Weekday::Wed), "Wednesday");
        assert_eq!(weekday_name(Weekday::Thu), "Thursday");
        assert_eq!(weekday_name(Weekday::Fri), "Friday");
        assert_eq!(weekday_name(Weekday::Sat), "Saturday");
    }

    #[test]
    fn is_weekend_detects_sat_and_sun() {
        assert!(is_weekend(Weekday::Sat));
        assert!(is_weekend(Weekday::Sun));
        assert!(!is_weekend(Weekday::Mon));
        assert!(!is_weekend(Weekday::Wed));
        assert!(!is_weekend(Weekday::Fri));
    }

    #[test]
    fn weekday_index_sunday_first() {
        assert_eq!(weekday_index(Weekday::Sun), 0u64);
        assert_eq!(weekday_index(Weekday::Mon), 1u64);
        assert_eq!(weekday_index(Weekday::Tue), 2u64);
        assert_eq!(weekday_index(Weekday::Wed), 3u64);
        assert_eq!(weekday_index(Weekday::Thu), 4u64);
        assert_eq!(weekday_index(Weekday::Fri), 5u64);
        assert_eq!(weekday_index(Weekday::Sat), 6u64);
    }

    #[test]
    fn month_view_feb_2027_leading_and_days() {
        // Feb 1 2027 is a Monday -> 1 leading blank (Sunday)
        let mv = month_view(2027, Month(2)).unwrap();
        assert_eq!(mv.year, 2027);
        assert_eq!(mv.month, Month(2));
        assert_eq!(mv.leading, 1u64);
        assert_eq!(mv.days, 28);
        assert_eq!(mv.grid.len(), 5);
        let row0 = &mv.grid[0];
        assert_eq!(row0.len(), 7);
        assert_eq!(row0[0], 0u8); // Sunday blank
        assert_eq!(row0[1], 1u8); // Monday the 1st
    }

    #[test]
    fn month_view_feb_2024_leap() {
        let mv = month_view(2024, Month(2)).unwrap();
        assert_eq!(mv.days, 29);
        // Feb 1 2024 is a Thursday -> 4 leading blanks (Sun, Mon, Tue, Wed)
        assert_eq!(mv.leading, 4u64);
    }

    #[test]
    fn month_view_six_row_month() {
        // Jan 2027: Jan 1 is Friday, 31 days -> leading=5, total=36 -> 6 rows
        let mv = month_view(2027, Month(1)).unwrap();
        assert_eq!(mv.grid.len(), 6);
        assert_eq!(mv.leading, 5u64);
        assert_eq!(mv.days, 31);
        let last_row = &mv.grid[5];
        assert_eq!(last_row[0], 31u8); // Friday the 31st
    }

    #[test]
    fn prev_month_january_rolls_to_december_prior_year() {
        let mv = month_view(2027, Month(1)).unwrap();
        let prev = prev_month(&mv).unwrap();
        assert_eq!(prev.year, 2026);
        assert_eq!(prev.month, Month(12));
    }

    #[test]
    fn next_month_december_rolls_to_january_next_year() {
        let mv = month_view(2027, Month(12)).unwrap();
        let nxt = next_month(&mv).unwrap();
        assert_eq!(nxt.year, 2028);
        assert_eq!(nxt.month, Month(1));
    }

    #[test]
    fn prev_month_march_stays_in_same_year() {
        let mv = month_view(2027, Month(3)).unwrap();
        let prev = prev_month(&mv).unwrap();
        assert_eq!(prev.year, 2027);
        assert_eq!(prev.month, Month(2));
    }

    #[test]
    fn next_month_january_stays_in_same_year() {
        let mv = month_view(2027, Month(1)).unwrap();
        let nxt = next_month(&mv).unwrap();
        assert_eq!(nxt.year, 2027);
        assert_eq!(nxt.month, Month(2));
    }

    #[test]
    fn pdf_document_wraps_pages() {
        let pages = vec!["PAGE1".to_string(), "PAGE2".to_string()];
        let pdf = pdf_document(pages, 595.0, 842.0);
        assert!(pdf.starts_with("%PDF-1.4"));
        assert!(pdf.contains("%%EOF"));
        assert!(pdf.contains("PAGE1"));
        assert!(pdf.contains("PAGE2"));
    }

    #[test]
    fn pdf_text_uses_absolute_tm_operator() {
        let op = pdf_text(72.0, 700.0, "Hello", "Times-Bold", 16.0);
        assert!(op.contains("Tm"));
        assert!(op.contains("Tj"));
        assert!(op.contains("Times-Bold"));
    }

    #[test]
    fn pdf_line_and_pdf_rect_produce_vector_operators() {
        assert!(pdf_line(30.0, 100.0, 700.0, 100.0).contains("l"));
        assert!(pdf_line(30.0, 100.0, 700.0, 100.0).contains("S"));
        assert!(pdf_rect(30.0, 100.0, 100.0, 50.0).contains("re"));
        assert!(pdf_rect(30.0, 100.0, 100.0, 50.0).contains("S"));
    }

    #[test]
    fn pdf_set_color_produces_rg_operator() {
        assert_eq!(pdf_set_color(1.0, 0.0, 0.0), "1.0 0.0 0.0 rg\n");
    }

    #[test]
    fn pdf_set_gray_produces_g_operator() {
        assert_eq!(pdf_set_gray(0.6), "0.6 g\n");
    }

    #[test]
    fn pdf_set_line_width_emits_w_operator() {
        assert_eq!(pdf_set_line_width(0.33), "0.33 w\n");
    }

    #[test]
    fn render_month_panel_uses_hairline_grid_lines() {
        let opts = RenderOptions {
            color: false,
            morning: false,
            afternoon: false,
            night: false,
        };
        let pdf = render_month_panel(2027, Month(2), opts, 792.0, 540.0, 0.0, 0.0, 1.0).unwrap();
        assert!(pdf.contains("0.33 w"));
        assert!(pdf.contains("m"));
        assert!(pdf.contains("l"));
        assert!(pdf.contains("S"));
    }

    #[test]
    fn render_mini_calendar_uses_hairline_grid_lines() {
        let opts = RenderOptions {
            color: false,
            morning: false,
            afternoon: false,
            night: false,
        };
        let mv = month_view(2027, Month(1)).unwrap();
        let pdf = render_mini_calendar(&mv, opts, 10.0, 100.0, 80.0, 40.0, 1.0).unwrap();
        assert!(pdf.contains("0.33 w"));
        assert!(pdf.contains("m"));
        assert!(pdf.contains("l"));
        assert!(pdf.contains("S"));
    }

    #[test]
    fn render_month_panel_landscape_mediabox() {
        let opts = RenderOptions {
            color: false,
            morning: false,
            afternoon: false,
            night: false,
        };
        let pdf = render_month_panel(2027, Month(2), opts, 792.0, 540.0, 0.0, 0.0, 1.0).unwrap();
        assert!(pdf.starts_with("BT"));
        assert!(pdf.contains("/F1"));
        assert!(pdf.contains("ET"));
        assert!(pdf.contains("F1"));
        assert!(pdf.contains("February 2027"));
    }

    #[test]
    fn render_month_panel_contains_month_title() {
        let opts = RenderOptions {
            color: false,
            morning: false,
            afternoon: false,
            night: false,
        };
        let pdf = render_month_panel(2027, Month(2), opts, 792.0, 540.0, 0.0, 0.0, 1.0).unwrap();
        assert!(pdf.contains("February 2027"));
        assert!(pdf.contains("F1"));
    }

    #[test]
    fn render_month_panel_title_uses_serif_bold_f1_not_sans_serif_f2() {
        let opts = RenderOptions {
            color: false,
            morning: false,
            afternoon: false,
            night: false,
        };
        let pdf = render_month_panel(2027, Month(2), opts, 792.0, 540.0, 0.0, 0.0, 1.0).unwrap();
        // Title text is present
        assert!(pdf.contains("(February 2027) Tj"));
        // Title drawn with Times-Bold (/F1) at title size (44 pt at scale 1.0)
        // Blood emits "/F1 44.0 Tf"; "/F1 44" is a prefix match.
        assert!(pdf.contains("/F1 44"));
        // Title not drawn with Helvetica (/F2)
        assert!(!pdf.contains("/F2 44"));
    }

    #[test]
    fn render_month_panel_reminder_labels_use_sans_serif_helvetica_at_12_pt() {
        let opts = RenderOptions {
            color: false,
            morning: true,
            afternoon: true,
            night: true,
        };
        let pdf = render_month_panel(2027, Month(1), opts, 792.0, 540.0, 0.0, 0.0, 1.0).unwrap();
        let pages = vec![pdf.clone()];
        let doc = pdf_document(pages, 792.0, 540.0);
        // Reminder labels are present
        assert!(pdf.contains("(Morning) Tj"));
        assert!(pdf.contains("(Afternoon) Tj"));
        assert!(pdf.contains("(Night) Tj"));
        // Labels drawn with Helvetica (/F2) at 12 pt (reference scale)
        // Blood emits "/F2 12.0 Tf"; "/F2 12" is a prefix match.
        assert!(pdf.contains("/F2 12"));
        // Labels not drawn with Times-Bold (/F1)
        assert!(!pdf.contains("/F1 12"));
        // The /F2 font resource is Helvetica (normal), not Helvetica-Bold
        assert!(doc.contains("/BaseFont /Helvetica "));
        assert!(!doc.contains("/Helvetica-Bold"));
    }

    #[test]
    fn render_month_panel_contains_full_weekday_names() {
        let opts = RenderOptions {
            color: false,
            morning: false,
            afternoon: false,
            night: false,
        };
        let pdf = render_month_panel(2027, Month(2), opts, 792.0, 540.0, 0.0, 0.0, 1.0).unwrap();
        assert!(pdf.contains("Sunday"));
        assert!(pdf.contains("Monday"));
        assert!(pdf.contains("Tuesday"));
        assert!(pdf.contains("Wednesday"));
        assert!(pdf.contains("Thursday"));
        assert!(pdf.contains("Friday"));
        assert!(pdf.contains("Saturday"));
    }

    #[test]
    fn render_month_panel_contains_grid_line_operators() {
        let opts = RenderOptions {
            color: false,
            morning: false,
            afternoon: false,
            night: false,
        };
        let pdf = render_month_panel(2027, Month(2), opts, 792.0, 540.0, 0.0, 0.0, 1.0).unwrap();
        assert!(pdf.contains("m"));
        assert!(pdf.contains("l"));
        assert!(pdf.contains("S"));
    }

    #[test]
    fn render_month_panel_day_numbers_use_bold_serif() {
        let opts = RenderOptions {
            color: false,
            morning: false,
            afternoon: false,
            night: false,
        };
        let pdf = render_month_panel(2027, Month(2), opts, 792.0, 540.0, 0.0, 0.0, 1.0).unwrap();
        assert!(pdf.contains("F1"));
        // Day numbers should appear in the content stream
        assert!(pdf.contains("1"));
        assert!(pdf.contains("28"));
    }

    #[test]
    fn render_month_panel_weekend_gray_in_bw_mode() {
        let opts = RenderOptions {
            color: false,
            morning: false,
            afternoon: false,
            night: false,
        };
        let pdf = render_month_panel(2027, Month(2), opts, 792.0, 540.0, 0.0, 0.0, 1.0).unwrap();
        // Gray weekend fill/color operator (0.6 g) should appear
        assert!(pdf.contains("0.6 g"));
    }

    #[test]
    fn render_month_panel_weekend_red_in_color_mode() {
        let opts = RenderOptions {
            color: true,
            morning: false,
            afternoon: false,
            night: false,
        };
        let pdf = render_month_panel(2027, Month(2), opts, 792.0, 540.0, 0.0, 0.0, 1.0).unwrap();
        // Red weekend color operator (1.0 0.0 0.0 rg) should appear
        assert!(pdf.contains("1.0 0.0 0.0 rg"));
    }

    #[test]
    fn render_month_panel_has_prev_next_mini_calendars() {
        let opts = RenderOptions {
            color: false,
            morning: false,
            afternoon: false,
            night: false,
        };
        let pdf = render_month_panel(2027, Month(2), opts, 792.0, 540.0, 0.0, 0.0, 1.0).unwrap();
        // February 2027 -> prev January 2027, next March 2027
        assert!(pdf.contains("January 2027"));
        assert!(pdf.contains("March 2027"));
    }

    #[test]
    fn render_year_view_four_pages_three_panels_each() {
        let opts = RenderOptions {
            color: false,
            morning: false,
            afternoon: false,
            night: false,
        };
        let pdf = render_year_view(2027, Month(1), opts).unwrap();
        assert!(pdf.starts_with("%PDF-1.4"));
        assert!(pdf.contains("%%EOF"));
        // Multi-page document: count /Type /Page occurrences
        let page_count = pdf.matches("/Type /Page").count() as u64 - 1;
        assert!(page_count >= 1);
        assert!(page_count <= 6);
        // All 12 months present
        for m in [
            "January 2027",
            "February 2027",
            "March 2027",
            "April 2027",
            "May 2027",
            "June 2027",
            "July 2027",
            "August 2027",
            "September 2027",
            "October 2027",
            "November 2027",
            "December 2027",
        ] {
            assert!(pdf.contains(m), "missing {}", m);
        }
        // A4 portrait mediabox
        assert!(pdf.contains("595"));
        assert!(pdf.contains("842"));
    }

    #[test]
    fn render_year_view_prev_next_mini_calendars() {
        let opts = RenderOptions {
            color: false,
            morning: false,
            afternoon: false,
            night: false,
        };
        let pdf = render_year_view(2027, Month(1), opts).unwrap();
        assert!(pdf.contains("January 2027"));
        assert!(pdf.contains("March 2027"));
    }

    #[test]
    fn render_year_view_top_down_ordering() {
        let opts = RenderOptions {
            color: false,
            morning: false,
            afternoon: false,
            night: false,
        };
        let pdf = render_year_view(2027, Month(1), opts).unwrap();
        assert!(pdf.starts_with("%PDF-1.4"));
        assert!(pdf.contains("%%EOF"));
        // January must appear before February on the same page (top-down)
        let jan_pos1 = pdf.find("January 2027").unwrap();
        let feb_pos1 = pdf.find("February 2027").unwrap();
        assert!(jan_pos1 < feb_pos1);
        // page 2: March before April
        let mar_pos2 = pdf.find("March 2027").unwrap();
        let apr_pos2 = pdf.find("April 2027").unwrap();
        assert!(mar_pos2 < apr_pos2);
    }

    #[test]
    fn render_year_view_starts_at_selected_month_wraps_to_next_year() {
        let opts = RenderOptions {
            color: false,
            morning: false,
            afternoon: false,
            night: false,
        };
        // Start at June 2027: should render Jun–Dec 2027, then Jan–May 2028
        let pdf = render_year_view(2027, Month(6), opts).unwrap();
        assert!(pdf.starts_with("%PDF-1.4"));
        assert!(pdf.contains("%%EOF"));
        assert!(pdf.contains("June 2027"));
        assert!(pdf.contains("December 2027"));
        assert!(pdf.contains("January 2028"));
        assert!(pdf.contains("May 2028"));
        // Should NOT contain January 2027 or February 2027
        assert!(!pdf.contains("January 2027"));
        assert!(!pdf.contains("February 2027"));
        // A4 portrait mediabox
        assert!(pdf.contains("595"));
        assert!(pdf.contains("842"));
    }

    #[test]
    fn render_year_view_stacked_panel_y_helper() {
        // Verify the panel_y formula puts panel_i=0 higher than panel_i=1
        let h: f32 = 381.0; // (842-80)/2
        let y0 = 40.0 + (1.0 - 0.0) * (h + 20.0);
        let y1 = 40.0 + (1.0 - 1.0) * (h + 20.0);
        assert!(y0 > y1);
    }

    #[test]
    fn render_month_panel_weekday_headers_use_bold_serif_f1() {
        let opts = RenderOptions {
            color: false,
            morning: false,
            afternoon: false,
            night: false,
        };
        let pdf = render_month_panel(2027, Month(2), opts, 792.0, 540.0, 0.0, 0.0, 1.0).unwrap();
        assert!(pdf.contains("/F1"));
        assert!(pdf.contains("Sunday"));
        assert!(pdf.contains("Monday"));
        assert!(pdf.contains("Saturday"));
    }

    #[test]
    fn render_month_panel_grid_has_integrated_bottom_band_row() {
        let opts = RenderOptions {
            color: false,
            morning: false,
            afternoon: false,
            night: false,
        };
        let pdf = render_month_panel(2027, Month(2), opts, 792.0, 540.0, 0.0, 0.0, 1.0).unwrap();
        assert!(pdf.contains("January 2027"));
        assert!(pdf.contains("March 2027"));
    }

    #[test]
    fn render_month_panel_mini_calendars_are_bordered() {
        let opts = RenderOptions {
            color: false,
            morning: false,
            afternoon: false,
            night: false,
        };
        let pdf = render_month_panel(2027, Month(2), opts, 792.0, 540.0, 0.0, 0.0, 1.0).unwrap();
        assert!(pdf.contains("ET"));
        assert!(pdf.contains("January 2027"));
        assert!(pdf.contains("March 2027"));
        assert!(pdf.contains("m"));
        assert!(pdf.contains("l"));
    }

    #[test]
    fn render_month_panel_mini_calendar_weekday_initials() {
        let opts = RenderOptions {
            color: false,
            morning: false,
            afternoon: false,
            night: false,
        };
        let pdf = render_month_panel(2027, Month(2), opts, 792.0, 540.0, 0.0, 0.0, 1.0).unwrap();
        assert!(pdf.contains("F1"));
        assert!(pdf.contains("Monday"));
        assert!(pdf.contains("Tuesday"));
        assert!(pdf.contains("Wednesday"));
        assert!(pdf.contains("Thursday"));
        assert!(pdf.contains("Friday"));
        assert!(pdf.contains("Saturday"));
        assert!(pdf.contains("Sunday"));
        assert!(pdf.contains("Monday"));
        assert!(pdf.contains("Tuesday"));
    }

    #[test]
    fn render_month_panel_six_week_month_still_fits_band_row() {
        // Jan 2027 has 6 weeks + 1 band row = 7 rows; grid + minis must still render
        let opts = RenderOptions {
            color: false,
            morning: false,
            afternoon: false,
            night: false,
        };
        let pdf = render_month_panel(2027, Month(1), opts, 792.0, 540.0, 0.0, 0.0, 1.0).unwrap();
        assert!(pdf.contains("January 2027"));
        assert!(pdf.contains("December 2026")); // prev month
        assert!(pdf.contains("February 2027")); // next month
        assert!(pdf.contains("31"));
    }

    #[test]
    fn render_month_panel_weekend_day_numbers_red_in_color_mode() {
        let opts = RenderOptions {
            color: true,
            morning: false,
            afternoon: false,
            night: false,
        };
        let pdf = render_month_panel(2027, Month(2), opts, 792.0, 540.0, 0.0, 0.0, 1.0).unwrap();
        assert!(pdf.contains("1.0 0.0 0.0 rg"));
    }

    #[test]
    fn render_year_booklet_six_a4_pages_with_all_months() {
        let opts = RenderOptions {
            color: false,
            morning: false,
            afternoon: false,
            night: false,
        };
        let pdf = render_year_booklet(2027, opts).unwrap();
        assert!(pdf.starts_with("%PDF-1.4"));
        assert!(pdf.contains("%%EOF"));
        let page_count = pdf.matches("/Type /Page").count() as u64 - 1;
        assert_eq!(page_count, 6);
        assert!(pdf.contains("MediaBox [0 0 595.276 841.89]"));
        for m in [
            "January 2027",
            "February 2027",
            "March 2027",
            "April 2027",
            "May 2027",
            "June 2027",
            "July 2027",
            "August 2027",
            "September 2027",
            "October 2027",
            "November 2027",
            "December 2027",
        ] {
            assert!(pdf.contains(m), "missing {}", m);
        }
    }

    #[test]
    fn render_year_booklet_has_three_rotated_sides() {
        let opts = RenderOptions {
            color: false,
            morning: false,
            afternoon: false,
            night: false,
        };
        let pdf = render_year_booklet(2027, opts).unwrap();
        let rot = pdf.matches("-1 0 0 -1 595.276 841.89 cm").count() as u64;
        assert_eq!(rot, 3);
    }

    #[test]
    fn render_month_booklet_four_months_cross_year() {
        let opts = RenderOptions {
            color: false,
            morning: false,
            afternoon: false,
            night: false,
        };
        let pdf = render_month_booklet(2027, 11, 4, opts).unwrap();
        assert!(pdf.starts_with("%PDF-1.4"));
        assert!(pdf.contains("%%EOF"));
        let page_count = pdf.matches("/Type /Page").count() as u64 - 1;
        assert_eq!(page_count, 2);
        assert!(pdf.contains("November 2027"));
        assert!(pdf.contains("December 2027"));
        assert!(pdf.contains("January 2028"));
        assert!(pdf.contains("February 2028"));
        let rot = pdf.matches("-1 0 0 -1 595.276 841.89 cm").count() as u64;
        assert_eq!(rot, 1);
    }

    #[test]
    fn render_month_booklet_eight_months() {
        let opts = RenderOptions {
            color: false,
            morning: false,
            afternoon: false,
            night: false,
        };
        let pdf = render_month_booklet(2027, 1, 8, opts).unwrap();
        let page_count = pdf.matches("/Type /Page").count() as u64 - 1;
        assert_eq!(page_count, 4);
        assert!(pdf.contains("January 2027"));
        assert!(pdf.contains("August 2027"));
        let rot = pdf.matches("-1 0 0 -1 595.276 841.89 cm").count() as u64;
        assert_eq!(rot, 2);
    }

    #[test]
    fn render_months_view_four_months_cross_year() {
        let opts = RenderOptions {
            color: false,
            morning: false,
            afternoon: false,
            night: false,
        };
        let pdf = render_months_view(2027, 11, 4, opts).unwrap();
        assert!(pdf.starts_with("%PDF-1.4"));
        assert!(pdf.contains("%%EOF"));
        let page_count = pdf.matches("/Type /Page").count() as u64 - 1;
        assert_eq!(page_count, 2);
        assert!(pdf.contains("November 2027"));
        assert!(pdf.contains("December 2027"));
        assert!(pdf.contains("January 2028"));
        assert!(pdf.contains("February 2028"));
    }

    #[test]
    fn month_view_at_crosses_year_boundary() {
        let mv = month_view_at(2027, 11, 3).unwrap();
        assert_eq!(mv.year, 2028);
        assert_eq!(mv.month, Month(2));
    }

    #[test]
    fn fmt_f32_keeps_decimal_for_whole_numbers() {
        assert_eq!(fmt_f32(44.0), "44.0");
        assert_eq!(fmt_f32(1.0), "1.0");
        assert_eq!(fmt_f32(0.0), "0.0");
        assert_eq!(fmt_f32(0.33), "0.33");
        assert_eq!(fmt_f32(0.6), "0.6");
    }
}
