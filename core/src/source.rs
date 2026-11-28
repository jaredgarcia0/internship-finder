use crate::models::{Internship, WorkMode};
use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use serde::Deserialize;

pub trait ListingSource {
    fn name(&self) -> &str;
    fn fetch(&self, client: &reqwest::blocking::Client) -> Result<Vec<Internship>>;
}

/// Raw shape of a record in SimplifyJobs' community-maintained internship feed
/// (e.g. https://github.com/SimplifyJobs/Summer2027-Internships), served as a
/// flat JSON array with no auth required.
#[derive(Debug, Deserialize)]
struct RawListing {
    source: Option<String>,
    category: Option<String>,
    company_name: String,
    id: String,
    title: String,
    active: bool,
    #[serde(default)]
    terms: Vec<String>,
    date_updated: i64,
    date_posted: i64,
    url: String,
    #[serde(default)]
    locations: Vec<String>,
    company_url: Option<String>,
    is_visible: Option<bool>,
    sponsorship: Option<String>,
    #[serde(default)]
    degrees: Vec<String>,
}

fn unix_to_utc(secs: i64) -> DateTime<Utc> {
    DateTime::from_timestamp(secs, 0).unwrap_or_else(Utc::now)
}

impl From<RawListing> for Internship {
    fn from(r: RawListing) -> Self {
        Internship {
            id: r.id,
            source: r.source.unwrap_or_else(|| "simplifyjobs".to_string()),
            company: r.company_name,
            title: r.title,
            category: r.category.unwrap_or_default(),
            work_mode: WorkMode::infer(&r.locations),
            locations: r.locations,
            terms: r.terms,
            active: r.active && r.is_visible.unwrap_or(true),
            date_posted: unix_to_utc(r.date_posted),
            date_updated: unix_to_utc(r.date_updated),
            url: r.url,
            company_url: r.company_url,
            sponsorship: r.sponsorship,
            degrees: r.degrees,
            salary: None,
            application_deadline: None,
            skills: Vec::new(),
        }
    }
}

pub struct SimplifyJobsSource {
    pub feed_url: String,
}

impl Default for SimplifyJobsSource {
    fn default() -> Self {
        Self {
            feed_url: "https://raw.githubusercontent.com/SimplifyJobs/Summer2027-Internships/dev/.github/scripts/listings.json".to_string(),
        }
    }
}

impl ListingSource for SimplifyJobsSource {
    fn name(&self) -> &str {
        "simplifyjobs"
    }

    fn fetch(&self, client: &reqwest::blocking::Client) -> Result<Vec<Internship>> {
        let resp = client
            .get(&self.feed_url)
            .send()
            .context("requesting SimplifyJobs listings feed")?
            .error_for_status()
            .context("SimplifyJobs feed returned an error status")?;
        let raw: Vec<RawListing> = resp
            .json()
            .context("parsing SimplifyJobs listings feed as JSON")?;
        Ok(raw.into_iter().map(Internship::from).collect())
    }
}
