use std::collections::HashSet;

fn tokenize(s: &str) -> HashSet<String> {
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| w.to_lowercase())
        .collect()
}

/// Case-insensitive match of `keyword` against `haystack`. A plain
/// alphanumeric keyword (e.g. "rust", "git") matches whole tokens only, so
/// "rust" doesn't match "trust" and "git" doesn't match "github". A keyword
/// with punctuation or spaces (e.g. "c++", "node.js", "machine learning")
/// can't be represented as a single token, so it falls back to a substring
/// match.
pub fn contains_keyword(haystack: &str, keyword: &str) -> bool {
    let keyword_lower = keyword.to_lowercase();
    if keyword_lower.chars().all(|c| c.is_alphanumeric()) {
        tokenize(haystack).contains(&keyword_lower)
    } else {
        haystack.to_lowercase().contains(&keyword_lower)
    }
}

pub fn any_keyword_matches(haystack: &str, keywords: &[String]) -> bool {
    keywords.iter().any(|kw| contains_keyword(haystack, kw))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_word_keyword_respects_boundaries() {
        assert!(contains_keyword("Rust Software Engineer Intern", "rust"));
        assert!(!contains_keyword("Trust and Safety Intern", "rust"));
        assert!(!contains_keyword("JavaScript Developer", "java"));
        assert!(contains_keyword("Java Backend Intern", "java"));
        assert!(!contains_keyword("GitHub Platform Intern", "git"));
        assert!(contains_keyword("Git Tooling Intern", "git"));
    }

    #[test]
    fn punctuated_keyword_falls_back_to_substring() {
        assert!(contains_keyword("C++ Systems Intern", "c++"));
        assert!(contains_keyword("Node.js Backend Intern", "node.js"));
        assert!(contains_keyword("Machine Learning Intern", "machine learning"));
    }
}
