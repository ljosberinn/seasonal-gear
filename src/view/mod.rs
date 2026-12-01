mod fonts;

use std::path::Path;

use laravel::config::Config;
use laravel::view::ViewConfig;
use laravel::view::minijinja::{Error, ErrorKind, Value};

pub fn configure(views: &mut ViewConfig, config: &Config) {
    // assets are built during every deploy, so the manifest dates the running site
    views.share("built_at", built_at(&config.app.public_path("build/manifest.json")));

    let build_directory = config.app.public_path("build");
    views.minijinja(move |environment| {
        let build_directory = build_directory.clone();
        environment.add_function("fonts", move || -> Result<Value, Error> {
            fonts::tags(&build_directory, laravel::url::to)
                .map(Value::from_safe_string)
                .map_err(|error| Error::new(ErrorKind::InvalidOperation, error.to_string()))
        });
        environment.add_filter("build_label", build_label);
    });
}

fn built_at(manifest: &Path) -> Option<String> {
    let modified = std::fs::metadata(manifest)
        .and_then(|metadata| metadata.modified())
        .ok()?;

    laravel::time::Timestamp::try_from(modified)
        .ok()
        .map(|timestamp| timestamp.to_string())
}

/// e.g. "12.1.5 (Build 70961)" for build "12.1.5.70961".
fn build_label(build: &str) -> String {
    match build.rsplit_once('.') {
        Some((version, number)) => format!("{version} (Build {number})"),
        None => build.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::build_label;

    #[test]
    fn build_label_splits_off_the_build_number() {
        assert_eq!(build_label("12.1.5.70961"), "12.1.5 (Build 70961)");
    }
}
