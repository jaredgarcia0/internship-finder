use crate::models::{Internship, SalaryInfo};
use once_cell::sync::Lazy;
use regex::Regex;

/// Skill keywords we scan for in a posting's own page text. Kept short and
/// internship-relevant rather than exhaustive.
const SKILL_KEYWORDS: &[&str] = &[
    "rust", "python", "java", "c++", "golang", "typescript", "javascript", "sql", "aws", "azure",
    "gcp", "docker", "kubernetes", "linux", "react", "node.js", "machine learning", "pytorch",
    "tensorflow", "git",
];

static SALARY_RE: Lazy<Regex> = Lazy::new(|| {
    // Matches things like "$25 - $35 per hour", "$60,000 - $80,000/year", "$45/hr"
    Regex::new(
        r"\$\s?(\d{1,3}(?:,\d{3})*(?:\.\d+)?)\s*(?:-|to)?\s*\$?\s?(\d{1,3}(?:,\d{3})*(?:\.\d+)?)?\s*(/\s*(?:hr|hour|year|yr|annum))?",
    )
    .expect("valid regex")
});

fn parse_amount(s: &str) -> Option<f64> {
    s.replace(',', "").parse::<f64>().ok()
}

/// Best-effort salary extraction from free-text posting content. Returns
/// None when no plausible salary pattern is found, which is the common case.
pub fn extract_salary(text: &str) -> Option<SalaryInfo> {
    let caps = SALARY_RE.captures(text)?;
    let min = caps.get(1).and_then(|m| parse_amount(m.as_str()));
    let max = caps.get(2).and_then(|m| parse_amount(m.as_str()));
    let period_raw = caps.get(3).map(|m| m.as_str()).unwrap_or("");
    let period = if period_raw.contains("hr") || period_raw.contains("hour") {
        "hour"
    } else if period_raw.contains("yr") || period_raw.contains("year") || period_raw.contains("annum") {
        "year"
    } else {
        "unknown"
    };
    min.or(max)?;
    Some(SalaryInfo {
        min,
        max,
        currency: "USD".to_string(),
        period: period.to_string(),
        raw_text: caps.get(0).map(|m| m.as_str().to_string()).unwrap_or_default(),
    })
}

/// Best-effort skill extraction: which of our known keywords appear in the
/// posting text. Uses word-boundary matching so e.g. "java" doesn't match
/// inside "javascript" and "git" doesn't match inside "github".
pub fn extract_skills(text: &str) -> Vec<String> {
    SKILL_KEYWORDS
        .iter()
        .filter(|kw| crate::text::contains_keyword(text, kw))
        .map(|kw| kw.to_string())
        .collect()
}

/// Fetches a listing's own posting page and fills in `salary` / `skills`
/// from its text. Leaves fields as-is on any network or parse failure —
/// enrichment is best-effort and must never fail the whole run.
pub fn enrich_listing(client: &reqwest::blocking::Client, listing: &mut Internship) {
    let Ok(resp) = client.get(&listing.url).send() else {
        return;
    };
    let Ok(body) = resp.text() else {
        return;
    };
    // Strip tags crudely; good enough for keyword/regex scanning without a
    // full HTML parser dependency.
    let text = strip_tags(&body);
    if listing.salary.is_none() {
        listing.salary = extract_salary(&text);
    }
    if listing.skills.is_empty() {
        listing.skills = extract_skills(&text);
    }
}

fn strip_tags(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out
}
