/// PTR builds keep climbing on a patch after it goes live, without offering anything live doesn't.
pub fn is_patch_ahead(build: &str, than: &str) -> bool {
    patch(build) > patch(than)
}

/// The major, minor and patch numbers of a build such as `12.1.5.70961`.
fn patch(build: &str) -> Vec<u64> {
    build.split('.').take(3).map(|part| part.parse().unwrap_or(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::is_patch_ahead;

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
