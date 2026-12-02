use laravel::axum::body::{Body, to_bytes};
use laravel::http::{Next, header, middleware};
use laravel::prelude::*;

/// Indentation repeated per item row makes up about 60% of the gear page and a third of it
/// gzipped. Whitespace between tags renders the same however long it is, so one newline is kept.
#[middleware]
pub async fn collapse_html_whitespace(request: Request, next: Next) -> laravel::Result<Response> {
    let response = next.run(request).await;
    let is_html = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with("text/html"));

    if !is_html {
        return Ok(response);
    }

    let (mut parts, body) = response.into_http().into_parts();
    let html = to_bytes(body, usize::MAX).await?;
    let collapsed = collapse(&String::from_utf8_lossy(&html));
    parts.headers.remove(header::CONTENT_LENGTH);

    Ok(Response::new(laravel::axum::http::Response::from_parts(
        parts,
        Body::from(collapsed),
    )))
}

/// `preg_replace('/>\s+</', ">\n<", $html)`: whitespace between tags becomes one newline.
fn collapse(html: &str) -> String {
    let mut collapsed = String::with_capacity(html.len());
    let mut rest = html;

    while let Some(close) = rest.find('>') {
        let (tag, after) = rest.split_at(close + 1);
        collapsed.push_str(tag);
        let trimmed = after.trim_start_matches(is_pcre_space);

        if trimmed.len() < after.len() && trimmed.starts_with('<') {
            collapsed.push('\n');
            rest = trimmed;
        } else {
            rest = after;
        }
    }

    collapsed.push_str(rest);
    collapsed
}

/// PCRE's `\s` without the `u` flag: ASCII whitespace including vertical tab.
const fn is_pcre_space(character: char) -> bool {
    matches!(character, ' ' | '\t' | '\n' | '\x0B' | '\x0C' | '\r')
}

#[cfg(test)]
mod tests {
    use super::collapse;

    #[test]
    fn whitespace_between_tags_becomes_one_newline() {
        assert_eq!(
            collapse("<ul>\n    <li>a</li>  \t<li>b</li></ul>"),
            "<ul>\n<li>a</li>\n<li>b</li></ul>"
        );
    }

    #[test]
    fn whitespace_around_text_stays() {
        assert_eq!(collapse("<p>\n    Light\n</p>"), "<p>\n    Light\n</p>");
        assert_eq!(collapse("a > b  <c"), "a > b  <c");
    }
}
