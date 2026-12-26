use std::collections::BTreeMap;

use axum::http::StatusCode;
use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::Serialize;
use sqlx::{ FromRow, MySqlPool };

use crate::handler::api::handler_api_service_asset::{ AssetDetail, HandlerApiServiceAsset };


#[derive(Debug, Clone, FromRow, Serialize)]
pub struct Ticker
{
	pub ticker: String,
	pub exchange: String,
}

#[derive(Debug, Default, Serialize)]
pub struct Address
{
	pub street1: Option<String>,
	pub street2: Option<String>,
	pub city: Option<String>,
	pub state: Option<String>,
	pub zip: Option<String>,
	pub country: Option<String>,
}

/**
* Latest reported value of an SEC fact. Null when the dataset has none.
*/
#[derive(Debug, Serialize)]
pub struct Fact
{
	pub value: Decimal,
	pub period_end: NaiveDate,
	pub accession_number: String,
}

#[derive(Debug, Default, Serialize)]
pub struct LatestFacts
{
	/// CommonStockSharesOutstanding, falling back to dei:EntityCommonStockSharesOutstanding
	pub shares_outstanding: Option<Fact>,
	pub assets: Option<Fact>,
	pub liabilities: Option<Fact>,
}

#[derive(Debug, Serialize)]
pub struct Stock
{
	pub asset_id: i32,
	pub cik: String,

	/// From service-asset
	pub name: String,
	pub sector: String,
	pub industry: String,

	/// Primary ticker (first alphabetically) and its exchange; null if the security has no ticker
	pub symbol: Option<String>,
	pub exchange: Option<String>,
	pub tickers: Vec<Ticker>,

	pub sic: Option<String>,
	pub ein: Option<String>,
	pub entity_type: Option<String>,
	pub ipo_date: Option<NaiveDate>,

	pub ceo: Option<String>,
	pub full_time_employees: Option<i32>,
	pub website: Option<String>,
	pub phone: Option<String>,
	pub description: Option<String>,

	pub business_address: Address,
	pub mailing_address: Address,

	pub latest_facts: LatestFacts,

	/// When the asset row last changed, from service-asset (UTC)
	pub updated_at: String,
}

#[derive(Debug, Serialize)]
pub struct StockSummary
{
	pub asset_id: i32,
	pub cik: String,
	pub name: String,
	pub sector: String,
	pub industry: String,
	pub symbol: String,
	pub exchange: String,
}

/**
* One report date. Estimates come from security_estimated_earnings_and_revenue (third party); actuals come from SEC
* filings. Either side is null when the dataset does not have it.
*/
#[derive(Debug, Default, Serialize, PartialEq)]
pub struct Earnings
{
	pub report_date: NaiveDate,
	pub eps_estimated: Option<Decimal>,
	pub eps_actual: Option<Decimal>,
	pub revenue_estimated: Option<i64>,
	pub revenue_actual: Option<Decimal>,
	/// Negative for a loss
	pub net_income_actual: Option<Decimal>,
	/// Negative when operations used cash
	pub operating_cash_flow_actual: Option<Decimal>,
	pub accession_number: Option<String>,
}

#[derive(Debug, FromRow)]
struct StockRow
{
	asset_id: i32,
	cik: String,
	sic: Option<String>,
	ein: Option<String>,
	entity_type: Option<String>,
	ipo_date: Option<NaiveDate>,
	ceo: Option<String>,
	full_time_employees: Option<i32>,
	website: Option<String>,
	phone: Option<String>,
	description: Option<String>,
	business_street1: Option<String>,
	business_street2: Option<String>,
	business_city: Option<String>,
	business_state: Option<String>,
	business_country: Option<String>,
	business_zip: Option<String>,
	mailing_street1: Option<String>,
	mailing_street2: Option<String>,
	mailing_city: Option<String>,
	mailing_state: Option<String>,
	mailing_country: Option<String>,
	mailing_zip: Option<String>,
}

#[derive(Debug, FromRow)]
struct SummaryRow
{
	asset_id: i32,
	cik: String,
	symbol: String,
	exchange: String,
}

#[derive(Debug, FromRow)]
struct FactRow
{
	val: Decimal,
	end: NaiveDate,
	accession_number: String,
}

#[derive(Debug, FromRow)]
struct EstimateRow
{
	report_date: NaiveDate,
	eps_estimated: Option<Decimal>,
	revenue_estimated: Option<i64>,
}

#[derive(Debug, FromRow)]
struct ActualRow
{
	report_date: NaiveDate,
	accession_number: String,
	actual_eps: Option<Decimal>,
	actual_revenue: Option<Decimal>,
	actual_net_income: Option<Decimal>,
	actual_operating_cash_flow: Option<Decimal>,
}


fn database_error(error: sqlx::Error) -> (StatusCode, String)
{
	(StatusCode::INTERNAL_SERVER_ERROR, format!("Failed to read stock: {}", error))
}

fn service_asset_unavailable(error: Box<dyn std::error::Error>) -> (StatusCode, String)
{
	(StatusCode::SERVICE_UNAVAILABLE, format!("service-asset is unavailable: {}", error))
}

/**
* The CIK without leading zeros (SEC submissions format), or None if it isn't 1 to 12 digits
*/
pub fn normalize_cik(cik: &str) -> Option<String>
{
	let trimmed: &str = cik.trim();

	if trimmed.is_empty() || trimmed.len() > 12 || !trimmed.chars().all(|c| c.is_ascii_digit())
	{
		return None;
	}

	let normalized: &str = trimmed.trim_start_matches('0');

	Some(if normalized.is_empty() { "0".to_string() } else { normalized.to_string() })
}

/**
* A ticker in the SEC format stored in security_exchange_ticker: uppercase, share-class separator "-" ("BRK.B" becomes
* "BRK-B"). Only A-Z, 0-9 and "-" are kept, at most 10 characters.
*/
pub fn normalize_ticker(input: &str) -> String
{
	input.trim().to_uppercase().chars().map(|c| if c == '.' || c == '/' { '-' } else { c }).filter(
		|c| c.is_ascii_alphanumeric() || *c == '-'
	).take(10).collect()
}

async fn latest_fact(db: &MySqlPool, table: &str, cik: &str) -> Result<Option<Fact>, sqlx::Error>
{
	let row: Option<FactRow> = sqlx::query_as::<_, FactRow>(
		&format!(
			r#"
				SELECT t.val, t.end, f.accession_number
				FROM {} t
				JOIN filing f ON f.accession_number = t.filing_accession_number
				WHERE f.security_cik = ?
				ORDER BY t.end DESC, f.accession_number DESC
				LIMIT 1
			"#,
			table
		)
	).bind(
		cik
	).fetch_optional(
		db
	).await?;

	Ok(row.map(|r| Fact { value: r.val, period_end: r.end, accession_number: r.accession_number }))
}

/**
* Full stock profile by CIK, padded or not. Facts the dataset doesn't have are null. None if there's no such security,
* or service-asset has no asset for it.
*/
pub async fn select_by_cik(
	db: &MySqlPool,
	service_asset: &HandlerApiServiceAsset,
	normalized_cik: &str,
) -> Result<Option<Stock>, (StatusCode, String)>
{
	let padded: String = format!("{:0>10}", normalized_cik);

	let row: Option<StockRow> = sqlx::query_as::<_, StockRow>(
		r#"
			SELECT
				s.asset_id, s.cik, sp.sic, sp.ein, sp.entity_type, sp.ipo_date, sp.ceo, sp.full_time_employees, sp.website,
				sp.phone, sp.description,
				sp.business_street1, sp.business_street2, sp.business_city, sp.business_state, sp.business_country,
				sp.business_zip,
				sp.mailing_street1, sp.mailing_street2, sp.mailing_city, sp.mailing_state, sp.mailing_country,
				sp.mailing_zip
			FROM security s
			LEFT JOIN security_profile sp ON sp.security_cik = s.cik
			WHERE s.cik IN (?, ?)
			LIMIT 1
		"#
	).bind(
		normalized_cik
	).bind(
		padded
	).fetch_optional(
		db
	).await.map_err(
		database_error
	)?;

	let row: StockRow = match row
	{
		Some(row) => row,
		None => return Ok(None),
	};

	let asset: AssetDetail = match service_asset.batch(&[row.asset_id]).await.map_err(
		service_asset_unavailable
	)?.pop()
	{
		Some(asset) => asset,
		None => return Ok(None),
	};

	let tickers: Vec<Ticker> = sqlx::query_as::<_, Ticker>(
		"SELECT ticker, exchange FROM security_exchange_ticker WHERE security_cik = ? ORDER BY ticker, exchange"
	).bind(
		&row.cik
	).fetch_all(
		db
	).await.map_err(
		database_error
	)?;

	let shares_outstanding: Option<Fact> = match latest_fact(
		db,
		"filing_common_stock_shares_outstanding",
		&row.cik,
	).await.map_err(
		database_error
	)?
	{
		Some(fact) => Some(fact),
		None => latest_fact(db, "filing_entity_common_stock_shares_outstanding", &row.cik).await.map_err(
			database_error
		)?,
	};

	let latest_facts = LatestFacts
	{
		shares_outstanding,
		assets: latest_fact(db, "filing_assets", &row.cik).await.map_err(database_error)?,
		liabilities: latest_fact(db, "filing_liabilities", &row.cik).await.map_err(database_error)?,
	};

	Ok(
		Some(
			Stock
			{
				asset_id: row.asset_id,
				cik: row.cik,
				name: asset.name,
				sector: asset.sector,
				industry: asset.industry,
				symbol: tickers.first().map(|t| t.ticker.clone()),
				exchange: tickers.first().map(|t| t.exchange.clone()),
				tickers,
				sic: row.sic,
				ein: row.ein,
				entity_type: row.entity_type,
				ipo_date: row.ipo_date,
				ceo: row.ceo,
				full_time_employees: row.full_time_employees,
				website: row.website,
				phone: row.phone,
				description: row.description,
				business_address: Address
				{
					street1: row.business_street1,
					street2: row.business_street2,
					city: row.business_city,
					state: row.business_state,
					zip: row.business_zip,
					country: row.business_country,
				},
				mailing_address: Address
				{
					street1: row.mailing_street1,
					street2: row.mailing_street2,
					city: row.mailing_city,
					state: row.mailing_state,
					zip: row.mailing_zip,
					country: row.mailing_country,
				},
				latest_facts,
				updated_at: asset.updated_at,
			}
		)
	)
}

/**
* The stored CIK of the security that owns the ticker
*/
pub async fn cik_by_ticker(db: &MySqlPool, ticker: &str) -> Result<Option<String>, (StatusCode, String)>
{
	let row: Option<(String,)> = sqlx::query_as(
		"SELECT security_cik FROM security_exchange_ticker WHERE ticker = ? ORDER BY exchange LIMIT 1"
	).bind(
		ticker
	).fetch_optional(
		db
	).await.map_err(
		database_error
	)?;

	Ok(row.map(|r| r.0))
}

/**
* Ticker prefix search: an exact ticker first, then shorter tickers. One row per ticker. A row whose asset service-asset
* doesn't have is left out.
*/
pub async fn search(
	db: &MySqlPool,
	service_asset: &HandlerApiServiceAsset,
	ticker_prefix: &str,
	limit: u32,
) -> Result<Vec<StockSummary>, (StatusCode, String)>
{
	let pattern: String = format!(
		"{}%",
		ticker_prefix.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")
	);

	let rows: Vec<SummaryRow> = sqlx::query_as::<_, SummaryRow>(
		r#"
			SELECT s.asset_id, s.cik, sxt.ticker AS symbol, sxt.exchange
			FROM security_exchange_ticker sxt
			JOIN security s ON s.cik = sxt.security_cik
			WHERE sxt.ticker LIKE ?
			ORDER BY sxt.ticker = ? DESC, CHAR_LENGTH(sxt.ticker), sxt.ticker
			LIMIT ?
		"#
	).bind(
		pattern
	).bind(
		ticker_prefix
	).bind(
		limit
	).fetch_all(
		db
	).await.map_err(
		database_error
	)?;

	let asset_ids: Vec<i32> = rows.iter().map(|row| row.asset_id).collect();

	let assets: Vec<AssetDetail> = match asset_ids.is_empty()
	{
		true => Vec::new(),
		false => service_asset.batch(&asset_ids).await.map_err(service_asset_unavailable)?,
	};

	let summaries: Vec<StockSummary> = rows.into_iter().filter_map(
		|row|
		{
			let asset: &AssetDetail = assets.iter().find(|asset| asset.asset_id == row.asset_id)?;

			Some(
				StockSummary
				{
					asset_id: row.asset_id,
					cik: row.cik,
					name: asset.name.clone(),
					sector: asset.sector.clone(),
					industry: asset.industry.clone(),
					symbol: row.symbol,
					exchange: row.exchange,
				}
			)
		}
	).collect();

	Ok(summaries)
}

/**
* Merge estimates and actuals by report date, newest first. Neither side is dropped when the other is missing.
*/
fn merge(estimates: Vec<EstimateRow>, actuals: Vec<ActualRow>, limit: usize) -> Vec<Earnings>
{
	let mut by_date: BTreeMap<NaiveDate, Earnings> = BTreeMap::new();

	for row in estimates
	{
		let entry = by_date.entry(row.report_date).or_insert_with(
			|| Earnings { report_date: row.report_date, ..Default::default() }
		);

		entry.eps_estimated = row.eps_estimated;
		entry.revenue_estimated = row.revenue_estimated;
	}

	// Actuals arrive newest accession first; amended filings sharing a report date keep the first value
	for row in actuals
	{
		let entry = by_date.entry(row.report_date).or_insert_with(
			|| Earnings { report_date: row.report_date, ..Default::default() }
		);

		if entry.accession_number.is_none()
		{
			entry.accession_number = Some(row.accession_number);
		}

		entry.eps_actual = entry.eps_actual.or(row.actual_eps);
		entry.revenue_actual = entry.revenue_actual.or(row.actual_revenue);
		entry.net_income_actual = entry.net_income_actual.or(row.actual_net_income);
		entry.operating_cash_flow_actual = entry.operating_cash_flow_actual.or(row.actual_operating_cash_flow);
	}

	by_date.into_values().rev().take(limit).collect()
}

pub async fn earnings_by_cik(db: &MySqlPool, cik: &str, limit: u32) -> Result<Vec<Earnings>, (StatusCode, String)>
{
	let estimates: Vec<EstimateRow> = sqlx::query_as::<_, EstimateRow>(
		r#"
			SELECT report_date, eps_estimated, revenue_estimated
			FROM security_estimated_earnings_and_revenue
			WHERE security_cik = ?
			ORDER BY report_date DESC
			LIMIT ?
		"#
	).bind(
		cik
	).bind(
		limit
	).fetch_all(
		db
	).await.map_err(
		database_error
	)?;

	let actuals: Vec<ActualRow> = sqlx::query_as::<_, ActualRow>(
		r#"
			SELECT
				f.report_date,
				f.accession_number,
				eps.earnings_per_share AS actual_eps,
				COALESCE(rev.excluding_assessed_tax, rev.including_assessed_tax) AS actual_revenue,
				ni.net_income AS actual_net_income,
				ocf.operating_cash_flow AS actual_operating_cash_flow
			FROM filing f
			LEFT JOIN filing_earnings_per_share_basic eps ON eps.filing_accession_number = f.accession_number
			LEFT JOIN filing_revenue_from_contract_with_customer rev ON rev.filing_accession_number = f.accession_number
			LEFT JOIN filing_net_income ni ON ni.filing_accession_number = f.accession_number
			LEFT JOIN filing_operating_cash_flow ocf ON ocf.filing_accession_number = f.accession_number
			WHERE f.security_cik = ?
			AND f.report_date IS NOT NULL
			AND (
				eps.earnings_per_share IS NOT NULL
				OR rev.filing_accession_number IS NOT NULL
				OR ni.net_income IS NOT NULL
				OR ocf.operating_cash_flow IS NOT NULL
			)
			ORDER BY f.report_date DESC, f.accession_number DESC
			LIMIT ?
		"#
	).bind(
		cik
	).bind(
		limit
	).fetch_all(
		db
	).await.map_err(
		database_error
	)?;

	Ok(merge(estimates, actuals, limit as usize))
}


#[cfg(test)]
mod tests
{
	use super::*;


	fn date(s: &str) -> NaiveDate
	{
		NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
	}

	fn estimate(report_date: &str, eps: Option<Decimal>, revenue: Option<i64>) -> EstimateRow
	{
		EstimateRow { report_date: date(report_date), eps_estimated: eps, revenue_estimated: revenue }
	}

	fn actual(report_date: &str, accession: &str, eps: Option<Decimal>, revenue: Option<Decimal>) -> ActualRow
	{
		ActualRow
		{
			report_date: date(report_date),
			accession_number: accession.into(),
			actual_eps: eps,
			actual_revenue: revenue,
			actual_net_income: None,
			actual_operating_cash_flow: None,
		}
	}

	#[test]
	fn merges_earnings_without_losing_either_side()
	{
		let estimates = vec![
			estimate("2025-10-30", Some(Decimal::new(177, 2)), None),
			estimate("2025-06-28", Some(Decimal::new(143, 2)), Some(1)),
		];
		let actuals = vec![
			actual("2025-06-28", "b", Some(Decimal::new(157, 2)), None),
			actual("2025-06-28", "a", Some(Decimal::new(1, 0)), Some(Decimal::new(9, 0))),
			actual("2025-03-29", "c", Some(Decimal::new(165, 2)), None),
		];

		let merged: Vec<Earnings> = merge(estimates, actuals, 10);

		assert_eq!(merged.len(), 3);
		assert_eq!(merged[0].report_date, date("2025-10-30"));
		assert_eq!(merged[0].eps_actual, None);
		assert_eq!(merged[1].eps_estimated, Some(Decimal::new(143, 2)));
		assert_eq!(merged[1].eps_actual, Some(Decimal::new(157, 2)));
		assert_eq!(merged[1].revenue_actual, Some(Decimal::new(9, 0)));
		assert_eq!(merged[1].accession_number.as_deref(), Some("b"));
		assert_eq!(merge(vec![], vec![], 4), vec![]);
	}

	#[test]
	fn normalizes_ciks_and_tickers()
	{
		assert_eq!(normalize_cik("0000320193").as_deref(), Some("320193"));
		assert_eq!(normalize_cik(" 320193 ").as_deref(), Some("320193"));
		assert_eq!(normalize_cik("0000").as_deref(), Some("0"));
		assert_eq!(normalize_cik("abc"), None);
		assert_eq!(normalize_cik(""), None);
		assert_eq!(normalize_ticker(" brk.b "), "BRK-B");
		assert_eq!(normalize_ticker("a%_b"), "AB");
	}
}
