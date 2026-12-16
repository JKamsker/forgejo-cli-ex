use regex::Regex;

pub fn html_decode(s: &str) -> String {
    html_escape::decode_html_entities(s).to_string()
}

pub fn get_html_attribute_value(html: &str, attribute_name: &str) -> Option<String> {
    let pattern = format!(
        r#"{}\s*=\s*(?:"([^"]*)"|'([^']*)')"#,
        regex::escape(attribute_name)
    );
    let re = Regex::new(&pattern).ok()?;
    let caps = re.captures(html)?;
    let value = caps.get(1).or_else(|| caps.get(2)).map(|m| m.as_str())?;
    Some(html_decode(value))
}

pub fn get_input_value_by_name(html: &str, input_name: &str) -> Option<String> {
    let input_re = Regex::new(r#"(?is)<input\b[^>]*>"#).ok()?;
    for input in input_re.find_iter(html) {
        let input = input.as_str();
        if get_html_attribute_value(input, "name").as_deref() == Some(input_name) {
            return get_html_attribute_value(input, "value");
        }
    }

    None
}

/// Whether the page has an `<a>` whose `href` is exactly `href`.
pub fn has_link_to(html: &str, href: &str) -> bool {
    let Ok(anchor_re) = Regex::new(r#"(?is)<a\b[^>]*>"#) else {
        return false;
    };
    for anchor in anchor_re.find_iter(html) {
        if get_html_attribute_value(anchor.as_str(), "href").as_deref() == Some(href) {
            return true;
        }
    }

    false
}

/// Username of the signed-in user from the `/user/settings` profile form.
pub fn get_settings_username(html: &str) -> Option<String> {
    get_input_value_by_name(html, "name")
        .map(|name| name.trim().to_string())
        .filter(|name| !name.is_empty())
}

pub fn get_csrf_from_login_html(html: &str) -> Option<String> {
    get_input_value_by_name(html, "_csrf")
}

pub fn get_csrf_token_from_html(html: &str) -> Option<String> {
    // Forgejo/Gitea pages typically embed the CSRF token in `window.config`.
    let patterns = [
        r#"csrfToken:\s*'([^']+)'"#,
        r#"csrfToken:\s*"([^"]+)""#,
        // Some pages also expose it via htmx headers on the <body>.
        r#"hx-headers=['"][^'"]*"x-csrf-token"\s*:\s*"([^"]+)"[^'"]*['"]"#,
    ];

    for pattern in patterns {
        let re = Regex::new(pattern).ok()?;
        if let Some(caps) = re.captures(html) {
            if let Some(value) = caps.get(1).map(|m| m.as_str()) {
                if !value.trim().is_empty() {
                    return Some(html_decode(value));
                }
            }
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_username_is_read_from_profile_form() {
        // Forgejo 17 and Gitea 1.27 profile forms (trimmed).
        let forgejo = r#"<form><input name="_csrf" value="x"><input name="name" value="e2e" data-name="e2e" autofocus required  maxlength="40"></form>"#;
        let gitea = r#"<input id="username" name="name" value="sso&#43;user" data-name="sso+user" required>"#;
        assert_eq!(get_settings_username(forgejo).as_deref(), Some("e2e"));
        assert_eq!(get_settings_username(gitea).as_deref(), Some("sso+user"));
        assert_eq!(get_settings_username(r#"<input name="q" value="x">"#), None);
    }

    #[test]
    fn link_is_matched_by_exact_href_on_anchors_only() {
        let html = r#"<link rel="manifest" href="/x/assets/manifest.json"><a class='item' href='/x/user/two_factor'>"#;
        assert!(has_link_to(html, "/x/user/two_factor"));
        assert!(!has_link_to(html, "/x/assets/manifest.json"));
        assert!(!has_link_to(html, "/x/user"));
    }

    #[test]
    fn csrf_is_extracted_and_decoded() {
        let html = r#"<input type="hidden" name="_csrf" value="abc&amp;123">"#;
        assert_eq!(get_csrf_from_login_html(html).as_deref(), Some("abc&123"));
    }

    #[test]
    fn csrf_is_extracted_when_value_precedes_name() {
        let html = r#"<input value="abc&amp;123" type="hidden" name="_csrf">"#;
        assert_eq!(get_csrf_from_login_html(html).as_deref(), Some("abc&123"));
    }

    #[test]
    fn csrf_token_is_extracted_from_page_script() {
        let html = r#"window.config = {csrfToken: 'abc&amp;123', other: 1};"#;
        assert_eq!(get_csrf_token_from_html(html).as_deref(), Some("abc&123"));
    }

    #[test]
    fn csrf_token_is_extracted_from_hx_headers() {
        let html = r#"<body hx-headers='{"x-csrf-token": "abc&amp;123"}'>"#;
        assert_eq!(get_csrf_token_from_html(html).as_deref(), Some("abc&123"));
    }

    #[test]
    fn data_attribute_is_extracted_and_decoded() {
        let html = r#"<div data-initial-post-response="{&quot;a&quot;:1}"></div>"#;
        assert_eq!(
            get_html_attribute_value(html, "data-initial-post-response").as_deref(),
            Some(r#"{"a":1}"#)
        );
    }

    #[test]
    fn data_attribute_accepts_single_quotes_and_whitespace() {
        let html = r#"<div data-initial-post-response = '{&quot;a&quot;:1}'></div>"#;
        assert_eq!(
            get_html_attribute_value(html, "data-initial-post-response").as_deref(),
            Some(r#"{"a":1}"#)
        );
    }

    #[test]
    fn data_attribute_accepts_double_quotes_and_whitespace() {
        let html = r#"<div data-initial-post-response = "{&quot;a&quot;:1}"></div>"#;
        assert_eq!(
            get_html_attribute_value(html, "data-initial-post-response").as_deref(),
            Some(r#"{"a":1}"#)
        );
    }
}
