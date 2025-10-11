# learn-rust

Minimal Axum + MySQL backend with simple scrapers.

## Run

Set environment variables (optional):

- `BIND_HOST` (default `127.0.0.1`)
- `BIND_PORT` (default `3000`)
- `DATABASE_URL` (required for DB features used by the project)

Run the server:

```powershell
cargo run
```

## Scraper endpoints

- GET /scraper/ongoing -> returns JSON list of ongoing anime
- GET /scraper/completed -> returns JSON list of completed anime
- GET /scraper/detail?url=... -> returns detailed info for an anime (requires `url` query param)

## Tests

Run tests with:

```powershell
cargo test
```

Notes

- The scrapers use `reqwest` + `scraper` crates and fetch live HTML from the configured targets. Use responsibly and respect target site terms.
