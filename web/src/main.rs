use axum::{
    extract::{Query, State},
    http::{header, StatusCode},
    response::{Html, IntoResponse},
    routing::{get, post},
    Json, Router,
};
use finder_core::{Db, FilterCriteria, Internship, RunOptions, SimplifyJobsSource, WorkMode};
use serde::Deserialize;
use std::sync::Arc;

#[derive(Clone)]
struct AppState {
    db: Arc<Db>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();

    let db_path = std::env::var("FINDER_DB").unwrap_or_else(|_| "internships.db".to_string());
    let db = Arc::new(Db::open(&db_path)?);
    let state = AppState { db };

    let app = Router::new()
        .route("/", get(index))
        .route("/app.js", get(app_js))
        .route("/style.css", get(style_css))
        .route("/api/runs", get(api_runs))
        .route("/api/listings", get(api_listings))
        .route("/api/run", post(api_trigger_run))
        .with_state(state);

    let addr = std::env::var("FINDER_ADDR").unwrap_or_else(|_| "0.0.0.0:3000".to_string());
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    tracing::info!("listening on http://{addr}");
    axum::serve(listener, app).await?;
    Ok(())
}

async fn index() -> Html<&'static str> {
    Html(include_str!("../static/index.html"))
}

async fn app_js() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "application/javascript")],
        include_str!("../static/app.js"),
    )
}

async fn style_css() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/css")],
        include_str!("../static/style.css"),
    )
}

#[derive(Deserialize)]
struct RunsQuery {
    limit: Option<i64>,
}

async fn api_runs(State(state): State<AppState>, Query(q): Query<RunsQuery>) -> impl IntoResponse {
    match state.db.list_runs(q.limit.unwrap_or(30)) {
        Ok(runs) => Json(runs).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

#[derive(Deserialize)]
struct ListingsQuery {
    run_id: Option<i64>,
    work_mode: Option<String>,
    /// comma-separated keywords
    role: Option<String>,
    location: Option<String>,
    #[serde(default)]
    active_only: bool,
}

fn build_criteria(
    work_mode: &Option<String>,
    role: &Option<String>,
    location: &Option<String>,
    active_only: bool,
) -> FilterCriteria {
    let mut criteria = FilterCriteria {
        active_only,
        ..Default::default()
    };
    if let Some(role) = role {
        criteria.role_keywords = role
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
    }
    criteria.location_contains = location.clone().filter(|s| !s.is_empty());
    if let Some(mode) = work_mode {
        criteria.work_mode = WorkMode::from_str(mode);
    }
    criteria
}

async fn api_listings(
    State(state): State<AppState>,
    Query(q): Query<ListingsQuery>,
) -> impl IntoResponse {
    // With no run_id, filter across every listing ever fetched rather than
    // just the subset that happened to pass whichever criteria were active
    // during the most recent "Run fetch now" — otherwise a filter like
    // work_mode=remote could find nothing just because the last run used a
    // narrower (or differently scoped) filter at fetch time.
    let listings_result = match q.run_id {
        Some(id) => state.db.matches_for_run(id),
        None => state.db.all_listings(),
    };
    let listings = match listings_result {
        Ok(l) => l,
        Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    };

    let criteria = build_criteria(&q.work_mode, &q.role, &q.location, q.active_only);
    let filtered: Vec<&Internship> = criteria.apply(&listings);
    Json(filtered).into_response()
}

#[derive(Deserialize, Default)]
struct RunRequest {
    role: Option<String>,
    work_mode: Option<String>,
    location: Option<String>,
    #[serde(default)]
    active_only: bool,
    #[serde(default)]
    enrich: bool,
}

async fn api_trigger_run(
    State(state): State<AppState>,
    Json(req): Json<RunRequest>,
) -> impl IntoResponse {
    let db = state.db.clone();
    let result = tokio::task::spawn_blocking(move || {
        let criteria = build_criteria(&req.work_mode, &req.role, &req.location, req.active_only);
        let source = SimplifyJobsSource::default();
        let options = RunOptions {
            enrich: req.enrich,
            ..Default::default()
        };
        finder_core::run_once(&db, &source, &criteria, &options)
    })
    .await;

    match result {
        Ok(Ok(matches)) => Json(serde_json::json!({ "matched": matches.len() })).into_response(),
        Ok(Err(e)) => (StatusCode::BAD_GATEWAY, e.to_string()).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}
