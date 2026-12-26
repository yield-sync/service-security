# service-security

Pulls company data from SEC EDGAR (submissions and company facts) into the shared `yield_sync_v1` database once a
day, and answers other services' lookups of that data (see API).

## Who owns which tables

Every Yield Sync service shares one MySQL 8 database (`yield_sync_v1`). Each service creates and changes only its own
tables, listed here. It can read the others, but never changes them.

| Service | Owns |
|---|---|
| server | `user`, `user_recovery`, `user_verification` |
| service-asset | `asset`, `sector`, `industry` |
| service-security | `security`, `security_profile`, `security_exchange_ticker`, `security_estimated_earnings_and_revenue`, `filing`, the `filing_*` tables, `sec_filing_info`, `sec_submission_file_hash` |
| service-cryptocurrency | `cryptocurrency`, `cryptocurrency_platform`, `query_cryptocurrency` |
| service-portfolio | `portfolio`, `portfolio_allocation_sector`, `position` and its triggers |
| service-candle | `asset_candle` |

The code that actually creates each service's tables is its migrations file.

## What it owns

These tables and seed data, created by this service on start by `database_schema::prepare`
(`src/database_schema/mod.rs`). Migrations are recorded in `service_security_schema_migration`.

- `security`, `security_profile`, `security_exchange_ticker`, `security_estimated_earnings_and_revenue`
- `filing` and the `filing_*` value tables, `sec_filing_info` (seeded on every start), `sec_submission_file_hash`

```
src/database_schema/
	mod.rs         prepare() (runs on start)
	migration.rs   the numbered migrations (SQL)
	seed.rs        sec_filing_info, written on every start
	view.rs        drops the retired views (v_asset_security, v_security_*, v_stock)
```

## Assets come from service-asset

Each security's `asset` row belongs to service-asset. On every sync this service calls `POST /asset/security` with the
CIK, name, and the sector and industry from the SIC code, and stores the returned `asset_id` on the `security` row.
The call is safe to repeat: the same CIK always gets the same asset.

When the API shows a stock, it gets the stock's name, sector and industry from service-asset (`POST /asset/batch`). It
never reads the `asset` table.

## Earnings estimates

After each sync, estimated EPS and revenue (2 years back, 120 days ahead) are saved to
`security_estimated_earnings_and_revenue`:

1. From Massive, if `API__MASSIVE__KEY` is set (needs the Benzinga Earnings add-on).
2. From FMP, if `API__FMP__KEY` is set and Massive has no key, fails or returns nothing.
3. With neither key, this step is skipped.

An estimate is dated by the period it covers once that 10-Q or 10-K is in, and by its announcement date until then.

## API

The API starts with the service and keeps answering while a sync runs. It doesn't start with `--once`.

### `GET /health`

Returns `ok`. Needs no key.

Every route below needs `Authorization: Bearer <APP__SERVICE_KEY>` (wrong or missing: 401). Routes that show a name,
sector or industry ask service-asset for it and answer 503 if it's down.

### `GET /security/{cik}`

A stock's profile, tickers, latest SEC facts and earnings (server's `/api/stock/{cik}` returns this as it is). The CIK
matches with or without leading zeros. 400 if it isn't numeric, 404 if there's no such stock.

```json
{
	"stock": {
		"asset_id": 1, "cik": "320193", "name": "Apple Inc.", "sector": "Technology", "industry": "Consumer Electronics",
		"symbol": "AAPL", "exchange": "Nasdaq", "tickers": [{ "ticker": "AAPL", "exchange": "Nasdaq" }],
		"sic": "3571", "ein": null, "entity_type": "operating", "ipo_date": null, "ceo": null, "full_time_employees": null,
		"website": "apple.com", "phone": "408-996-1010", "description": "Phones",
		"business_address": { "street1": "One Apple Park Way", "street2": null, "city": "Cupertino", "state": "CA", "zip": "95014", "country": "US" },
		"mailing_address": { "street1": null, "street2": null, "city": null, "state": null, "zip": null, "country": null },
		"latest_facts": { "shares_outstanding": { "value": 14840390000, "period_end": "2025-07-18", "accession_number": "0000320193-25-000002" }, "assets": null, "liabilities": null },
		"updated_at": "2026-12-20T21:04:00Z"
	},
	"earnings": [
		{ "report_date": "2025-06-28", "eps_estimated": 1.43, "eps_actual": 1.57, "revenue_estimated": 89000000000, "revenue_actual": 94036000000, "net_income_actual": 23434000000, "operating_cash_flow_actual": 27867000000, "accession_number": "0000320193-25-000002" }
	]
}
```

`symbol` and `exchange` are the first ticker alphabetically, null if it has none. `earnings` merges third-party
estimates with SEC actuals by report date, newest first, at most 8; either side is null when there isn't one.

### `GET /security/ticker/{ticker}`

Same as by CIK, for the security that owns the ticker. `brk.b` finds `BRK-B`. 404 if no security has it.

### `GET /security/search?q=AAP&limit=25`

Ticker prefix search: an exact ticker first, then shorter tickers, one row per ticker. `limit` defaults to 25, at most
100. 400 if `q` has no ticker characters.

```json
[{ "asset_id": 1, "cik": "320193", "name": "Apple Inc.", "sector": "Technology", "industry": "Consumer Electronics", "symbol": "AAPL", "exchange": "Nasdaq" }]
```

### `POST /security/batch`

Looks up many securities at once (service-portfolio uses it to show a portfolio).

Body: `{ "ciks": ["320193", "789019"] }`, at most 500. Response, one entry per security found (unknown CIKs are left
out, duplicates come back once):

```json
[
	{ "cik": "320193", "ticker": "AAPL", "exchange": "Nasdaq" },
	{ "cik": "789019", "ticker": "MSFT", "exchange": "Nasdaq" }
]
```

`ticker` is the security's main ticker: a company with several (BRK-A, BRK-B) gets the first by ticker, then exchange.
`ticker` and `exchange` are null if it has none. 400 if there are more than 500 CIKs.

## Deploy order

service-asset first. This service checks for `asset.security_cik` on start and exits with an error if it's missing.

## Configuration

See `.env.example`. `APP__SERVICE_ASSET__URL` and `APP__SERVICE_ASSET__KEY` are required (the key must match
service-asset's `APP__SERVICE_KEY`). `APP__SERVICE_KEY` is required unless you run with `--once` or `--estimates-only`: it's the key other
services send to the API, and server's and service-portfolio's `APP__SERVICE_SECURITY__KEY` must be the same value. `PORT` is the
API's port (default `8080`).

On start it creates the database in the URL (e.g. `yield_sync_v1`) if it doesn't exist yet, so the MySQL user needs
`CREATE` permission on it.

## Tests

```sh
cargo test
```

The database tests are ignored by default. Point `APP__DATABASE__URL` at a scratch database that service-asset has
already set up, then run:

```sh
cargo test -- --include-ignored --test-threads=1
```

The stock tests stand in for service-asset with a small fake server, so it doesn't need to be running.

## How it works

1. Upon running the application, the code will check that the zip files are older than 24 hours. If so, it should than rename `companyfacts.zip` to `old.companyfacts.zip` and download the new one using the `handler_api_sec.rs`

*Please avoid extracting the zips to the physical drive as this will take up a lot of disk space*

2. After downloading the zips, the handler `companyfacts_handler.rs` should have a function called `process_companyfacts` that opens the `companyfacts.zip` file and `old.companyfacts.zip` and compare each file to see if they have updated or not. If they have, it should update the database with the new information.

3. It should also do the same for `submissions.zip`

## How to Run

### Regular Run

cargo run --release

### Immediate Run

`cargo run --release`
`cargo run --release -- --skip-run-immediately`

### Earnings estimates only

`cargo run --release -- --estimates-only`

Fetches the estimates for the securities already in the database, without the SEC sync, then exits. It needs
`APP__DATABASE__URL` and an FMP or Massive key. Each run counts against the key's request limit.

## Formatting

There's no auto-formatter. `.editorconfig` covers the basics: tabs for indentation, LF line endings, a trailing newline,
no trailing whitespace, and a 120-character line guide for `.rs` files.
