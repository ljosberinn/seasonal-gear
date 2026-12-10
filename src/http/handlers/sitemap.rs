use laravel::container::Inject;
use laravel::prelude::*;
use laravel::view::View;
use serde::Serialize;

use crate::gear::GearCatalogs;
use crate::gear::classes::CLASSES;
use crate::gear::statistics::GearStatistics;

#[derive(Serialize)]
struct Sitemap {
    urls: Vec<String>,
}

/// Filtered gear views are query-string variants of these pages, so only the paths are listed.
pub async fn sitemap(catalogs: Inject<GearCatalogs>) -> View {
    let mut paths = Vec::new();

    for version in catalogs.available() {
        let prefix = format!("/{}", version.value());
        paths.push(prefix.clone());
        paths.push(format!("{prefix}/statistics"));

        for class in &CLASSES {
            paths.push(format!("{prefix}/{}", class.key));

            for spec in class.specs {
                paths.push(format!("{prefix}/{}/{}", class.key, spec.key));
                paths.push(format!("{prefix}/statistics/{}/{}", class.key, spec.key));
            }
        }

        if let Some(catalog) = catalogs.get(version) {
            for instance in GearStatistics::new(catalog).instances() {
                paths.push(format!("{prefix}/statistics/instances/{}", instance.id));
            }
        }
    }

    paths.push("/forever".to_owned());

    view(
        "sitemap",
        Sitemap {
            urls: paths.iter().map(|path| laravel::url::to(path)).collect(),
        },
    )
    .with_header("content-type", "application/xml")
}

/// Served from here rather than public/ because the Sitemap line needs an absolute URL on whichever host serves it.
///
/// Filter combinations are unbounded and crawlers otherwise fetch them endlessly; the sitemap
/// already lists every page without its filters.
pub async fn robots() -> Response {
    let body = format!(
        "User-agent: *\nDisallow: /*?\n\nSitemap: {}\n",
        laravel::url::to("/sitemap.xml")
    );

    Response::new(body).with_header("content-type", "text/plain; charset=utf-8")
}
