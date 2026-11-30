pub mod enrich;
pub mod filter;
pub mod models;
pub mod source;
pub mod storage;
pub mod text;

pub use filter::FilterCriteria;
pub use models::{Internship, SalaryInfo, WorkMode};
pub use source::{ListingSource, SimplifyJobsSource};
pub use storage::{Db, RunSummary};

use anyhow::Result;

pub struct RunOptions {
    pub enrich: bool,
    /// Cap on how many shortlisted listings get the (slow, per-listing HTTP)
    /// enrichment pass, so a loose filter can't trigger thousands of fetches.
    pub max_enrich: usize,
}

impl Default for RunOptions {
    fn default() -> Self {
        Self {
            enrich: false,
            max_enrich: 50,
        }
    }
}

/// Fetches from `source`, applies `criteria`, optionally enriches the
/// shortlist, and records the whole run (including failures) in `db`.
/// Returns the matched listings.
pub fn run_once(
    db: &Db,
    source: &dyn ListingSource,
    criteria: &FilterCriteria,
    options: &RunOptions,
) -> Result<Vec<Internship>> {
    let run_id = db.record_run_start(source.name())?;
    let client = reqwest::blocking::Client::builder()
        .user_agent("internship-finder/0.1")
        .timeout(std::time::Duration::from_secs(30))
        .build()?;

    let fetch_result = source.fetch(&client);
    let all = match fetch_result {
        Ok(listings) => listings,
        Err(e) => {
            db.record_run_finish(run_id, 0, 0, Some(&e.to_string()))?;
            return Err(e);
        }
    };

    let total_fetched = all.len() as i64;
    let all_refs: Vec<&Internship> = all.iter().collect();
    db.save_listings(&all_refs)?;

    let mut matched: Vec<Internship> = criteria
        .apply(&all)
        .into_iter()
        .cloned()
        .collect();

    if options.enrich {
        for listing in matched.iter_mut().take(options.max_enrich) {
            enrich::enrich_listing(&client, listing);
        }
        // Re-apply criteria now that salary/skills may be populated, in case
        // the caller filtered on those fields.
        matched.retain(|l| criteria.matches(l));
    }

    let total_matched = matched.len() as i64;
    let refs: Vec<&Internship> = matched.iter().collect();
    db.save_matches(run_id, &refs)?;
    db.record_run_finish(run_id, total_fetched, total_matched, None)?;

    Ok(matched)
}
