use anyhow::{Context, Error};
use sqlx::sqlite::{SqliteConnection};
use std::collections::HashMap;

#[derive(serde::Deserialize, Debug)]
pub struct TrafficClonesResponse {
    pub timestamp: chrono::DateTime<chrono::Utc>,
    pub count: i64,
    pub uniques: i64,
}

#[derive(serde::Deserialize, Debug)]
pub struct TrafficResponse {
    pub count: i64,
    pub uniques: i64,
    pub clones: Vec<TrafficClonesResponse>,
}

#[derive(serde::Deserialize, Debug)]
pub struct CratesVersionDownloads {
    pub date: chrono::NaiveDate,
    pub downloads: i64,
    pub version: i64
}

#[derive(serde::Deserialize, Debug)]
pub struct CrateVersion {
    pub num: String,
    pub id: i64,

    #[serde(flatten)]
    pub extra: HashMap<String, serde_json::Value>
}

#[derive(serde::Deserialize, Debug)]
pub struct CratesVersionResponse {
    pub versions: Vec<CrateVersion>
}

#[derive(serde::Deserialize, Debug)]
pub struct CratesResponse {
    pub meta: HashMap<String, serde_json::Value>,
    pub version_downloads: Vec<CratesVersionDownloads>
}

#[derive(serde::Deserialize, Debug)]
pub struct CratesIORepoConfig {
    pub package: String,
}

#[derive(serde::Deserialize, Debug)]
pub struct PypiRepoConfig {
    pub package: String,
}

#[derive(serde::Deserialize, Debug)]
pub struct ProjectConfig {
    pub owner: String,
    pub repo: String,
    pub github_token: Option<String>,
    #[serde(default)]
    pub cratesio: Vec<CratesIORepoConfig>,
    #[serde(default)]
    pub pypi: Vec<PypiRepoConfig>,
    #[serde(default)]
    pub groups: Vec<String>,
}

#[derive(serde::Deserialize, Debug)]
pub struct CratesIOStatsConfig {
    pub package: String,
    pub repo: String,
    pub owner: String,
}

#[derive(serde::Deserialize, Debug)]
pub struct PypiDownloadStat {
    pub category: String,
    pub date: chrono::NaiveDate,
    pub downloads: i64,
}

#[derive(serde::Deserialize, Debug)]
pub struct PypiResponse {
    pub data: Vec<PypiDownloadStat>,
}

#[derive(serde::Deserialize, Debug)]
pub struct PypiStatsConfig {
    pub package: String,
    pub repo: String,
    pub owner: String,
}

#[derive(serde::Deserialize, Debug)]
pub struct RepoStatsConfig {
    pub db_path: std::path::PathBuf,
    pub projects: Vec<ProjectConfig>,
}

pub async fn insert_or_ignore_repo(
    conn: &mut SqliteConnection,
    owner: &str,
    repo: &str,
) -> Result<i64, Error> {
    sqlx::query(r#"INSERT OR IGNORE INTO repos(repo, owner) VALUES (?,?)"#)
        .bind(repo)
        .bind(owner)
        .execute(&mut *conn)
        .await?;
    sqlx::query_as::<_, (i64,)>(r#"SELECT id FROM repos where repo=? AND owner=?"#)
        .bind(repo)
        .bind(owner)
        .fetch_one(&mut *conn)
        .await
        .map(|v| v.0)
        .map_err(|e| e.into())
}

pub async fn insert_or_ignore_version(
    conn: &mut SqliteConnection,
    repo_id: i64,
    version: &str,
) -> Result<i64, Error> {
    sqlx::query(r#"INSERT OR IGNORE INTO versions(repo_id, version) VALUES (?,?)"#)
        .bind(repo_id)
        .bind(version)
        .execute(&mut *conn)
        .await?;
    sqlx::query_as::<_, (i64,)>(r#"SELECT id FROM versions where repo_id=? AND version=?"#)
        .bind(repo_id)
        .bind(version)
        .fetch_one(&mut *conn)
        .await
        .map(|v| v.0)
        .map_err(|e| e.into())
}

pub async fn insert_or_ignore_counts(
    conn: &mut SqliteConnection,
    repo_id: i64,
    count: i64,
    unique: i64,
    version_id: i64,
    timestamp: chrono::DateTime<chrono::Utc>,
    source_id: i64,
) -> Result<(), Error> {
    sqlx::query(
        r#"INSERT INTO downloads(repo_id, date, total_downloads, unique_downloads, source_id, version_id)
                               VALUES (?,?,?,?,?,?)
                               ON CONFLICT(repo_id, date, source_id, version_id) DO UPDATE SET 
                                total_downloads=max(total_downloads, excluded.total_downloads),
                                unique_downloads=max(unique_downloads, excluded.unique_downloads)
                               "#,
    )
    .bind(repo_id)
    .bind(timestamp.to_rfc3339_opts(chrono::SecondsFormat::Secs, true))
    .bind(count)
    .bind(unique)
    .bind(source_id)
    .bind(version_id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub async fn insert_or_ignore_group(conn: &mut SqliteConnection, name: &str) -> Result<i64, Error> {
    sqlx::query(r#"INSERT OR IGNORE INTO groups(name) VALUES (?)"#)
        .bind(name)
        .execute(&mut *conn)
        .await?;
    sqlx::query_as::<_, (i64,)>(r#"SELECT id FROM groups where name=?"#)
        .bind(name)
        .fetch_one(&mut *conn)
        .await
        .map(|v| v.0)
        .map_err(|e| e.into())
}

pub async fn link_repo_to_group(
    conn: &mut SqliteConnection,
    group_id: i64,
    repo_id: i64,
) -> Result<(), Error> {
    sqlx::query(r#"INSERT OR IGNORE INTO group_repos(group_id, repo_id) VALUES (?,?)"#)
        .bind(group_id)
        .bind(repo_id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

pub async fn setup_database(conn: &mut SqliteConnection) -> Result<(), Error> {
    let metadata_def = r#"
        CREATE TABLE IF NOT EXISTS metadata (
            schema_verison INTEGER PRIMARY KEY
        );
    "#;
    sqlx::query(&metadata_def).execute(&mut *conn).await?;
    let version = sqlx::query_as::<_, (i64,)>("SELECT schema_verison FROM metadata")
        .fetch_one(&mut *conn)
        .await
        .map(|v| v.0)
        .unwrap_or(0);

    if version < 1 {
        println!("initalizing database");
        let table_def = r#"
            CREATE TABLE IF NOT EXISTS repos (
                id INTEGER PRIMARY KEY,
                repo TEXT NOT NULL,
                owner TEXT NOT NULL,
                UNIQUE(repo, owner)
            );
            CREATE TABLE IF NOT EXISTS downloads (
                download_id INTEGER PRIMARY KEY,
                repo_id INTEGER,
                date TIMESTAMP NOT NULL,
                total_downloads INTEGER NOT NULL,
                unique_downloads INTEGER NOT NULL,
                FOREIGN KEY(repo_id) REFERENCES repos(id),
                UNIQUE(repo_id, date)
            );
            INSERT INTO metadata(schema_verison) VALUES (1);
        "#;
        sqlx::query(&table_def).execute(&mut *conn).await?;
    }
    if version < 2 {
        let migration = r#"
                create table if not exists sources (
                    id integer primary key,
                    source text not null,
                    unique(source)
                );
                create table if not exists versions (
                    id INTEGER PRIMARY KEY,
                    version TEXT NOT NULL,
                    repo_id INTEGER,
                    FOREIGN KEY(repo_id) REFERENCES repos(id),
                    UNIQUE(REPO_ID,VERSION)
                );
                INSERT OR IGNORE INTO sources(id, source) VALUES(1,"github_clones");
                INSERT OR IGNORE INTO sources(id, source) VALUES(2,"crates.io");

                -- Create a default empty version for each existing repo
                INSERT OR IGNORE INTO versions(repo_id, version) SELECT id, "" FROM repos;

                CREATE TABLE downloads_new (
                    download_id INTEGER PRIMARY KEY,
                    repo_id INTEGER,
                    date TIMESTAMP NOT NULL,
                    total_downloads INTEGER NOT NULL,
                    unique_downloads INTEGER NOT NULL,
                    source_id INTEGER NOT NULL DEFAULT 1,
                    version_id INTEGER NOT NULL,
                    FOREIGN KEY(repo_id) REFERENCES repos(id),
                    FOREIGN KEY(source_id) REFERENCES sources(id),
                    FOREIGN KEY(version_id) REFERENCES versions(id),
                    UNIQUE(repo_id, date, source_id, version_id)
                );

                INSERT INTO downloads_new(download_id, repo_id, date, total_downloads, unique_downloads, source_id, version_id)
                SELECT d.download_id, d.repo_id, d.date, d.total_downloads, d.unique_downloads, 1, v.id
                FROM downloads d
                JOIN versions v ON v.repo_id = d.repo_id AND v.version = "";

                DROP TABLE downloads;
                ALTER TABLE downloads_new RENAME TO downloads;

                UPDATE metadata SET schema_verison = 2;
            "#;
        sqlx::query(&migration).execute(&mut *conn).await?;
    }
    if version < 3 {
        let migration = r#"
                INSERT OR IGNORE INTO sources(id, source) VALUES(3,"pypi");
                UPDATE metadata SET schema_verison = 3;
            "#;
        sqlx::query(&migration).execute(&mut *conn).await?;
    }
    if version < 4 {
        let migration = r#"
                CREATE TABLE IF NOT EXISTS groups (
                    id INTEGER PRIMARY KEY,
                    name TEXT NOT NULL,
                    UNIQUE(name)
                );
                CREATE TABLE IF NOT EXISTS group_repos (
                    group_id INTEGER NOT NULL,
                    repo_id INTEGER NOT NULL,
                    FOREIGN KEY(group_id) REFERENCES groups(id),
                    FOREIGN KEY(repo_id) REFERENCES repos(id),
                    PRIMARY KEY(group_id, repo_id)
                );
                UPDATE metadata SET schema_verison = 4;
            "#;
        sqlx::query(&migration).execute(&mut *conn).await?;
    }
    Ok(())
}

pub async fn record_clones(
    client: &reqwest::Client,
    headers: &reqwest::header::HeaderMap,
    conn: &mut SqliteConnection,
    owner: &str,
    repo: &str,
) -> Result<i64, Error> {
    let url = format!(
        "https://api.github.com/repos/{}/{}/traffic/clones",
        &owner, &repo
    );
    let traffic = client
        .get(&url)
        .headers(headers.clone())
        .send()
        .await
        .with_context(|| format!("failed to get url {}", &url))?
        .error_for_status()
        .with_context(|| {
            format!(
                "github returned error status for url {}: probably permissions related",
                &url
            )
        })?
        .json::<TrafficResponse>()
        .await
        .with_context(|| format!("failed to parse response for url {}", &url))?;
    let mut new_downloads = 0;
    let github_clone_id =
        sqlx::query_as::<_, (i64,)>(r#"select id from sources where source == "github_clones""#)
            .fetch_one(&mut *conn)
            .await
            .map(|v| v.0)
            .unwrap_or(0);
    for clones in traffic.clones {
        let repo_id = insert_or_ignore_repo(&mut *conn, &owner, &repo)
            .await
            .with_context(|| format!("failed to write clones for url {}", &url))?;
        let version_id = insert_or_ignore_version(&mut *conn, repo_id, "").await?;
        insert_or_ignore_counts(
            &mut *conn,
            repo_id,
            clones.count,
            clones.uniques,
            version_id,
            clones.timestamp,
            github_clone_id,
        )
        .await?;
        new_downloads += clones.count;
    }
    Ok(new_downloads)
}

pub async fn record_cratesio(
    client: &reqwest::Client,
    conn: &mut SqliteConnection,
    cratesio_config: &CratesIOStatsConfig,
) -> Result<i64, Error> {
    let cratesio_source_id =
        sqlx::query_as::<_, (i64,)>(r#"select id from sources where source == "crates.io""#)
            .fetch_one(&mut *conn)
            .await
            .map(|v| v.0)
            .unwrap_or(0);

    let mut headers = reqwest::header::HeaderMap::new();
    headers.insert(reqwest::header::ACCEPT, "application/json".parse()?);
    headers.insert(
        reqwest::header::USER_AGENT,
        "repostats (https://github.com/robertu94/repostats/)"
            .parse()?,
    );

    let version_url = format!(
        "https://crates.io/api/v1/crates/{}/versions",
        &cratesio_config.package
    );
    let versions_response = client
        .get(&version_url)
        .headers(headers.clone())
        .send()
        .await
        .with_context(|| format!("failed to get url {}", &version_url))?
        .error_for_status()
        .with_context(|| format!("crates.io returned error status for url {}", &version_url))?
        .json::<CratesVersionResponse>()
        .await?;

    let mut versions = HashMap::<i64, String>::new();
    for version in &versions_response.versions {
        versions.insert(version.id, version.num.clone());
    }

    let traffic_url = format!(
        "https://crates.io/api/v1/crates/{}/downloads",
        &cratesio_config.package
    );
    let traffic = client
        .get(&traffic_url)
        .headers(headers.clone())
        .send()
        .await
        .with_context(|| format!("failed to get url {}", &traffic_url))?
        .error_for_status()
        .with_context(|| format!("crates.io returned error status for url {}", &traffic_url))?
        .json::<CratesResponse>()
        .await?;

    let repo_id = insert_or_ignore_repo(&mut *conn, &cratesio_config.owner, &cratesio_config.repo).await?;
    let mut total_downloads = 0;
    for i in traffic.version_downloads {
        let downloads = i.downloads;
        let date = chrono::DateTime::<chrono::Utc>::from_naive_utc_and_offset(
            i.date.and_hms_opt(0, 0, 0).unwrap(),
            chrono::Utc,
        );
        let version_str = &versions[&i.version];
        let version_id = insert_or_ignore_version(&mut *conn, repo_id, version_str).await?;
        insert_or_ignore_counts(
            &mut *conn,
            repo_id,
            downloads,
            downloads,
            version_id,
            date,
            cratesio_source_id,
        )
        .await?;
        total_downloads += downloads;
    }
    Ok(total_downloads)
}

pub async fn record_pypi(
    client: &reqwest::Client,
    conn: &mut SqliteConnection,
    pypi_config: &PypiStatsConfig,
) -> Result<i64, Error> {
    let pypi_source_id =
        sqlx::query_as::<_, (i64,)>(r#"select id from sources where source == "pypi""#)
            .fetch_one(&mut *conn)
            .await
            .map(|v| v.0)
            .unwrap_or(0);

    let mut headers = reqwest::header::HeaderMap::new();
    headers.insert(reqwest::header::ACCEPT, "application/json".parse()?);
    headers.insert(
        reqwest::header::USER_AGENT,
        "repostats (https://github.com/robertu94/repostats/)"
            .parse()?,
    );

    let traffic_url = format!(
        "https://pypistats.org/api/packages/{}/overall",
        &pypi_config.package
    );
    let traffic = client
        .get(&traffic_url)
        .headers(headers.clone())
        .send()
        .await
        .with_context(|| format!("failed to get url {}", &traffic_url))?
        .error_for_status()
        .with_context(|| format!("pypistats.org returned error status for url {}", &traffic_url))?
        .json::<PypiResponse>()
        .await?;

    let repo_id = insert_or_ignore_repo(&mut *conn, &pypi_config.owner, &pypi_config.repo).await?;
    let version_id = insert_or_ignore_version(&mut *conn, repo_id, "").await?;

    let mut total_downloads = 0;
    for i in traffic.data {
        if i.category == "without_mirrors" {
            let downloads = i.downloads;
            let date = chrono::DateTime::<chrono::Utc>::from_naive_utc_and_offset(
                i.date.and_hms_opt(0, 0, 0).unwrap(),
                chrono::Utc,
            );
            insert_or_ignore_counts(
                &mut *conn,
                repo_id,
                downloads,
                downloads,
                version_id,
                date,
                pypi_source_id,
            )
            .await?;
            total_downloads += downloads;
        }
    }
    Ok(total_downloads)
}
