/// Embedded static assets for the WebCal HTTP app.
///
/// Bodies are copied from `assets/` and kept in sync manually — the Blood side
/// regenerates `assets_gen.blood` via `tools/gen_assets.blood`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbeddedAsset {
    pub path: &'static str,
    pub content_type: &'static str,
    pub body: &'static str,
}

pub const ASSETS: [EmbeddedAsset; 3] = [
    EmbeddedAsset {
        path: "/page.html",
        content_type: "text/html; charset=utf-8",
        body: include_str!("../assets/page.html"),
    },
    EmbeddedAsset {
        path: "/script.js",
        content_type: "text/javascript; charset=utf-8",
        body: include_str!("../assets/script.js"),
    },
    EmbeddedAsset {
        path: "/style.css",
        content_type: "text/css",
        body: include_str!("../assets/style.css"),
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assets_count_matches_expected() {
        assert_eq!(ASSETS.len(), 3);
    }

    #[test]
    fn page_html_asset_matches_file() {
        let a = ASSETS.iter().find(|a| a.path == "/page.html").unwrap();
        assert_eq!(a.content_type, "text/html; charset=utf-8");
        assert_eq!(a.body, include_str!("../assets/page.html"));
    }

    #[test]
    fn script_js_asset_matches_file() {
        let a = ASSETS.iter().find(|a| a.path == "/script.js").unwrap();
        assert_eq!(a.content_type, "text/javascript; charset=utf-8");
        assert_eq!(a.body, include_str!("../assets/script.js"));
    }

    #[test]
    fn style_css_asset_matches_file() {
        let a = ASSETS.iter().find(|a| a.path == "/style.css").unwrap();
        assert_eq!(a.content_type, "text/css");
        assert_eq!(a.body, include_str!("../assets/style.css"));
    }
}
