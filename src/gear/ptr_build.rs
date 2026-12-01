use std::cmp::Ordering;

use indexmap::IndexMap;

use crate::import::gear::season::PTR_PRODUCTS;

/// The PTR build `gear:import --ptr` imports.
#[derive(Debug, PartialEq, Eq)]
pub struct PtrBuild {
    /// wago.tools product, such as `wowt`.
    pub product: String,
    pub version: String,
    /// Where Wowhead serves the product's tooltips, such as `ptr`.
    pub wowhead_path: String,
}

impl PtrBuild {
    /// The furthest PTR build, as long as its patch is ahead of live, from wago.tools product =>
    /// version, including live `wow`.
    pub fn latest(builds: &IndexMap<String, String>) -> Option<Self> {
        let mut latest: Option<Self> = None;

        for (product, wowhead_path) in PTR_PRODUCTS {
            let Some(version) = builds.get(product) else { continue };

            if latest
                .as_ref()
                .is_none_or(|latest| compare(version, &latest.version) == Ordering::Greater)
            {
                latest = Some(Self {
                    product: product.to_owned(),
                    version: version.clone(),
                    wowhead_path: wowhead_path.to_owned(),
                });
            }
        }

        latest.filter(|latest| {
            builds
                .get("wow")
                .is_some_and(|live| is_patch_ahead(&latest.version, live))
        })
    }
}

/// PTR builds keep climbing on a patch after it goes live, without offering anything live doesn't.
pub fn is_patch_ahead(build: &str, than: &str) -> bool {
    patch(build) > patch(than)
}

/// The major, minor and patch numbers of a build such as `12.1.5.70961`.
fn patch(build: &str) -> Vec<u64> {
    build.split('.').take(3).map(|part| part.parse().unwrap_or(0)).collect()
}

/// PHP's `version_compare` for builds, which are all numbers.
fn compare(a: &str, b: &str) -> Ordering {
    let parts = |build: &str| -> Vec<u64> { build.split('.').map(|part| part.parse().unwrap_or(0)).collect() };

    parts(a).cmp(&parts(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn builds(builds: &[(&str, &str)]) -> IndexMap<String, String> {
        builds
            .iter()
            .map(|(product, version)| ((*product).to_owned(), (*version).to_owned()))
            .collect()
    }

    fn ptr(product: &str, version: &str, wowhead_path: &str) -> Option<PtrBuild> {
        Some(PtrBuild {
            product: product.to_owned(),
            version: version.to_owned(),
            wowhead_path: wowhead_path.to_owned(),
        })
    }

    #[test]
    fn picks_the_furthest_ptr_product() {
        let latest = PtrBuild::latest(&builds(&[
            ("wow", "12.1.5.70961"),
            ("wowt", "12.1.7.71087"),
            ("wowxptr", "12.1.5.70340"),
        ]));
        assert_eq!(latest, ptr("wowt", "12.1.7.71087", "ptr"));

        let latest = PtrBuild::latest(&builds(&[
            ("wow", "12.1.5.70961"),
            ("wowt", "12.1.7.71087"),
            ("wowxptr", "12.2.0.72000"),
        ]));
        assert_eq!(latest, ptr("wowxptr", "12.2.0.72000", "ptr-2"));
    }

    #[test]
    fn no_ptr_without_a_patch_ahead_of_live() {
        assert_eq!(
            PtrBuild::latest(&builds(&[
                ("wow", "12.1.5.70961"),
                ("wowt", "12.1.5.71200"),
                ("wowxptr", "12.1.5.70340")
            ])),
            None
        );
        assert_eq!(PtrBuild::latest(&builds(&[("wow", "12.1.5.70961")])), None);
    }

    #[test]
    fn ignores_missing_ptr_products() {
        assert_eq!(
            PtrBuild::latest(&builds(&[("wow", "12.1.5.70961"), ("wowt", "12.1.7.71087")])),
            ptr("wowt", "12.1.7.71087", "ptr")
        );
    }

    #[test]
    fn a_later_patch_is_ahead() {
        assert!(is_patch_ahead("12.1.7.71087", "12.1.5.70961"));
        assert!(is_patch_ahead("12.2.0.1", "12.1.10.1"));
    }

    #[test]
    fn a_later_build_of_the_same_patch_is_not_ahead() {
        assert!(!is_patch_ahead("12.1.5.71000", "12.1.5.70961"));
        assert!(!is_patch_ahead("12.1.5.1", "12.1.7.1"));
    }
}
