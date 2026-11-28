use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkMode {
    Remote,
    Hybrid,
    OnSite,
    Unknown,
}

impl WorkMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            WorkMode::Remote => "remote",
            WorkMode::Hybrid => "hybrid",
            WorkMode::OnSite => "onsite",
            WorkMode::Unknown => "unknown",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "remote" => Some(WorkMode::Remote),
            "hybrid" => Some(WorkMode::Hybrid),
            "onsite" | "on-site" | "in-person" => Some(WorkMode::OnSite),
            "unknown" => Some(WorkMode::Unknown),
            _ => None,
        }
    }

    /// Infer from the raw location strings a listing source gives us.
    pub fn infer(locations: &[String]) -> Self {
        let joined = locations.join(" ").to_lowercase();
        if joined.contains("remote") {
            WorkMode::Remote
        } else if joined.contains("hybrid") {
            WorkMode::Hybrid
        } else if locations.is_empty() {
            WorkMode::Unknown
        } else {
            WorkMode::OnSite
        }
    }
}

/// Salary info, usually populated only after the enrichment pass (Phase 2),
/// since the primary feed does not carry compensation data.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SalaryInfo {
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub currency: String,
    pub period: String, // "hour", "year", etc.
    pub raw_text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Internship {
    pub id: String,
    pub source: String,
    pub company: String,
    pub title: String,
    pub category: String,
    pub locations: Vec<String>,
    pub work_mode: WorkMode,
    pub terms: Vec<String>,
    pub active: bool,
    pub date_posted: DateTime<Utc>,
    pub date_updated: DateTime<Utc>,
    pub url: String,
    pub company_url: Option<String>,
    pub sponsorship: Option<String>,
    pub degrees: Vec<String>,
    /// Not present in the primary feed; filled in by the optional enrichment pass.
    pub salary: Option<SalaryInfo>,
    /// Not present in the primary feed; filled in by the optional enrichment pass.
    pub application_deadline: Option<DateTime<Utc>>,
    /// Keywords detected in the posting body by the enrichment pass. Empty until enriched.
    pub skills: Vec<String>,
}
