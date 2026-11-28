use crate::models::{Internship, WorkMode};
use chrono::{DateTime, Utc};

#[derive(Debug, Default, Clone)]
pub struct FilterCriteria {
    pub work_mode: Option<WorkMode>,
    /// Matches if title OR category contains any of these (case-insensitive).
    pub role_keywords: Vec<String>,
    pub location_contains: Option<String>,
    pub min_salary: Option<f64>,
    pub deadline_after: Option<DateTime<Utc>>,
    /// Matches only if ALL of these were detected by the enrichment pass.
    pub required_skills: Vec<String>,
    pub active_only: bool,
}

impl FilterCriteria {
    pub fn matches(&self, listing: &Internship) -> bool {
        if self.active_only && !listing.active {
            return false;
        }

        if let Some(mode) = self.work_mode {
            if listing.work_mode != mode {
                return false;
            }
        }

        if !self.role_keywords.is_empty() {
            let haystack = format!("{} {}", listing.title, listing.category);
            if !crate::text::any_keyword_matches(&haystack, &self.role_keywords) {
                return false;
            }
        }

        if let Some(loc) = &self.location_contains {
            let loc_lower = loc.to_lowercase();
            let any_match = listing
                .locations
                .iter()
                .any(|l| l.to_lowercase().contains(&loc_lower));
            if !any_match {
                return false;
            }
        }

        // Salary and deadline are enrichment-only fields: if the caller asked
        // for a bound on them but we have no data yet, the listing fails the
        // filter rather than silently passing (otherwise every un-enriched
        // listing would "match" a salary/deadline constraint by omission).
        if let Some(min_salary) = self.min_salary {
            match listing.salary.as_ref().and_then(|s| s.min.or(s.max)) {
                Some(amount) if amount >= min_salary => {}
                _ => return false,
            }
        }

        if let Some(after) = self.deadline_after {
            match listing.application_deadline {
                Some(deadline) if deadline >= after => {}
                _ => return false,
            }
        }

        if !self.required_skills.is_empty() {
            let have: Vec<String> = listing.skills.iter().map(|s| s.to_lowercase()).collect();
            let all_present = self
                .required_skills
                .iter()
                .all(|needed| have.iter().any(|h| h == &needed.to_lowercase()));
            if !all_present {
                return false;
            }
        }

        true
    }

    pub fn apply<'a>(&self, listings: &'a [Internship]) -> Vec<&'a Internship> {
        listings.iter().filter(|l| self.matches(l)).collect()
    }
}
