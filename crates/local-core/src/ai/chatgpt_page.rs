//! The page the browser shows when it comes back from Sign in with
//! ChatGPT. It loads nothing: the mark and the status icon are inline
//! SVG, the style is inline and its hash is the only thing the content
//! security policy allows. It never shows the code, the state, a token or
//! OpenAI's own error.

use base64::{Engine as _, engine::general_purpose::STANDARD};

/// How the sign-in went, as the browser tab tells it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    /// The tokens are checked and kept.
    SignedIn,
    /// Something failed: the exchange, a check, or saving the sign-in.
    Failed,
    /// You declined in ChatGPT.
    Canceled,
}

impl Page {
    /// The page's heading.
    pub fn heading(self) -> &'static str {
        match self {
            Self::SignedIn => "Signed in with ChatGPT",
            Self::Failed => "Sign-in didn\u{2019}t finish",
            Self::Canceled => "Sign-in canceled",
        }
    }

    /// The line under the heading.
    pub fn line(self) -> &'static str {
        match self {
            Self::SignedIn => "You can close this tab.",
            Self::Failed | Self::Canceled => "Go back to Noura to try again.",
        }
    }
}

const STYLE: &str = "\
:root{--bg:#fff;--fg:#0a0a0a;--muted:#737373;--tile:#f4f1fe;--edge:#e9e3fc;--ok:#34c759;--warn:#ff9500}\
@media (prefers-color-scheme:dark){:root{--bg:#0a0a0a;--fg:#fafafa;--muted:#a1a1a1;\
--tile:#1a1823;--edge:#2a2636;--ok:#30d158;--warn:#ff9f0a}}\
*{margin:0;box-sizing:border-box}\
html,body{height:100%}\
body{display:flex;align-items:center;justify-content:center;padding:24px;\
background:var(--bg);color:var(--fg);text-align:center;\
font:15px/1.5 -apple-system,BlinkMacSystemFont,\"Segoe UI\",system-ui,sans-serif;\
-webkit-font-smoothing:antialiased}\
main{width:100%;max-width:360px}\
.icon{position:relative;width:80px;height:80px;margin:0 auto 28px;border-radius:20px;\
background:var(--tile);box-shadow:inset 0 0 0 1px var(--edge);\
display:flex;align-items:center;justify-content:center}\
.mark{display:block;width:58px;height:58px}\
.status{position:absolute;right:-9px;bottom:-9px;width:30px;height:30px;\
border-radius:50%;border:3px solid var(--bg);background:var(--ok);\
display:flex;align-items:center;justify-content:center}\
.status.warn{background:var(--warn)}\
.status svg{width:14px;height:14px}\
h1{font-size:22px;font-weight:600;line-height:1.25;letter-spacing:-.01em}\
p{margin-top:6px;color:var(--muted)}";

/// Noura's mark, traced from `assets/brand/noura-icon-1024.png`.
const MARK: &str = "<svg class=\"mark\" viewBox=\"29 29 199 199\" aria-hidden=\"true\">\
<defs><linearGradient id=\"n\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\">\
<stop offset=\"0\" stop-color=\"#8b70fa\"/><stop offset=\".55\" stop-color=\"#b9a3fb\"/>\
<stop offset=\"1\" stop-color=\"#e2d3fc\"/></linearGradient></defs>\
<path fill=\"url(#n)\" transform=\"translate(0 256) scale(.1 -.1)\" \
d=\"M783 1991 c-107 -19 -196 -101 -237 -216 -15 -43 -83 -310 -121 -471 -8 -36 -19 \
-84 -25 -108 -69 -295 -81 -434 -46 -517 51 -121 217 -152 339 -64 66 49 113 125 175 \
286 97 255 143 355 209 452 87 127 186 173 243 115 34 -36 44 -107 33 -246 -15 -192 1 \
-330 49 -428 169 -344 690 -283 811 94 35 106 5 176 -73 176 -41 -1 -64 -14 -127 -75 \
-91 -87 -150 -102 -206 -50 -58 55 -69 112 -70 379 -1 185 -4 209 -26 295 -94 360 \
-490 364 -741 7 -13 -18 -17 -17 -9 1 20 45 41 133 43 182 7 133 -87 213 -221 188z\"/></svg>";

const CHECK: &str = "<svg viewBox=\"0 0 24 24\" aria-hidden=\"true\"><path d=\"M5 12.5l4.5 4.5 \
9.5-10\" fill=\"none\" stroke=\"#fff\" stroke-width=\"3.4\" stroke-linecap=\"round\" \
stroke-linejoin=\"round\"/></svg>";

const WARNING: &str = "<svg viewBox=\"0 0 24 24\" aria-hidden=\"true\"><path d=\"M12 5.5v8\" \
fill=\"none\" stroke=\"#fff\" stroke-width=\"3.4\" stroke-linecap=\"round\"/>\
<circle cx=\"12\" cy=\"18.5\" r=\"2\" fill=\"#fff\"/></svg>";

/// The content security policy the page and its response carry: nothing
/// loads, and only this page's own style applies.
pub fn content_security_policy() -> String {
    let digest = ring::digest::digest(&ring::digest::SHA256, STYLE.as_bytes());
    format!(
        "default-src 'none'; style-src 'sha256-{}'; base-uri 'none'; form-action 'none'",
        STANDARD.encode(digest)
    )
}

/// The page's HTML.
pub fn html(page: Page) -> String {
    let (status, icon) = match page {
        Page::SignedIn => ("status", CHECK),
        Page::Failed | Page::Canceled => ("status warn", WARNING),
    };
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <meta http-equiv=\"Content-Security-Policy\" content=\"{csp}\">\
         <meta name=\"referrer\" content=\"no-referrer\">\
         <meta name=\"color-scheme\" content=\"light dark\">\
         <title>{heading}</title><style>{STYLE}</style></head>\
         <body><main><div class=\"icon\">{MARK}<div class=\"{status}\">{icon}</div></div>\
         <h1>{heading}</h1><p>{line}</p></main></body></html>",
        csp = content_security_policy(),
        heading = page.heading(),
        line = page.line(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_page_loads_nothing_and_allows_only_its_own_style() {
        for page in [Page::SignedIn, Page::Failed, Page::Canceled] {
            let html = html(page);
            assert!(html.contains(page.heading()) && html.contains(page.line()));
            assert!(!html.contains("://"), "the page names no address: {html}");
            assert!(!html.contains("<script") && !html.contains("<img"));
            assert!(!html.contains("@import") && !html.contains("url(http"));
            let csp = content_security_policy();
            assert!(html.contains(&csp));
            assert!(csp.starts_with("default-src 'none'; style-src 'sha256-"));
        }
    }

    #[test]
    fn the_style_hash_matches_the_style() {
        let digest = ring::digest::digest(&ring::digest::SHA256, STYLE.as_bytes());
        let hash = STANDARD.encode(digest);
        assert!(content_security_policy().contains(&hash));
        assert!(html(Page::SignedIn).contains(&format!("<style>{STYLE}</style>")));
    }
}
