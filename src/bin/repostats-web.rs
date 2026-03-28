use axum::{
    extract::{State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use sqlx::sqlite::SqlitePool;
use std::net::SocketAddr;
use tower_http::services::ServeDir;
use repostats::*;
use anyhow::Result;

#[derive(Clone)]
struct AppState {
    pool: SqlitePool,
}

#[derive(Serialize, sqlx::FromRow)]
struct Repo {
    id: i64,
    repo: String,
    owner: String,
}

#[derive(Serialize, sqlx::FromRow)]
struct Group {
    id: i64,
    name: String,
}

#[derive(Serialize, sqlx::FromRow)]
struct Source {
    id: i64,
    source: String,
}

#[derive(Deserialize, Debug, Clone)]
struct StatsFilter {
    #[serde(default)]
    repos: Vec<i64>,
    #[serde(default)]
    groups: Vec<i64>,
    #[serde(default)]
    sources: Vec<i64>,
    label: Option<String>,
}

#[derive(Deserialize, Debug)]
struct StatsQuery {
    queries: Vec<StatsFilter>,
    start_date: Option<chrono::NaiveDate>,
    end_date: Option<chrono::NaiveDate>,
}

#[derive(Serialize)]
struct StatsPoint {
    date: String,
    count: i64,
}

#[derive(Serialize)]
struct StatsSeries {
    label: String,
    points: Vec<StatsPoint>,
}

async fn get_repos(State(state): State<AppState>) -> Result<Json<Vec<Repo>>, StatusCode> {
    sqlx::query_as::<_, Repo>("SELECT id, repo, owner FROM repos ORDER BY owner, repo")
        .fetch_all(&state.pool)
        .await
        .map(Json)
        .map_err(|e| {
            println!("DB Error: {}", e);
            StatusCode::INTERNAL_SERVER_ERROR
        })
}

async fn get_groups(State(state): State<AppState>) -> Result<Json<Vec<Group>>, StatusCode> {
    sqlx::query_as::<_, Group>("SELECT id, name FROM groups ORDER BY name")
        .fetch_all(&state.pool)
        .await
        .map(Json)
        .map_err(|e| {
            println!("DB Error: {}", e);
            StatusCode::INTERNAL_SERVER_ERROR
        })
}

async fn get_sources(State(state): State<AppState>) -> Result<Json<Vec<Source>>, StatusCode> {
    sqlx::query_as::<_, Source>("SELECT id, source FROM sources ORDER BY source")
        .fetch_all(&state.pool)
        .await
        .map(Json)
        .map_err(|e| {
            println!("DB Error: {}", e);
            StatusCode::INTERNAL_SERVER_ERROR
        })
}

async fn get_stats(
    State(state): State<AppState>,
    Json(query): Json<StatsQuery>,
) -> Result<Json<Vec<StatsSeries>>, StatusCode> {
    let mut all_series = Vec::new();
    
    for filter in query.queries {
        let mut sql = "SELECT date(date) as day, SUM(total_downloads) as count FROM downloads d ".to_string();
        
        let mut conditions = Vec::new();
        
        if !filter.groups.is_empty() {
            sql.push_str("JOIN group_repos gr ON d.repo_id = gr.repo_id ");
            conditions.push(format!("gr.group_id IN ({})", filter.groups.iter().map(|id| id.to_string()).collect::<Vec<_>>().join(",")));
        }
        
        if !filter.repos.is_empty() {
            conditions.push(format!("d.repo_id IN ({})", filter.repos.iter().map(|id| id.to_string()).collect::<Vec<_>>().join(",")));
        }
        
        if !filter.sources.is_empty() {
            conditions.push(format!("d.source_id IN ({})", filter.sources.iter().map(|id| id.to_string()).collect::<Vec<_>>().join(",")));
        }
        
        if let Some(start) = query.start_date {
            conditions.push(format!("d.date >= '{}'", start.format("%Y-%m-%d")));
        }
        
        if let Some(end) = query.end_date {
            conditions.push(format!("d.date <= '{}'", end.format("%Y-%m-%d")));
        }
        
        if !conditions.is_empty() {
            sql.push_str(" WHERE ");
            sql.push_str(&conditions.join(" AND "));
        }
        
        sql.push_str(" GROUP BY day ORDER BY day");
        
        let rows = sqlx::query_as::<_, (String, i64)>(&sql)
            .fetch_all(&state.pool)
            .await
            .map_err(|e| {
                println!("SQL Error: {}", e);
                StatusCode::INTERNAL_SERVER_ERROR
            })?;
        
        let points = rows.into_iter().map(|(date, count)| StatsPoint { date, count }).collect();
        let label = filter.label.unwrap_or_else(|| "Series".to_string());
        
        all_series.push(StatsSeries { label, points });
    }
    
    Ok(Json(all_series))
}

#[tokio::main]
async fn main() -> Result<()> {
    let config_file = std::env::args().nth(1).unwrap_or("config.json".to_string());
    let config_str = std::fs::read_to_string(&config_file)?;
    let config: RepoStatsConfig = serde_json::from_str(&config_str)?;
    
    let pool = SqlitePool::connect(config.db_path.to_str().unwrap()).await?;
    
    let state = AppState { pool };
    
    let app = Router::new()
        .route("/api/repos", get(get_repos))
        .route("/api/groups", get(get_groups))
        .route("/api/sources", get(get_sources))
        .route("/api/stats", post(get_stats))
        .fallback_service(ServeDir::new("static"))
        .with_state(state);
    
    let addr = SocketAddr::from(([0, 0, 0, 0], 3000));
    println!("listening on http://{}", addr);
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    
    Ok(())
}
