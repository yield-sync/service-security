use std::collections::{ BTreeMap, HashMap, HashSet };
use std::sync::Arc;
use std::time::Duration;

use chrono::{ Days, Local, NaiveDate };
use reqwest::{ Client, StatusCode };
use rust_decimal::Decimal;
use serde::Deserialize;

use crate::database::database_connection::DatabaseConnection;
use crate::{ log_error, log_info, log_warn };


const MASSIVE_URL: &str = "https://api.massive.com";
const FMP_URL: &str = "https://financialmodelingprep.com";
const DAYS_BACK: u64 = 730;
const DAYS_AHEAD: u64 = 120;

/// FMP returns at most 4000 rows per request, so the range is pulled in short windows
const FMP_WINDOW_DAYS: u64 = 5;

/// A report is announced this long after its period ends at most. The previous period ended further back than this.
const MAX_DAYS_TO_ANNOUNCE: i64 = 90;


#[derive(Deserialize)]
struct MassivePage
{
	#[serde(default)]
	results: Vec<Estimate>,
	next_url: Option<String>,
}

/// One announcement, from either provider
#[derive(Deserialize)]
struct Estimate
{
	#[serde(alias = "ticker")]
	symbol: String,
	date: NaiveDate,
	#[serde(alias = "estimated_eps", rename = "epsEstimated")]
	eps: Option<f64>,
	#[serde(alias = "estimated_revenue", rename = "revenueEstimated")]
	revenue: Option<f64>,
}

/**
* Fills security_estimated_earnings_and_revenue from Massive, or from FMP if Massive has no key or doesn't work.
*/
pub struct HandlerSecurityEstimatedEarnings
{
	db_connection: Arc<DatabaseConnection>,
	massive_key: Option<String>,
	fmp_key: Option<String>,
	massive_url: String,
	fmp_url: String,
}


impl HandlerSecurityEstimatedEarnings
{
	pub fn new(db_connection: Arc<DatabaseConnection>, massive_key: Option<String>, fmp_key: Option<String>) -> Self
	{
		Self
		{
			db_connection,
			massive_key: massive_key.map(|key| key.trim().to_string()).filter(|key| !key.is_empty()),
			fmp_key: fmp_key.map(|key| key.trim().to_string()).filter(|key| !key.is_empty()),
			massive_url: MASSIVE_URL.to_string(),
			fmp_url: FMP_URL.to_string(),
		}
	}

	pub async fn synchronize(&self) -> Result<(), Box<dyn std::error::Error>>
	{
		if self.massive_key.is_none() && self.fmp_key.is_none()
		{
			log_info!("No Massive or FMP API key, skipping earnings estimates");

			return Ok(());
		}

		let today: NaiveDate = Local::now().date_naive();
		let from: NaiveDate = today - Days::new(DAYS_BACK);
		let to: NaiveDate = today + Days::new(DAYS_AHEAD);
		let client: Client = Client::builder().timeout(Duration::from_secs(60)).build()?;
		let mut estimates: Vec<Estimate> = Vec::new();
		let mut complete: bool = true;

		if let Some(key) = &self.massive_key
		{
			let mut next_url: Option<String> = Some(
				format!(
					"{}/benzinga/v1/earnings?date.gte={}&date.lte={}&sort=date.asc&limit=50000",
					self.massive_url, from, to,
				)
			);

			while let Some(url) = next_url
			{
				// The key is only ever sent to Massive
				if !url.starts_with(&format!("{}/", self.massive_url))
				{
					log_error!("Massive sent a next_url on another host");
					estimates.clear();
					break;
				}

				let page: Result<MassivePage, reqwest::Error> = async
				{
					client.get(&url).bearer_auth(key).send().await?.error_for_status()?.json().await
				}.await;

				match page
				{
					Ok(page) =>
					{
						estimates.extend(page.results);
						next_url = page.next_url;
					}
					Err(e) =>
					{
						log_error!("Massive earnings request failed: {}", e.without_url());
						estimates.clear();
						break;
					}
				}
			}
		}

		if estimates.is_empty()
		{
			let key: &String = match &self.fmp_key
			{
				Some(key) => key,
				None =>
				{
					log_warn!("No earnings estimates from Massive and no FMP API key, skipping");

					return Ok(());
				}
			};

			log_info!("Getting earnings estimates from FMP");

			// Newest first, so a plan with limited history gets everything it can before the first refusal
			let mut window_to: NaiveDate = to;

			while window_to >= from
			{
				let window_from: NaiveDate = from.max(window_to - Days::new(FMP_WINDOW_DAYS - 1));

				let response: Result<Vec<Estimate>, reqwest::Error> = async
				{
					client.get(format!("{}/stable/earnings-calendar", self.fmp_url)).query(
						&[("from", window_from.to_string()), ("to", window_to.to_string()), ("apikey", key.clone())]
					).send().await?.error_for_status()?.json().await
				}.await;

				match response
				{
					Ok(rows) =>
					{
						if rows.len() >= 4000
						{
							log_warn!("FMP cut off the estimates between {} and {}", window_from, window_to);
						}

						estimates.extend(rows);
					}
					Err(e) =>
					{
						let status: Option<StatusCode> = e.status();

						complete = false;

						// without_url: the URL holds the API key
						log_error!("FMP request for {} to {} failed: {}", window_from, window_to, e.without_url());

						// A bad key, a used up limit or history older than the plan allows fails every later request too
						let too_old: bool = status == Some(StatusCode::PAYMENT_REQUIRED) && window_to < today;

						if too_old || matches!(
							status,
							Some(StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS)
						)
						{
							break;
						}
					}
				}

				window_to = window_from - Days::new(1);
			}
		}

		let tickers: Vec<(String, String)> = sqlx::query_as(
			"SELECT ticker, security_cik FROM security_exchange_ticker"
		).fetch_all(
			self.db_connection.pool()
		).await?;

		let ciks: HashMap<String, String> = tickers.into_iter().collect();

		let filings: Vec<(String, NaiveDate)> = sqlx::query_as(
			r#"
				SELECT security_cik, report_date
				FROM filing
				WHERE form IN ('10-Q', '10-K', '20-F', '40-F') AND report_date >= ?
			"#
		).bind(
			from - Days::new(MAX_DAYS_TO_ANNOUNCE as u64)
		).fetch_all(
			self.db_connection.pool()
		).await?;

		let mut period_ends: HashMap<String, Vec<NaiveDate>> = HashMap::new();

		for (cik, report_date) in filings
		{
			period_ends.entry(cik).or_default().push(report_date);
		}

		// Share classes report on the same date: the first ticker alphabetically is written last, so it wins
		estimates.sort_by(|a, b| b.symbol.cmp(&a.symbol));

		let mut rows: BTreeMap<(String, NaiveDate), (Option<Decimal>, Option<i64>)> = BTreeMap::new();

		for estimate in estimates
		{
			if estimate.eps.is_none() && estimate.revenue.is_none()
			{
				continue;
			}

			// Providers write BRK.B where SEC writes BRK-B
			let cik: &String = match ciks.get(&estimate.symbol.to_uppercase().replace('.', "-"))
			{
				Some(cik) => cik,
				None => continue,
			};

			// Actuals are merged by period end date, so use it once the filing is in
			let report_date: NaiveDate = period_ends.get(cik).and_then(
				|dates| dates.iter().filter(
					|end| **end < estimate.date && (estimate.date - **end).num_days() <= MAX_DAYS_TO_ANNOUNCE
				).max()
			).copied().unwrap_or(estimate.date);

			let eps: Option<Decimal> = estimate.eps.and_then(Decimal::from_f64_retain).map(
				|eps| eps.round_dp(6)
			).filter(
				|eps| eps.abs() < Decimal::from(1_000_000)
			);

			rows.insert((cik.clone(), report_date), (eps, estimate.revenue.map(|revenue| revenue.round() as i64)));
		}

		let mut transaction = self.db_connection.pool().begin().await?;
		// After a failed request the old rows may be all there is for those dates, so nothing is deleted
		let securities: HashSet<&String> = rows.keys().filter(|_| complete).map(|(cik, _)| cik).collect();

		// Replace the range, so announcements that moved or now match a filing don't leave old rows behind
		for cik in securities
		{
			sqlx::query(
				"DELETE FROM security_estimated_earnings_and_revenue WHERE security_cik = ? AND report_date >= ?"
			).bind(
				cik
			).bind(
				from
			).execute(
				&mut *transaction
			).await?;
		}

		for ((cik, report_date), (eps, revenue)) in &rows
		{
			sqlx::query(
				r#"
					INSERT INTO security_estimated_earnings_and_revenue
					(security_cik, report_date, eps_estimated, revenue_estimated)
					VALUES (?, ?, ?, ?)
					ON DUPLICATE KEY UPDATE
					eps_estimated = VALUES(eps_estimated), revenue_estimated = VALUES(revenue_estimated)
				"#
			).bind(
				cik
			).bind(
				report_date
			).bind(
				eps
			).bind(
				revenue
			).execute(
				&mut *transaction
			).await?;
		}

		transaction.commit().await?;

		log_info!("Saved {} earnings estimates", rows.len());

		Ok(())
	}
}


#[cfg(test)]
mod tests
{
	use std::sync::atomic::{ AtomicUsize, Ordering };

	use axum::extract::Query;
	use axum::http::{ HeaderMap, StatusCode };
	use axum::routing::get;
	use axum::{ Json, Router };
	use serde_json::json;
	use tokio::net::TcpListener;

	use super::*;


	const CIK: &str = "9999971";

	/**
	* Stands in for both providers. Counts every request.
	*/
	async fn fake_providers(massive_works: bool, date: NaiveDate) -> (String, Arc<AtomicUsize>)
	{
		let listener: TcpListener = TcpListener::bind("127.0.0.1:0").await.unwrap();
		let url: String = format!("http://{}", listener.local_addr().unwrap());
		let requests: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
		let massive_requests: Arc<AtomicUsize> = requests.clone();
		let fmp_requests: Arc<AtomicUsize> = requests.clone();
		let next_url: String = format!("{}/benzinga/v1/earnings?cursor=2", url);

		let router: Router = Router::new().route(
			"/benzinga/v1/earnings",
			get(
				move |headers: HeaderMap, Query(query): Query<HashMap<String, String>>| async move
				{
					massive_requests.fetch_add(1, Ordering::SeqCst);

					if !massive_works || headers.get("authorization").unwrap() != "Bearer massive-key"
					{
						return Err(StatusCode::FORBIDDEN);
					}

					if query.contains_key("cursor")
					{
						return Ok(
							Json(
								json!({ "results": [
									{ "ticker": "QQEE.B", "date": date, "estimated_eps": 9.99 },
									{
										"ticker": "QQEE.A", "date": date, "estimated_eps": 1.25, "estimated_revenue": 5000.0,
									},
								] })
							)
						);
					}

					Ok(Json(json!({ "results": [], "next_url": next_url })))
				}
			),
		).route(
			"/stable/earnings-calendar",
			get(
				move |Query(query): Query<HashMap<String, String>>| async move
				{
					fmp_requests.fetch_add(1, Ordering::SeqCst);

					let from: NaiveDate = query["from"].parse().unwrap();
					let to: NaiveDate = query["to"].parse().unwrap();

					match from <= date && date <= to && query["apikey"] == "fmp-key"
					{
						true => Json(
							json!([{ "symbol": "QQEE-A", "date": date, "epsEstimated": 2.5, "revenueEstimated": null }])
						),
						false => Json(json!([])),
					}
				}
			),
		);

		tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });

		(url, requests)
	}

	/**
	* A security with two share classes and a 10-Q for the period that ended 30 days before the announcement
	*/
	async fn seed(period_end: NaiveDate) -> Arc<DatabaseConnection>
	{
		dotenvy::dotenv().ok();

		let db_connection: Arc<DatabaseConnection> = Arc::new(DatabaseConnection::new().await.unwrap());

		let db = db_connection.pool();

		sqlx::query("DELETE FROM asset WHERE security_cik = ?").bind(CIK).execute(db).await.unwrap();

		let asset_id: u64 = sqlx::query(
			r#"
				INSERT INTO asset (security_cik, name, type, sector, industry)
				VALUES (?, 'E', 'security', 'Technology', 'Other')
			"#
		).bind(
			CIK
		).execute(
			db
		).await.unwrap().last_insert_id();

		sqlx::query("INSERT INTO security (asset_id, cik) VALUES (?, ?)").bind(asset_id).bind(CIK).execute(
			db
		).await.unwrap();

		sqlx::query(
			r#"
				INSERT INTO security_exchange_ticker (security_cik, exchange, ticker)
				VALUES (?, 'NYSE', 'QQEE-A'), (?, 'NYSE', 'QQEE-B')
			"#
		).bind(
			CIK
		).bind(
			CIK
		).execute(
			db
		).await.unwrap();

		sqlx::query(
			r#"
				INSERT INTO filing (security_cik, accession_number, form, filing_date, report_date, acceptance)
				VALUES (?, '9999971-25-000001', '10-Q', ?, ?, NOW())
			"#
		).bind(
			CIK
		).bind(
			period_end
		).bind(
			period_end
		).execute(
			db
		).await.unwrap();

		db_connection
	}

	async fn saved(db_connection: &DatabaseConnection) -> Vec<(NaiveDate, Option<Decimal>, Option<i64>)>
	{
		sqlx::query_as(
			r#"
				SELECT report_date, eps_estimated, revenue_estimated
				FROM security_estimated_earnings_and_revenue
				WHERE security_cik = ?
			"#
		).bind(
			CIK
		).fetch_all(
			db_connection.pool()
		).await.unwrap()
	}

	#[tokio::test]
	#[ignore]
	async fn massive_is_used_first_and_fmp_is_the_backup()
	{
		let date: NaiveDate = Local::now().date_naive() - Days::new(10);
		let period_end: NaiveDate = date - Days::new(30);
		let db_connection: Arc<DatabaseConnection> = seed(period_end).await;
		let massive_key: Option<String> = Some("massive-key".to_string());
		let fmp_key: Option<String> = Some("fmp-key".to_string());
		let massive_row = (period_end, Some(Decimal::new(1_250_000, 6)), Some(5000));
		let fmp_row = (period_end, Some(Decimal::new(2_500_000, 6)), None);

		// (Massive key, Massive works, expected row)
		for (key, massive_works, expected) in [
			(massive_key.clone(), true, massive_row),
			(massive_key.clone(), false, fmp_row),
			(None, true, fmp_row),
		]
		{
			let (url, _) = fake_providers(massive_works, date).await;

			let mut handler: HandlerSecurityEstimatedEarnings = HandlerSecurityEstimatedEarnings::new(
				db_connection.clone(),
				key,
				fmp_key.clone(),
			);

			handler.massive_url = url.clone();
			handler.fmp_url = url;

			handler.synchronize().await.unwrap();

			assert_eq!(saved(&db_connection).await, vec![expected]);
		}
	}

	#[tokio::test]
	#[ignore]
	async fn a_failed_fmp_request_keeps_the_rest_and_the_old_rows()
	{
		let date: NaiveDate = Local::now().date_naive() - Days::new(10);
		let period_end: NaiveDate = date - Days::new(30);
		let old_date: NaiveDate = date - Days::new(200);

		// (status of the failing requests, expected requests, whether the new estimate is saved)
		for (status, expected_requests, saved_new) in [
			(StatusCode::PAYMENT_REQUIRED, 28, true),
			(StatusCode::INTERNAL_SERVER_ERROR, 171, true),
			(StatusCode::UNAUTHORIZED, 28, true),
			(StatusCode::TOO_MANY_REQUESTS, 28, true),
		]
		{
			let db_connection: Arc<DatabaseConnection> = seed(period_end).await;

			sqlx::query(
				r#"
					INSERT INTO security_estimated_earnings_and_revenue (security_cik, report_date, eps_estimated)
					VALUES (?, ?, 7)
				"#
			).bind(
				CIK
			).bind(
				old_date
			).execute(
				db_connection.pool()
			).await.unwrap();

			let listener: TcpListener = TcpListener::bind("127.0.0.1:0").await.unwrap();
			let url: String = format!("http://{}", listener.local_addr().unwrap());
			let requests: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
			let counter: Arc<AtomicUsize> = requests.clone();

			// Every range that ends before the announcement fails
			let router: Router = Router::new().route(
				"/stable/earnings-calendar",
				get(
					move |Query(query): Query<HashMap<String, String>>| async move
					{
						counter.fetch_add(1, Ordering::SeqCst);

						let from: NaiveDate = query["from"].parse().unwrap();
						let to: NaiveDate = query["to"].parse().unwrap();

						if to < date
						{
							return Err(status);
						}

						match from <= date
						{
							true => Ok(Json(json!([{ "symbol": "QQEE-A", "date": date, "epsEstimated": 2.5 }]))),
							false => Ok(Json(json!([]))),
						}
					}
				),
			);

			tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });

			let mut handler: HandlerSecurityEstimatedEarnings = HandlerSecurityEstimatedEarnings::new(
				db_connection.clone(),
				None,
				Some("fmp-key".to_string()),
			);

			handler.fmp_url = url;

			handler.synchronize().await.unwrap();

			let mut expected = vec![(old_date, Some(Decimal::new(7_000_000, 6)), None)];

			if saved_new
			{
				expected.push((period_end, Some(Decimal::new(2_500_000, 6)), None));
			}

			let mut rows = saved(&db_connection).await;

			rows.sort();

			assert_eq!(requests.load(Ordering::SeqCst), expected_requests, "{}", status);
			assert_eq!(rows, expected, "{}", status);
		}
	}

	#[tokio::test]
	#[ignore]
	async fn without_keys_nothing_is_requested_or_saved()
	{
		let date: NaiveDate = Local::now().date_naive() - Days::new(10);
		let db_connection: Arc<DatabaseConnection> = seed(date - Days::new(30)).await;
		let (url, requests) = fake_providers(true, date).await;

		let mut handler: HandlerSecurityEstimatedEarnings = HandlerSecurityEstimatedEarnings::new(
			db_connection.clone(),
			None,
			Some("  ".to_string()),
		);

		handler.massive_url = url.clone();
		handler.fmp_url = url;

		handler.synchronize().await.unwrap();

		assert_eq!(requests.load(Ordering::SeqCst), 0);
		assert!(saved(&db_connection).await.is_empty());
	}
}
