/// Lowercase words joined by hyphens, e.g. `marsh-and-swamp`. Unlike Laravel's `Str::slug`, it
/// doesn't transliterate, which DB2's English names don't need.
pub fn slug(text: &str) -> String {
    let text = text.replace('_', "-").replace('@', "-at-").to_lowercase();
    let kept: String = text
        .chars()
        .filter(|char| *char == '-' || char.is_alphanumeric() || char.is_whitespace())
        .collect();

    kept.split(|char: char| char == '-' || char.is_whitespace())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs_join_lowercase_words() {
        assert_eq!(slug("Marsh and Swamp"), "marsh-and-swamp");
        assert_eq!(slug("Titan-forged"), "titan-forged");
        assert_eq!(
            slug("If applied while behind the target"),
            "if-applied-while-behind-the-target"
        );
        assert_eq!(slug("Ragnaros's  Minions_x"), "ragnaross-minions-x");
    }
}
