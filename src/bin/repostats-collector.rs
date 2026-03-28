use anyhow::{Context, Error};
use sqlx::sqlite::{SqliteConnectOptions};
use sqlx::ConnectOptions;
use std::str::FromStr;
use repostats::*;

#[tokio::main]
async fn main() -> Result<(), Error> {
    let config_file = std::env::args().nth(1).unwrap_or("config.json".to_string());
    let config_str = std::fs::read_to_string(&config_file)?;
    let config: RepoStatsConfig = serde_json::from_str(&config_str)
        .with_context(|| format!("failed to parse config file {}", &config_file))?;
    let mut conn = SqliteConnectOptions::from_str(config.db_path.to_str().unwrap())?
        .create_if_missing(true)
        .foreign_keys(true)
        .connect()
        .await?;
    setup_database(&mut conn).await?;

    let client = reqwest::Client::new();

    let mut total_github_clones = 0;
    let mut total_cratesio_downloads = 0;
    let mut total_pypi_downloads = 0;

    for project in config.projects {
        let repo_id = insert_or_ignore_repo(&mut conn, &project.owner, &project.repo).await?;
        for group_name in &project.groups {
            let group_id = insert_or_ignore_group(&mut conn, group_name).await?;
            link_repo_to_group(&mut conn, group_id, repo_id).await?;
        }

        if let Some(token) = project.github_token {
            let mut headers = reqwest::header::HeaderMap::new();
            headers.insert(
                reqwest::header::ACCEPT,
                "application/vnd.github+json".parse()?,
            );
            headers.insert(
                reqwest::header::AUTHORIZATION,
                format!("Bearer {}", token).parse()?,
            );
            headers.insert(
                reqwest::header::USER_AGENT,
                "repostats (https://github.com/robertu94/repostats/)"
                    .parse()?,
            );

            match record_clones(&client, &headers, &mut conn, &project.owner, &project.repo).await {
                Ok(new_downloads) => total_github_clones += new_downloads,
                Err(e) => println!(
                    "failed to record clones for {}/{}: {}",
                    project.owner, project.repo, e
                ),
            }
        }

        for cratesio_config in project.cratesio {
            let config = CratesIOStatsConfig {
                package: cratesio_config.package,
                owner: project.owner.clone(),
                repo: project.repo.clone(),
            };
            match record_cratesio(&client, &mut conn, &config).await {
                Ok(new_downloads) => total_cratesio_downloads += new_downloads,
                Err(e) => println!(
                    "failed to record crates.io downloads for {}: {}",
                    config.package, e
                ),
            }
        }

        for pypi_config in project.pypi {
            let config = PypiStatsConfig {
                package: pypi_config.package,
                owner: project.owner.clone(),
                repo: project.repo.clone(),
            };
            match record_pypi(&client, &mut conn, &config).await {
                Ok(new_downloads) => total_pypi_downloads += new_downloads,
                Err(e) => println!(
                    "failed to record pypi downloads for {}: {}",
                    config.package, e
                ),
            }
        }
    }

    println!("{} new github clones recorded", total_github_clones);
    println!("{} new crates.io downloads recorded", total_cratesio_downloads);
    println!("{} new pypi downloads recorded", total_pypi_downloads);

    Ok(())
}
