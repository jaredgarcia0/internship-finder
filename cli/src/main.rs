use clap::{Parser, Subcommand};
use finder_core::{Db, FilterCriteria, RunOptions, SimplifyJobsSource, WorkMode};
use tabled::{Table, Tabled};

#[derive(Parser)]
#[command(name = "internship-finder", about = "Find and filter internship listings")]
struct Cli {
    #[arg(long, default_value = "internships.db", global = true)]
    db: String,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Fetch the latest listings, filter them, store the run, and print matches.
    Fetch(FetchArgs),
    /// Print the matches from the most recent stored run (no network access).
    Last,
    /// Print a history of past runs (for monitoring).
    Runs {
        #[arg(long, default_value_t = 20)]
        limit: i64,
    },
}

#[derive(clap::Args)]
struct FetchArgs {
    /// remote | hybrid | onsite
    #[arg(long)]
    work_mode: Option<String>,

    /// Role keyword, repeatable (matches title or category), e.g. --role rust --role backend
    #[arg(long = "role")]
    role_keywords: Vec<String>,

    /// Substring match against listing locations
    #[arg(long)]
    location: Option<String>,

    /// Minimum salary (requires --enrich; only matches listings with detected salary data)
    #[arg(long)]
    min_salary: Option<f64>,

    /// Required skill keyword, repeatable (requires --enrich)
    #[arg(long = "skill")]
    required_skills: Vec<String>,

    /// Only include listings currently marked active
    #[arg(long, default_value_t = true)]
    active_only: bool,

    /// Fetch each shortlisted posting's own page to detect salary/skills (slower)
    #[arg(long, default_value_t = false)]
    enrich: bool,

    /// Cap on how many shortlisted listings get enriched
    #[arg(long, default_value_t = 50)]
    max_enrich: usize,

    /// Limit how many matches are printed
    #[arg(long, default_value_t = 30)]
    limit: usize,
}

#[derive(Tabled)]
struct Row {
    company: String,
    title: String,
    mode: String,
    #[tabled(rename = "location")]
    location: String,
    terms: String,
    posted: String,
    salary: String,
    skills: String,
    url: String,
}

fn to_row(l: &finder_core::Internship) -> Row {
    Row {
        company: l.company.clone(),
        title: truncate(&l.title, 40),
        mode: l.work_mode.as_str().to_string(),
        location: truncate(&l.locations.join(", "), 25),
        terms: l.terms.join(", "),
        posted: l.date_posted.format("%Y-%m-%d").to_string(),
        salary: l
            .salary
            .as_ref()
            .map(|s| s.raw_text.clone())
            .unwrap_or_else(|| "-".to_string()),
        skills: if l.skills.is_empty() {
            "-".to_string()
        } else {
            l.skills.join(",")
        },
        url: l.url.clone(),
    }
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() > max {
        format!("{}…", s.chars().take(max.saturating_sub(1)).collect::<String>())
    } else {
        s.to_string()
    }
}

fn print_listings(listings: &[finder_core::Internship], limit: usize) {
    let rows: Vec<Row> = listings.iter().take(limit).map(to_row).collect();
    if rows.is_empty() {
        println!("No matching listings.");
        return;
    }
    println!("{}", Table::new(rows));
    if listings.len() > limit {
        println!("... and {} more (raise --limit to see them)", listings.len() - limit);
    }
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let db = Db::open(&cli.db)?;

    match cli.command {
        Command::Fetch(args) => {
            let mut criteria = FilterCriteria {
                active_only: args.active_only,
                role_keywords: args.role_keywords,
                location_contains: args.location,
                min_salary: args.min_salary,
                required_skills: args.required_skills,
                ..Default::default()
            };
            if let Some(mode_str) = &args.work_mode {
                criteria.work_mode = Some(
                    WorkMode::from_str(mode_str)
                        .ok_or_else(|| anyhow::anyhow!("invalid --work-mode: {mode_str}"))?,
                );
            }

            let source = SimplifyJobsSource::default();
            let options = RunOptions {
                enrich: args.enrich,
                max_enrich: args.max_enrich,
            };

            println!("Fetching from {}...", source.feed_url);
            let matches = finder_core::run_once(&db, &source, &criteria, &options)?;
            println!("{} listing(s) matched your filters.\n", matches.len());
            print_listings(&matches, args.limit);
        }
        Command::Last => {
            let matches = db.latest_matches()?;
            print_listings(&matches, matches.len());
        }
        Command::Runs { limit } => {
            let runs = db.list_runs(limit)?;
            if runs.is_empty() {
                println!("No runs recorded yet. Try `internship-finder fetch`.");
            }
            for r in runs {
                let status = match &r.error {
                    Some(e) => format!("ERROR: {e}"),
                    None if r.finished_at.is_some() => "ok".to_string(),
                    None => "in progress / crashed before finishing".to_string(),
                };
                println!(
                    "#{:<4} {}  source={:<14} fetched={:<6} matched={:<5} {}",
                    r.id,
                    r.started_at.format("%Y-%m-%d %H:%M:%S"),
                    r.source,
                    r.total_fetched,
                    r.total_matched,
                    status
                );
            }
        }
    }

    Ok(())
}
