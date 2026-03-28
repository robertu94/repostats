# RepoStats

RepoStats is a tool for collecting and visualizing download and clone statistics for your software projects across multiple platforms. It currently supports:

- **GitHub**: Repository clones (requires a personal access token).
- **crates.io**: Rust crate downloads.
- **PyPI**: Python package downloads.

The project consists of two main components:
1. `repostats-collector`: A command-line tool that fetches data from APIs and stores it in a SQLite database.
2. `repostats-web`: A web-based dashboard for visualizing and comparing the collected statistics.

## Features

- **Multi-source support**: Track GitHub clones, crates.io downloads, and PyPI downloads in one place.
- **Categorization**: Group projects to easily filter and aggregate statistics.
- **Interactive Dashboard**: Create custom comparison series, filter by source, group, or repository, and view trends over time.
- **SQLite Backend**: Lightweight and easy to manage data storage.

## Installation

### Prerequisites

Ensure you have the following installed:
- [Rust and Cargo](https://rustup.rs/)
- SQLite3 development libraries
- OpenSSL development libraries
- `pkg-config`

### Build

```bash
cargo build --release
```

The binaries will be available in `target/release/repostats-collector` and `target/release/repostats-web`.

## Configuration

RepoStats uses a JSON configuration file (defaulting to `config.json`). See `config_example.json` for a template.

### Configuration Fields

- `db_path`: The path where the SQLite database will be created/stored.
- `projects`: A list of projects to track. Each project can have:
  - `owner`: The GitHub repository owner.
  - `repo`: The GitHub repository name.
  - `github_token`: (Optional) Your GitHub Personal Access Token. Required for fetching clone statistics.
  - `cratesio`: (Optional) A list of crates.io packages associated with the project.
    - `package`: The name of the crate on crates.io.
  - `pypi`: (Optional) A list of PyPI packages associated with the project.
    - `package`: The name of the package on PyPI.
  - `groups`: (Optional) A list of strings to categorize the project.

## Usage

### Dagger (Recommended)

RepoStats now uses Dagger for reproducible builds and containerization.

#### 1. Build and get the Web Container
```bash
dagger call web --source=.
```

#### 2. Build and get the Collector Container
```bash
dagger call collector --source=.
```

#### 3. Run directly (if your local Dagger engine supports it)
```bash
dagger call web --source=. up
```

### Local Installation

Run the collector to fetch the latest statistics. It's recommended to run this periodically (e.g., via a cron job).

```bash
./target/release/repostats-collector [config.json]
```

### 2. Run the Web Dashboard

Start the web server to view the dashboard:

```bash
./target/release/repostats-web [config.json]
```

By default, the dashboard is available at `http://127.0.0.1:3000`.

### 3. Using the Dashboard

- **Date Range**: Select presets like "Last Week", "Last Year", or specify a custom range.
- **Comparison Series**: Click "+ Add Comparison Series" to compare different sets of data (e.g., compare two different projects or compare GitHub clones vs. crates.io downloads).
- **Filters**: For each series, you can filter by source, group, or individual repository.
- **Data View**: The dashboard provides both a line chart (powered by Chart.js) and a tabular breakdown of the data.

## License

This project is licensed under the MIT License - see the [LICENSE.md](LICENSE.md) file for details.
