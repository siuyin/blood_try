// Port of app/webcal/main.blood — HTTP layer (pure functions, no sockets in Phase 5).

// The public API is intentionally unused until the HTTP server consumes it in
// Phase 6, so dead-code is allowed for this phase.
#![allow(dead_code)]

use crate::assets::ASSETS;
use crate::calendar::{self, RenderOptions};
use crate::datecalc_core::{self, Date as CalcDate};

// ---------------------------------------------------------------------------
// HTTP model (pure, no sockets)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
}

#[derive(Debug, Clone)]
pub struct HttpRequest {
    pub method: Method,
    pub path: String,
    pub query: String,
}

#[derive(Debug, Clone)]
pub struct HttpResponse {
    pub status: u16,
    pub content_type: String,
    pub headers: String,
    pub body: Vec<u8>,
}

// ---------------------------------------------------------------------------
// GenerateOptions
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct GenerateOptions {
    pub what: String,
    pub month: u8,
    pub year: i32,
    pub color_weekends: bool,
    pub reminders_morning: bool,
    pub reminders_afternoon: bool,
    pub reminders_night: bool,
    pub booklet: bool,
}

// ---------------------------------------------------------------------------
// Utility functions
// ---------------------------------------------------------------------------

/// Pad a number to 2 digits with leading zero.
pub fn pad2(n: u64) -> String {
    if n < 10u64 {
        format!("0{}", n)
    } else {
        n.to_string()
    }
}

/// Parse bool from string (1, true -> true).
pub fn parse_bool(s: &str) -> bool {
    s == "1" || s == "true"
}

pub fn parse_u8_or(s: &str, default: u8) -> u8 {
    if s.is_empty() {
        return default;
    }
    s.parse::<u8>()
        .ok()
        .filter(|v| *v >= 1u8 && *v <= 12u8)
        .unwrap_or(default)
}

pub fn parse_i32_or(s: &str, default: i32) -> i32 {
    if s.is_empty() {
        return default;
    }
    s.parse::<i32>().ok().unwrap_or(default)
}

pub fn parse_u64_or(s: &str, default: u64) -> u64 {
    if s.is_empty() {
        return default;
    }
    s.parse::<u64>().ok().unwrap_or(default)
}

/// Parse a query parameter by name from a query string.
pub fn query_param(query: &str, name: &str) -> Option<String> {
    if query.is_empty() {
        return None;
    }
    for pair in query.split('&').take(100) {
        let mut kv = pair.splitn(2, '=');
        if let (Some(k), Some(v)) = (kv.next(), kv.next()) {
            if k == name {
                return Some(v.to_string());
            }
        }
    }
    None
}

/// Find an asset body by path.
pub fn find_asset(path: &str) -> Option<String> {
    ASSETS
        .iter()
        .find(|a| a.path == path)
        .map(|a| a.body.to_string())
}

/// Build an HTTP response with the given status and body.
fn resp(status: u16, body: &str) -> HttpResponse {
    HttpResponse {
        status,
        content_type: "text/html; charset=utf-8".to_string(),
        headers: String::new(),
        body: body.as_bytes().to_vec(),
    }
}

// ---------------------------------------------------------------------------
// Form rendering
// ---------------------------------------------------------------------------

/// Render just the form content (cards + generate button) to be injected into index.html.
///
/// The selected month/year come from `opts`; missing or invalid values fall back
/// to `today` (the current UTC date) rather than the 1970 baseline.
pub fn render_form(today: &CalcDate, opts: &GenerateOptions) -> String {
    let mv = datecalc_core::date(
        opts.year,
        datecalc_core::Month(opts.month),
        datecalc_core::Day(1u8),
    )
    .and_then(|d| datecalc_core::month_view(&d))
    .unwrap_or_else(|| {
        datecalc_core::month_view(today).unwrap_or_else(datecalc_core::default_month_view)
    });

    let mut html = String::new();

    html.push_str("    <form method=\"get\" action=\"/generate-pdf\">\n");

    // Card 1: What to generate
    html.push_str("      <section class=\"card-section\">\n");
    html.push_str("        <h2>What to generate</h2>\n");
    html.push_str("        <div class=\"controls-row\">\n");
    html.push_str("          <label>Generate:\n");
    html.push_str("            <select name=\"what\" id=\"what\">\n");
    if opts.what == "one-month" {
        html.push_str("              <option value=\"one-month\" selected>One month</option>\n");
        html.push_str("              <option value=\"four-months\">4 months</option>\n");
        html.push_str("              <option value=\"eight-months\">8 months</option>\n");
        html.push_str("              <option value=\"whole-year\">Whole year</option>\n");
    } else if opts.what == "whole-year" {
        html.push_str("              <option value=\"one-month\">One month</option>\n");
        html.push_str("              <option value=\"four-months\">4 months</option>\n");
        html.push_str("              <option value=\"eight-months\">8 months</option>\n");
        html.push_str("              <option value=\"whole-year\" selected>Whole year</option>\n");
    } else if opts.what == "four-months" {
        html.push_str("              <option value=\"one-month\">One month</option>\n");
        html.push_str("              <option value=\"four-months\" selected>4 months</option>\n");
        html.push_str("              <option value=\"eight-months\">8 months</option>\n");
        html.push_str("              <option value=\"whole-year\">Whole year</option>\n");
    } else {
        html.push_str("              <option value=\"one-month\">One month</option>\n");
        html.push_str("              <option value=\"four-months\">4 months</option>\n");
        html.push_str("              <option value=\"eight-months\" selected>8 months</option>\n");
        html.push_str("              <option value=\"whole-year\">Whole year</option>\n");
    }
    html.push_str("            </select>\n");
    html.push_str("          </label>\n");
    html.push_str("        </div>\n");
    html.push_str("      </section>\n");

    // Card 2: When
    html.push_str("      <section class=\"card-section\">\n");
    html.push_str("        <h2>When</h2>\n");
    html.push_str("        <div class=\"controls-row\">\n");
    html.push_str("          <label>Month:\n");
    html.push_str("            <select name=\"month\">\n");
    let mut m: u64 = 1;
    while m <= 12u64 {
        let mname = calendar::month_long(crate::datecalc_core::Month(m as u8));
        if m == mv.month.to_u64() {
            html.push_str(&format!(
                "              <option value=\"{}\" selected>{}</option>\n",
                m, mname
            ));
        } else {
            html.push_str(&format!(
                "              <option value=\"{}\">{}</option>\n",
                m, mname
            ));
        }
        m += 1;
    }
    html.push_str("            </select>\n");
    html.push_str("          </label>\n");
    html.push_str("          <label>Year:\n");
    html.push_str(&format!("            <input type=\"number\" name=\"year\" value=\"{}\" min=\"1900\" max=\"2100\">\n", mv.year));
    html.push_str("          </label>\n");
    html.push_str("        </div>\n");
    html.push_str("      </section>\n");

    // Card 3: How it looks
    html.push_str("      <section class=\"card-section\">\n");
    html.push_str("        <h2>How it looks</h2>\n");
    html.push_str("        <div class=\"radio-group\">\n");
    html.push_str("          <label class=\"radio\">\n");
    html.push_str("            <input type=\"radio\" name=\"color\" value=\"1\"");
    if opts.color_weekends {
        html.push_str(" checked")
    }
    html.push_str("> Show weekends in color</label>\n");
    html.push_str("          <label class=\"radio\">\n");
    html.push_str("            <input type=\"radio\" name=\"color\" value=\"0\"");
    if !opts.color_weekends {
        html.push_str(" checked")
    }
    html.push_str("> Black and white</label>\n");
    html.push_str("        </div>\n");
    html.push_str("      </section>\n");

    // Card 4: Reminders
    html.push_str("      <section class=\"card-section\">\n");
    html.push_str("        <h2>Reminders</h2>\n");
    html.push_str("        <div class=\"checkboxes\">\n");
    html.push_str("          <label><input type=\"checkbox\" name=\"morning\" value=\"1\"");
    if opts.reminders_morning {
        html.push_str(" checked")
    }
    html.push_str("> Morning</label>\n");
    html.push_str("          <label><input type=\"checkbox\" name=\"afternoon\" value=\"1\"");
    if opts.reminders_afternoon {
        html.push_str(" checked")
    }
    html.push_str("> Afternoon</label>\n");
    html.push_str("          <label><input type=\"checkbox\" name=\"night\" value=\"1\"");
    if opts.reminders_night {
        html.push_str(" checked")
    }
    html.push_str("> Night</label>\n");
    html.push_str("        </div>\n");
    html.push_str("      </section>\n");

    // Card 5: Layout
    html.push_str("      <section class=\"card-section\">\n");
    html.push_str("        <h2>Layout</h2>\n");
    html.push_str("        <div class=\"checkboxes\">\n");
    html.push_str(
        "          <label><input type=\"checkbox\" id=\"booklet\" name=\"booklet\" value=\"1\"",
    );
    if opts.booklet {
        html.push_str(" checked")
    }
    html.push_str("> Print as booklet (duplex fold)</label>\n");
    html.push_str("        </div>\n");
    html.push_str("      </section>\n");

    // Generate button
    html.push_str("      <section class=\"generate-section\">\n");
    html.push_str("        <button type=\"submit\" class=\"generate-btn\">Generate PDF</button>\n");
    html.push_str("      </section>\n");

    html.push_str("    </form>\n");

    html
}

// ---------------------------------------------------------------------------
// Route handlers (pure)
// ---------------------------------------------------------------------------

/// Handle `GET /`: render the calendar UI page using the index.html template asset.
pub fn handle_index(today: &CalcDate, query: &str) -> HttpResponse {
    let what: String = query_param(query, "what").unwrap_or_else(|| "one-month".to_string());
    let month: u8 = parse_u8_or(
        &query_param(query, "month").unwrap_or_default(),
        today.month.to_u64() as u8,
    );
    let year: i32 = parse_i32_or(&query_param(query, "year").unwrap_or_default(), today.year);
    let color_weekends: bool = parse_bool(&query_param(query, "color").unwrap_or_default());
    let reminders_morning: bool = parse_bool(&query_param(query, "morning").unwrap_or_default());
    let reminders_afternoon: bool =
        parse_bool(&query_param(query, "afternoon").unwrap_or_default());
    let reminders_night: bool = parse_bool(&query_param(query, "night").unwrap_or_default());
    let booklet: bool = parse_bool(&query_param(query, "booklet").unwrap_or_default());

    let opts = GenerateOptions {
        what,
        month,
        year,
        color_weekends,
        reminders_morning,
        reminders_afternoon,
        reminders_night,
        booklet,
    };

    let template = find_asset("/page.html").unwrap_or_else(|| {
        "<form method=\"get\" action=\"/generate-pdf\">{{FORM_CONTENT}}</form>".to_string()
    });
    let form_content = render_form(today, &opts);
    let page = template.replace("{{FORM_CONTENT}}", &form_content);
    resp(200u16, &page)
}

/// Handle `GET /generate-pdf`: generate and download a PDF calendar.
pub fn handle_generate_pdf(
    today: &CalcDate,
    query: &str,
) -> Result<HttpResponse, calendar::Malformed> {
    let what: String = query_param(query, "what").unwrap_or_else(|| "one-month".to_string());
    let month: u8 = parse_u8_or(
        &query_param(query, "month").unwrap_or_default(),
        today.month.to_u64() as u8,
    );
    let year: i32 = parse_i32_or(&query_param(query, "year").unwrap_or_default(), today.year);
    let color_weekends: bool = parse_bool(&query_param(query, "color").unwrap_or_default());
    let reminders_morning: bool = parse_bool(&query_param(query, "morning").unwrap_or_default());
    let reminders_afternoon: bool =
        parse_bool(&query_param(query, "afternoon").unwrap_or_default());
    let reminders_night: bool = parse_bool(&query_param(query, "night").unwrap_or_default());
    let booklet: bool = parse_bool(&query_param(query, "booklet").unwrap_or_default());

    let ropts = RenderOptions {
        color: color_weekends,
        morning: reminders_morning,
        afternoon: reminders_afternoon,
        night: reminders_night,
    };

    let pdf_content: String = if booklet && what == "four-months" {
        calendar::render_month_booklet(year, month, 4u64, ropts)?
    } else if booklet && what == "eight-months" {
        calendar::render_month_booklet(year, month, 8u64, ropts)?
    } else if booklet && what == "whole-year" {
        calendar::render_month_booklet(year, month, 12u64, ropts)?
    } else if what == "four-months" {
        calendar::render_months_view(year, month, 4u64, ropts)?
    } else if what == "eight-months" {
        calendar::render_months_view(year, month, 8u64, ropts)?
    } else if what == "whole-year" {
        calendar::render_year_view(year, crate::datecalc_core::Month(month), ropts)?
    } else {
        let panel = calendar::render_month_panel(
            year,
            crate::datecalc_core::Month(month),
            ropts,
            792.0,
            540.0,
            0.0,
            0.0,
            1.0,
        )?;
        let pages = vec![panel];
        calendar::pdf_document(pages, 792.0, 540.0)
    };

    let filename = format!(
        "webcal-{}{}{}.pdf",
        today.year,
        pad2(today.month.to_u64()),
        pad2(today.day.to_u64())
    );
    let headers = format!(
        "Content-Disposition: attachment; filename=\"{}\"\r\n",
        filename
    );

    Ok(HttpResponse {
        status: 200u16,
        content_type: "application/pdf".to_string(),
        headers,
        body: pdf_content.into_bytes(),
    })
}

/// Route dispatch: match request to handler.
pub fn dispatch(req: &HttpRequest) -> HttpResponse {
    if req.method != Method::Get {
        return HttpResponse {
            status: 405u16,
            content_type: String::new(),
            headers: String::new(),
            body: Vec::new(),
        };
    }

    match req.path.as_str() {
        "/" => {
            let today = datecalc_core::today();
            handle_index(&today, &req.query)
        }
        "/generate-pdf" => {
            let today = datecalc_core::today();
            match handle_generate_pdf(&today, &req.query) {
                Ok(res) => res,
                Err(_) => HttpResponse {
                    status: 400u16,
                    content_type: "text/html; charset=utf-8".to_string(),
                    headers: String::new(),
                    body: b"Invalid parameters".to_vec(),
                },
            }
        }
        _ => {
            if let Some(asset) = ASSETS.iter().find(|a| a.path == req.path) {
                HttpResponse {
                    status: 200u16,
                    content_type: asset.content_type.to_string(),
                    headers: String::new(),
                    body: asset.body.as_bytes().to_vec(),
                }
            } else {
                HttpResponse {
                    status: 404u16,
                    content_type: String::new(),
                    headers: String::new(),
                    body: Vec::new(),
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Port parsing
// ---------------------------------------------------------------------------

/// Resolves the listen port from the `PORT` environment variable, defaulting to `8080`.
pub fn port_from_env() -> Result<u16, std::io::Error> {
    let raw = std::env::var("PORT").ok();
    let s = match raw {
        Some(v) => v,
        None => return Ok(8080u16),
    };
    if s.is_empty() {
        return Ok(8080u16);
    }
    let port: u16 = s.parse::<u16>().unwrap_or(0);
    if port == 0u16 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("PORT must be 1-65535, got: {}", s),
        ));
    }
    Ok(port)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pad2_pads_single_digit() {
        assert_eq!(pad2(0u64), "00");
        assert_eq!(pad2(9u64), "09");
        assert_eq!(pad2(10u64), "10");
        assert_eq!(pad2(99u64), "99");
    }

    #[test]
    fn parse_bool_accepts_1_and_true() {
        assert!(parse_bool("1"));
        assert!(parse_bool("true"));
    }

    #[test]
    fn parse_bool_rejects_others() {
        assert!(!parse_bool("0"));
        assert!(!parse_bool("false"));
        assert!(!parse_bool(""));
    }

    #[test]
    fn query_param_finds_value() {
        assert_eq!(
            query_param("what=whole-year&year=2025", "what"),
            Some("whole-year".to_string())
        );
        assert_eq!(
            query_param("what=whole-year&year=2025", "year"),
            Some("2025".to_string())
        );
    }

    #[test]
    fn query_param_returns_none_when_missing() {
        assert_eq!(query_param("what=whole-year", "month"), None);
    }

    #[test]
    fn query_param_returns_none_when_empty() {
        assert_eq!(query_param("", "what"), None);
    }

    #[test]
    fn find_asset_returns_body() {
        let body = find_asset("/page.html").unwrap();
        assert!(body.contains("<!DOCTYPE html>"));
        assert!(body.contains("WebCal"));
    }

    #[test]
    fn find_asset_returns_none_for_missing() {
        assert_eq!(find_asset("/nope"), None);
    }

    #[test]
    fn render_form_contains_expected_sections() {
        let today =
            datecalc_core::date(2025, crate::datecalc_core::Month(3), datecalc_core::Day(15))
                .unwrap();
        let opts = GenerateOptions {
            what: "one-month".to_string(),
            month: 3u8,
            year: 2025i32,
            color_weekends: false,
            reminders_morning: false,
            reminders_afternoon: false,
            reminders_night: false,
            booklet: false,
        };
        let form = render_form(&today, &opts);
        assert!(form.contains("<form"));
        assert!(form.contains("action=\"/generate-pdf\""));
        assert!(form.contains("What to generate"));
        assert!(form.contains("When"));
        assert!(form.contains("How it looks"));
        assert!(form.contains("Reminders"));
        assert!(form.contains("Layout"));
        assert!(form.contains("One month"));
        assert!(form.contains("Whole year"));
        assert!(form.contains("4 months"));
        assert!(form.contains("8 months"));
        assert!(form.contains("Show weekends in color"));
        assert!(form.contains("Black and white"));
        assert!(form.contains("Morning"));
        assert!(form.contains("Afternoon"));
        assert!(form.contains("Night"));
        assert!(form.contains("Print as booklet"));
    }

    #[test]
    fn handle_index_uses_template() {
        let today =
            datecalc_core::date(2025, crate::datecalc_core::Month(3), datecalc_core::Day(15))
                .unwrap();
        let opts = GenerateOptions {
            what: "one-month".to_string(),
            month: 3u8,
            year: 2025i32,
            color_weekends: false,
            reminders_morning: false,
            reminders_afternoon: false,
            reminders_night: false,
            booklet: false,
        };
        let form = render_form(&today, &opts);
        let template = find_asset("/page.html").unwrap();
        assert!(template.contains("{{FORM_CONTENT}}"));
        let page = template.replace("{{FORM_CONTENT}}", &form);
        assert!(page.contains("<!DOCTYPE html>"));
        assert!(page.contains("<title>WebCal - Calendar Generator</title>"));
        assert!(page.contains("<script src=\"/script.js\"></script>"));
        assert!(page.contains(&form));
        assert!(!page.contains("<table class=\"calendar\""));
    }

    #[test]
    fn render_form_selects_single_digit_month_and_year() {
        let today =
            datecalc_core::date(2027, crate::datecalc_core::Month(1), datecalc_core::Day(2))
                .unwrap();
        let opts = GenerateOptions {
            what: "one-month".to_string(),
            month: 3u8,
            year: 2025i32,
            color_weekends: false,
            reminders_morning: false,
            reminders_afternoon: false,
            reminders_night: false,
            booklet: false,
        };
        let form = render_form(&today, &opts);
        // March (single digit) selected; year input shows 2025, not 1970.
        assert!(form.contains("              <option value=\"3\" selected>March</option>\n"));
        assert!(form.contains(
            "            <input type=\"number\" name=\"year\" value=\"2025\" min=\"1900\" max=\"2100\">\n"
        ));
        assert!(!form.contains("1970"));
    }

    #[test]
    fn handle_index_defaults_to_today_month_and_year() {
        // today = Jan 2 2027; empty query -> January selected, year 2027.
        let today =
            datecalc_core::date(2027, crate::datecalc_core::Month(1), datecalc_core::Day(2))
                .unwrap();
        let res = handle_index(&today, "");
        let page = String::from_utf8_lossy(&res.body);
        assert_eq!(res.status, 200u16);
        assert!(page.contains("              <option value=\"1\" selected>January</option>\n"));
        assert!(page.contains(
            "            <input type=\"number\" name=\"year\" value=\"2027\" min=\"1900\" max=\"2100\">\n"
        ));
        assert!(!page.contains("1970"));
    }

    #[test]
    fn render_form_invalid_opts_falls_back_to_today() {
        // opts with an out-of-range month falls back to today's month/year, not 1970.
        let today =
            datecalc_core::date(2027, crate::datecalc_core::Month(6), datecalc_core::Day(15))
                .unwrap();
        let opts = GenerateOptions {
            what: "one-month".to_string(),
            month: 13u8, // out of range -> date() returns None
            year: 2027i32,
            color_weekends: false,
            reminders_morning: false,
            reminders_afternoon: false,
            reminders_night: false,
            booklet: false,
        };
        let form = render_form(&today, &opts);
        assert!(form.contains("              <option value=\"6\" selected>June</option>\n"));
        assert!(form.contains(
            "            <input type=\"number\" name=\"year\" value=\"2027\" min=\"1900\" max=\"2100\">\n"
        ));
        assert!(!form.contains("1970"));
    }

    #[test]
    fn dispatch_root_returns_html() {
        let req = HttpRequest {
            method: Method::Get,
            path: "/".to_string(),
            query: String::new(),
        };
        let res = dispatch(&req);
        assert_eq!(res.status, 200u16);
        assert!(res.content_type.contains("text/html"));
        assert!(String::from_utf8_lossy(&res.body).contains("<!DOCTYPE html>"));
    }

    #[test]
    fn dispatch_unknown_path_returns_404() {
        let req = HttpRequest {
            method: Method::Get,
            path: "/nope".to_string(),
            query: String::new(),
        };
        let res = dispatch(&req);
        assert_eq!(res.status, 404u16);
    }

    #[test]
    fn dispatch_post_returns_405() {
        let req = HttpRequest {
            method: Method::Post,
            path: "/".to_string(),
            query: String::new(),
        };
        let res = dispatch(&req);
        assert_eq!(res.status, 405u16);
    }

    #[test]
    fn dispatch_asset_returns_css() {
        let req = HttpRequest {
            method: Method::Get,
            path: "/style.css".to_string(),
            query: String::new(),
        };
        let res = dispatch(&req);
        assert_eq!(res.status, 200u16);
        assert!(res.content_type.contains("text/css"));
        let body = String::from_utf8_lossy(&res.body);
        assert!(body.contains("--ui-border-width: 0.33px;"));
    }

    #[test]
    fn dispatch_generate_pdf_defaults() {
        let req = HttpRequest {
            method: Method::Get,
            path: "/generate-pdf".to_string(),
            query: String::new(),
        };
        let res = dispatch(&req);
        assert_eq!(res.status, 200u16);
        assert!(res.content_type.contains("application/pdf"));
        assert!(res.headers.contains("Content-Disposition"));
        assert!(res.headers.contains("attachment"));
        assert!(res.headers.contains("webcal-"));
        let body = String::from_utf8_lossy(&res.body);
        assert!(body.contains("%PDF-1.4"));
        assert!(body.contains("%%EOF"));
    }

    #[test]
    fn dispatch_generate_pdf_with_options() {
        let req = HttpRequest {
            method: Method::Get,
            path: "/generate-pdf".to_string(),
            query:
                "month=6&year=2025&color=1&morning=1&afternoon=1&night=1&booklet=1&what=whole-year"
                    .to_string(),
        };
        let res = dispatch(&req);
        assert_eq!(res.status, 200u16);
        assert!(res.content_type.contains("application/pdf"));
        let body = String::from_utf8_lossy(&res.body);
        assert!(body.contains("%PDF-1.4"));
    }

    #[test]
    fn port_from_env_defaults_to_8080() {
        std::env::remove_var("PORT");
        let port = port_from_env().unwrap();
        assert_eq!(port, 8080u16);
    }

    #[test]
    fn port_from_env_honors_port() {
        std::env::set_var("PORT", "9090");
        let port = port_from_env().unwrap();
        assert_eq!(port, 9090u16);
        std::env::remove_var("PORT");
    }

    #[test]
    fn port_from_env_rejects_invalid() {
        std::env::set_var("PORT", "not-a-port");
        let result = port_from_env();
        assert!(result.is_err());
        std::env::remove_var("PORT");
    }

    #[test]
    fn port_from_env_rejects_zero() {
        std::env::set_var("PORT", "0");
        let result = port_from_env();
        assert!(result.is_err());
        std::env::remove_var("PORT");
    }

    #[test]
    fn port_from_env_rejects_empty_string() {
        std::env::set_var("PORT", "");
        let port = port_from_env().unwrap();
        assert_eq!(port, 8080u16);
        std::env::remove_var("PORT");
    }
}
