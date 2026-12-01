use std::io::ErrorKind;
use std::path::Path;

use serde::Deserialize;

/// What `laravel-vite-plugin/fonts` writes beside Vite's manifest.
#[derive(Deserialize)]
struct Manifest {
    style: Option<Style>,
    #[serde(default)]
    preloads: Vec<Preload>,
}

#[derive(Deserialize)]
struct Style {
    file: String,
}

#[derive(Deserialize)]
struct Preload {
    file: String,
    #[serde(rename = "as")]
    kind: Option<String>,
    #[serde(rename = "type")]
    mime: Option<String>,
    crossorigin: Option<String>,
}

/// Blade's `@fonts`: preloads for the fonts and their `@font-face` rules inline, so text doesn't
/// wait for the stylesheet. Read on every render like the Vite manifest, so a rebuild needs no restart.
pub fn tags(build_directory: &Path, url: impl Fn(&str) -> String) -> std::io::Result<String> {
    let manifest: Manifest = match std::fs::read(build_directory.join("fonts-manifest.json")) {
        Ok(json) => serde_json::from_slice(&json)?,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(String::new()),
        Err(error) => return Err(error),
    };

    let mut tags: Vec<String> = manifest
        .preloads
        .iter()
        .map(|preload| {
            let mut tag = format!(
                r#"<link rel="preload" as="{}" href="{}""#,
                escape(preload.kind.as_deref().unwrap_or("font")),
                escape(&url(&format!("/build/{}", preload.file))),
            );
            for (name, value) in [("type", &preload.mime), ("crossorigin", &preload.crossorigin)] {
                if let Some(value) = value {
                    tag.push_str(&format!(r#" {name}="{}""#, escape(value)));
                }
            }
            tag.push_str(" />");
            tag
        })
        .collect();

    if let Some(style) = manifest.style {
        let css = std::fs::read_to_string(build_directory.join(&style.file))?;
        tags.push(format!("<style>\n{}\n</style>", css.trim_matches('\n')));
    }

    Ok(tags.join("\n"))
}

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::tags;

    fn url(path: &str) -> String {
        format!("http://localhost{path}")
    }

    #[test]
    fn preloads_come_before_the_inlined_font_faces() {
        let build = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/build");

        assert_eq!(
            tags(&build, url).unwrap(),
            concat!(
                r#"<link rel="preload" as="font" href="http://localhost/build/assets/grotesk-400.woff2" type="font/woff2" crossorigin="anonymous" />"#,
                "
<style>
@font-face {
  font-family: \"Grotesk\";
}
</style>",
            ),
        );
    }

    #[test]
    fn nothing_renders_without_a_build() {
        assert_eq!(tags(Path::new("missing"), url).unwrap(), "");
    }
}
