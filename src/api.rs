use axum::extract::Path;
use axum::extract::Query;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::http::StatusCode;
use axum::routing::get;
use axum::routing::post;
use axum::Json;
use axum::Router;
use serde::Deserialize;
use serde::Serialize;
use sqlx::MySqlPool;

use crate::handler::api::handler_api_service_asset::HandlerApiServiceAsset;
use crate::stock::{ self, Earnings, Stock, StockSummary };


/// Most CIKs one batch lookup takes (a portfolio holds at most 150 positions)
const MAX_BATCH_CIKS: usize = 500;

/// Report dates of earnings returned with a stock
const EARNINGS_LIMIT: u32 = 8;

#[derive(Clone)]
pub struct ApiState
{
	pub db: MySqlPool,

	/// Other services send this as `Authorization: Bearer <key>`
	pub service_key: String,

	/// Name, sector and industry of a stock come from service-asset
	pub service_asset: HandlerApiServiceAsset,
}

#[derive(Deserialize)]
struct SearchQuery
{
	q: String,
	limit: Option<u32>,
}

/// What server's `/api/stock/:cik` and `/api/stock/symbol/:symbol` return
#[derive(Serialize)]
struct StockResponse
{
	stock: Stock,

	/// Estimates (third party) merged with actuals (SEC filings); either side may be null
	earnings: Vec<Earnings>,
}

#[derive(Deserialize)]
struct SecurityBatchRequest
{
	ciks: Vec<String>,
}

#[derive(Serialize, sqlx::FromRow)]
struct SecurityDetail
{
	cik: String,

	/// The security's main ticker (first by ticker, then exchange); null if it has none
	ticker: Option<String>,
	exchange: Option<String>,
}

fn authorize(state: &ApiState, headers: &HeaderMap) -> Result<(), (StatusCode, String)>
{
	let expected_authorization: String = format!("Bearer {}", state.service_key);

	let authorization: Option<&str> = headers.get("authorization").and_then(|v| v.to_str().ok());

	if authorization != Some(expected_authorization.as_str())
	{
		return Err((StatusCode::UNAUTHORIZED, "Missing or wrong service key".to_string()));
	}

	Ok(())
}

/**
* The main ticker and exchange of every security in `ciks`, so service-portfolio can show a whole portfolio with
* one call. CIKs this service doesn't have are left out. Duplicates come back once.
*
* @dev A security can have several tickers (BRK-A, BRK-B). The main one is the first by ticker then exchange, so each
* security is one row. ROW_NUMBER instead of LATERAL so it also runs on MariaDB. The requested CIKs are compared as
* utf8mb4_bin: JSON_TABLE's column takes the connection's collation, which can differ from the table's and make MySQL
* refuse to compare them.
*/
async fn get_security_batch(
	State(state): State<ApiState>,
	headers: HeaderMap,
	Json(request): Json<SecurityBatchRequest>,
) -> Result<Json<Vec<SecurityDetail>>, (StatusCode, String)>
{
	authorize(&state, &headers)?;

	if request.ciks.len() > MAX_BATCH_CIKS
	{
		return Err((StatusCode::BAD_REQUEST, format!("At most {} ciks per request", MAX_BATCH_CIKS)));
	}

	if request.ciks.is_empty()
	{
		return Ok(Json(Vec::new()));
	}

	let ciks: String = serde_json::to_string(&request.ciks).map_err(
		|e| (StatusCode::INTERNAL_SERVER_ERROR, format!("Failed to encode ciks: {}", e))
	)?;

	let rows: Vec<SecurityDetail> = sqlx::query_as(
		r#"
			SELECT
				s.cik,
				main_ticker.ticker,
				main_ticker.exchange
			FROM security s
			LEFT JOIN (
				SELECT
					sxt.security_cik,
					sxt.ticker,
					sxt.exchange,
					ROW_NUMBER() OVER (PARTITION BY sxt.security_cik ORDER BY sxt.ticker, sxt.exchange) AS rn
				FROM security_exchange_ticker sxt
			) main_ticker ON main_ticker.security_cik = s.cik AND main_ticker.rn = 1
			WHERE s.cik IN (
				SELECT requested.cik COLLATE utf8mb4_bin
				FROM JSON_TABLE(?, '$[*]' COLUMNS (cik VARCHAR(12) PATH '$')) AS requested
			)
			ORDER BY s.cik
		"#
	).bind(
		ciks
	).fetch_all(
		&state.db
	).await.map_err(
		|e| (StatusCode::INTERNAL_SERVER_ERROR, format!("Failed to read securities: {}", e))
	)?;

	Ok(Json(rows))
}

async fn stock_response(state: &ApiState, cik: &str) -> Result<Json<StockResponse>, (StatusCode, String)>
{
	let stock: Stock = stock::select_by_cik(&state.db, &state.service_asset, cik).await?.ok_or_else(
		|| (StatusCode::NOT_FOUND, "Stock not found".to_string())
	)?;

	let earnings: Vec<Earnings> = stock::earnings_by_cik(&state.db, &stock.cik, EARNINGS_LIMIT).await?;

	Ok(Json(StockResponse { stock, earnings }))
}

/**
* GET /security/:cik: the stock's profile, tickers, latest SEC facts and earnings. The CIK matches with or without
* leading zeros.
*/
async fn get_security(
	State(state): State<ApiState>,
	headers: HeaderMap,
	Path(cik): Path<String>,
) -> Result<Json<StockResponse>, (StatusCode, String)>
{
	authorize(&state, &headers)?;

	let cik: String = stock::normalize_cik(&cik).ok_or_else(
		|| (StatusCode::BAD_REQUEST, "cik must be numeric".to_string())
	)?;

	stock_response(&state, &cik).await
}

/**
* GET /security/ticker/:ticker: same as by CIK, for the security that owns the ticker ("brk.b" finds BRK-B)
*/
async fn get_security_by_ticker(
	State(state): State<ApiState>,
	headers: HeaderMap,
	Path(ticker): Path<String>,
) -> Result<Json<StockResponse>, (StatusCode, String)>
{
	authorize(&state, &headers)?;

	let cik: String = stock::cik_by_ticker(&state.db, &stock::normalize_ticker(&ticker)).await?.and_then(
		|cik| stock::normalize_cik(&cik)
	).ok_or_else(
		|| (StatusCode::NOT_FOUND, "Stock not found".to_string())
	)?;

	stock_response(&state, &cik).await
}

/**
* GET /security/search?q=AAP&limit=25: ticker prefix search
*/
async fn search_securities(
	State(state): State<ApiState>,
	headers: HeaderMap,
	Query(query): Query<SearchQuery>,
) -> Result<Json<Vec<StockSummary>>, (StatusCode, String)>
{
	authorize(&state, &headers)?;

	let prefix: String = stock::normalize_ticker(&query.q);

	if prefix.is_empty()
	{
		return Err((StatusCode::BAD_REQUEST, "q must contain a ticker prefix".to_string()));
	}

	let limit: u32 = query.limit.unwrap_or(25).clamp(1, 100);

	Ok(Json(stock::search(&state.db, &state.service_asset, &prefix, limit).await?))
}

pub fn app(state: ApiState) -> Router
{
	Router::new().route("/health", get(|| async { "ok" })).route(
		"/security/batch",
		post(get_security_batch),
	).route(
		"/security/search",
		get(search_securities),
	).route(
		"/security/ticker/:ticker",
		get(get_security_by_ticker),
	).route(
		"/security/:cik",
		get(get_security),
	).with_state(
		state
	)
}


#[cfg(test)]
mod tests
{
	use axum::body::Body;
	use axum::http::Request;
	use sqlx::mysql::MySqlPoolOptions;
	use tower::ServiceExt;

	use super::*;
	use crate::database::database_connection::DatabaseConnection;


	const KEY: &str = "test-key";
	const ASSET_KEY: &str = "asset-test-key";

	async fn post_batch(db: &MySqlPool, authorization: Option<&str>, body: &str) -> (StatusCode, String)
	{
		let mut request = Request::builder().method("POST").uri("/security/batch").header(
			"content-type",
			"application/json",
		);

		if let Some(authorization) = authorization
		{
			request = request.header("authorization", authorization);
		}

		let response = app(state(db, "http://127.0.0.1:1")).oneshot(
			request.body(Body::from(body.to_string())).unwrap()
		).await.unwrap();

		let status: StatusCode = response.status();

		let bytes = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();

		(status, String::from_utf8(bytes.to_vec()).unwrap())
	}

	fn lazy_db() -> MySqlPool
	{
		MySqlPoolOptions::new().connect_lazy("mysql://nobody@127.0.0.1:1/none").unwrap()
	}

	fn state(db: &MySqlPool, service_asset_url: &str) -> ApiState
	{
		ApiState
		{
			db: db.clone(),
			service_key: KEY.to_string(),
			service_asset: HandlerApiServiceAsset::new(service_asset_url.to_string(), ASSET_KEY.to_string()),
		}
	}

	async fn get(state: ApiState, uri: &str, key: Option<&str>) -> (StatusCode, String)
	{
		let mut request = Request::builder().method("GET").uri(uri);

		if let Some(key) = key
		{
			request = request.header("authorization", format!("Bearer {}", key));
		}

		let response = app(state).oneshot(request.body(Body::empty()).unwrap()).await.unwrap();

		let status: StatusCode = response.status();

		let bytes = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();

		(status, String::from_utf8(bytes.to_vec()).unwrap())
	}

	/**
	* Stands in for service-asset's `POST /asset/batch` on the test database, checking the key like it does
	*/
	async fn fake_service_asset(db: MySqlPool) -> String
	{
		let router: Router = Router::new().route(
			"/asset/batch",
			post(
				move |headers: HeaderMap, Json(body): Json<serde_json::Value>| async move
				{
					if headers.get("authorization").and_then(|v| v.to_str().ok()) != Some(&format!("Bearer {}", ASSET_KEY))
					{
						return Err(StatusCode::UNAUTHORIZED);
					}

					let mut assets: Vec<serde_json::Value> = Vec::new();

					for asset_id in body["asset_ids"].as_array().unwrap()
					{
						let row: Option<(i32, String, String, String, String)> = sqlx::query_as(
							r#"
								SELECT id, name, sector, industry, DATE_FORMAT(updated_at, '%Y-%m-%dT%H:%i:%sZ')
								FROM asset
								WHERE id = ?
							"#
						).bind(
							asset_id.as_i64()
						).fetch_optional(
							&db
						).await.unwrap();

						if let Some((asset_id, name, sector, industry, updated_at)) = row
						{
							assets.push(
								serde_json::json!({
									"asset_id": asset_id,
									"name": name,
									"sector": sector,
									"industry": industry,
									"updated_at": updated_at,
								})
							);
						}
					}

					Ok(Json(serde_json::Value::Array(assets)))
				}
			),
		);

		let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();

		let url: String = format!("http://{}", listener.local_addr().unwrap());

		tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });

		url
	}

	/**
	* Two stocks like the ones server's smoke test uses: 9999961 with a profile, two filings and estimates, and
	* 9999962 with two tickers and nothing else. Their asset rows stand in for what service-asset stores.
	*/
	async fn seed_stocks(db: &MySqlPool)
	{
		sqlx::query("DELETE FROM asset WHERE security_cik IN ('9999961', '9999962')").execute(db).await.unwrap();
		sqlx::query("DELETE FROM security_estimated_earnings_and_revenue WHERE security_cik = '9999961'").execute(
			db
		).await.unwrap();

		for (cik, name) in [("9999961", "Fruit Computer Inc."), ("9999962", "Two Class Holdings")]
		{
			let asset_id: u64 = sqlx::query(
				"INSERT INTO asset (security_cik, name, type, sector, industry) VALUES (?, ?, 'security', 'Technology', 'Other')"
			).bind(
				cik
			).bind(
				name
			).execute(
				db
			).await.unwrap().last_insert_id();

			sqlx::query("INSERT INTO security (asset_id, cik) VALUES (?, ?)").bind(asset_id).bind(
				cik
			).execute(
				db
			).await.unwrap();
		}

		sqlx::query(
			r#"
				INSERT INTO security_profile (security_cik, sic, entity_type, business_city, website)
				VALUES ('9999961', '3571', 'operating', 'Cupertino', 'fruit.example')
			"#
		).execute(
			db
		).await.unwrap();

		sqlx::query(
			r#"
				INSERT INTO security_exchange_ticker (security_cik, exchange, ticker)
				VALUES ('9999961', 'Nasdaq', 'ZZFC'), ('9999962', 'NYSE', 'ZZTC-B'), ('9999962', 'NYSE', 'ZZTC-A')
			"#
		).execute(
			db
		).await.unwrap();

		sqlx::query(
			r#"
				INSERT INTO filing (security_cik, accession_number, form, filing_date, report_date, acceptance) VALUES
				('9999961', '9999961-25-000001', '10-Q', '2025-05-02', '2025-03-29', '2025-05-02 16:00:00'),
				('9999961', '9999961-25-000002', '10-Q', '2025-08-01', '2025-06-28', '2025-08-01 16:00:00')
			"#
		).execute(
			db
		).await.unwrap();

		// The first filing has only net income (a loss), so it must still be listed
		sqlx::query("INSERT INTO filing_net_income VALUES ('9999961-25-000001', -5000)").execute(db).await.unwrap();

		sqlx::query("INSERT INTO filing_operating_cash_flow VALUES ('9999961-25-000002', -700)").execute(db).await.unwrap();

		sqlx::query("INSERT INTO filing_earnings_per_share_basic VALUES ('9999961-25-000002', 1.57)").execute(
			db
		).await.unwrap();

		sqlx::query(
			r#"
				INSERT INTO security_estimated_earnings_and_revenue VALUES
				('9999961', '2025-06-28', 1.43, 89000000000),
				('9999961', '2025-10-30', 1.77, 102000000000)
			"#
		).execute(
			db
		).await.unwrap();
	}

	async fn test_db() -> MySqlPool
	{
		dotenvy::dotenv().ok();

		let db_connection: DatabaseConnection = DatabaseConnection::new().await.unwrap();

		db_connection.pool().clone()
	}

	#[tokio::test]
	async fn stock_routes_need_the_service_key_and_check_input()
	{
		for uri in ["/security/320193", "/security/ticker/AAPL", "/security/search?q=AA"]
		{
			assert_eq!(get(state(&lazy_db(), "http://127.0.0.1:1"), uri, None).await.0, StatusCode::UNAUTHORIZED);
			assert_eq!(
				get(state(&lazy_db(), "http://127.0.0.1:1"), uri, Some("wrong")).await.0,
				StatusCode::UNAUTHORIZED,
			);
		}

		let (status, _) = get(state(&lazy_db(), "http://127.0.0.1:1"), "/security/abc", Some(KEY)).await;

		assert_eq!(status, StatusCode::BAD_REQUEST, "a CIK must be numeric");

		let (status, _) = get(state(&lazy_db(), "http://127.0.0.1:1"), "/security/search?q=%25", Some(KEY)).await;

		assert_eq!(status, StatusCode::BAD_REQUEST, "a search needs a ticker prefix");
	}

	#[tokio::test]
	#[ignore]
	async fn stock_by_cik_has_its_profile_tickers_and_earnings_and_its_name_from_service_asset()
	{
		let db: MySqlPool = test_db().await;

		seed_stocks(&db).await;

		let state: ApiState = state(&db, &fake_service_asset(db.clone()).await);

		let (status, body) = get(state.clone(), "/security/0009999961", Some(KEY)).await;

		assert_eq!(status, StatusCode::OK, "{}", body);

		let response: serde_json::Value = serde_json::from_str(&body).unwrap();
		let stock: &serde_json::Value = &response["stock"];

		assert_eq!(stock["cik"], "9999961", "a padded CIK finds the unpadded one");
		assert_eq!(stock["name"], "Fruit Computer Inc.");
		assert_eq!(stock["sector"], "Technology");
		assert_eq!(stock["symbol"], "ZZFC");
		assert_eq!(stock["exchange"], "Nasdaq");
		assert_eq!(stock["sic"], "3571");
		assert_eq!(stock["business_address"]["city"], "Cupertino");
		assert!(stock["updated_at"].as_str().unwrap().ends_with('Z'));

		let earnings: &Vec<serde_json::Value> = response["earnings"].as_array().unwrap();

		assert_eq!(
			earnings.iter().map(|e| e["report_date"].as_str().unwrap()).collect::<Vec<&str>>(),
			["2025-10-30", "2025-06-28", "2025-03-29"],
			"estimates merged with filings, newest first",
		);
		assert_eq!(earnings[1]["eps_estimated"], 1.43);
		assert_eq!(earnings[1]["eps_actual"], 1.57);
		assert_eq!(earnings[1]["operating_cash_flow_actual"], -700.0);
		assert_eq!(earnings[1]["accession_number"], "9999961-25-000002");
		assert_eq!(earnings[2]["net_income_actual"], -5000.0, "a quarter with only net income is listed");

		let (status, body) = get(state.clone(), "/security/ticker/zztc.b", Some(KEY)).await;

		assert_eq!(status, StatusCode::OK, "{}", body);

		let response: serde_json::Value = serde_json::from_str(&body).unwrap();

		assert_eq!(response["stock"]["cik"], "9999962", "a ticker in dot form finds its security");
		assert_eq!(
			response["stock"]["tickers"],
			serde_json::json!([{ "ticker": "ZZTC-A", "exchange": "NYSE" }, { "ticker": "ZZTC-B", "exchange": "NYSE" }]),
		);
		assert_eq!(response["stock"]["symbol"], "ZZTC-A", "the main ticker is the first alphabetically");
		assert_eq!(response["earnings"], serde_json::json!([]));
		assert!(response["stock"]["sic"].is_null(), "a stock without a profile still loads");

		assert_eq!(get(state.clone(), "/security/9999964", Some(KEY)).await.0, StatusCode::NOT_FOUND);
		assert_eq!(get(state, "/security/ticker/ZZNOPE", Some(KEY)).await.0, StatusCode::NOT_FOUND);
	}

	#[tokio::test]
	#[ignore]
	async fn search_puts_an_exact_ticker_first_and_names_come_from_service_asset()
	{
		let db: MySqlPool = test_db().await;

		seed_stocks(&db).await;

		let state: ApiState = state(&db, &fake_service_asset(db.clone()).await);

		let (status, body) = get(state, "/security/search?q=zz", Some(KEY)).await;

		assert_eq!(status, StatusCode::OK, "{}", body);

		let rows: Vec<serde_json::Value> = serde_json::from_str(&body).unwrap();

		assert_eq!(
			rows.iter().map(|row| row["symbol"].as_str().unwrap()).collect::<Vec<&str>>(),
			["ZZFC", "ZZTC-A", "ZZTC-B"],
			"shorter tickers first, one row per ticker",
		);
		assert_eq!(rows[0]["name"], "Fruit Computer Inc.");
		assert_eq!(rows[1]["cik"], "9999962");
	}

	/**
	* service-asset owns `asset`, `sector` and `industry`, so this service's own SQL (tests aside) must never touch them
	*/
	#[test]
	fn sql_never_touches_service_asset_tables()
	{
		let mut directories: Vec<std::path::PathBuf> = vec![
			std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/src")),
		];
		let mut source: String = String::new();

		while let Some(directory) = directories.pop()
		{
			for entry in std::fs::read_dir(&directory).unwrap()
			{
				let path: std::path::PathBuf = entry.unwrap().path();

				if path.is_dir()
				{
					directories.push(path);
				}
				else if path.extension().is_some_and(|extension| extension == "rs")
				{
					let file: String = std::fs::read_to_string(&path).unwrap();

					source.push_str(file.split("#[cfg(test)]").next().unwrap());
				}
			}
		}

		let words: Vec<&str> = source.split_whitespace().collect();

		for triple in words.windows(3)
		{
			if ["FROM", "JOIN", "INTO", "UPDATE"].contains(&triple[1]) && triple[0] != "KEY" && triple[0] != "ON"
			{
				let table: String = triple[2].trim_start_matches('`').chars().take_while(
					|c| c.is_ascii_alphanumeric() || *c == '_'
				).collect();

				assert!(
					!["asset", "sector", "industry"].contains(&table.as_str()),
					"this service's SQL touches `{}`, which belongs to service-asset",
					table,
				);
			}
		}
	}

	#[tokio::test]
	async fn batch_needs_the_service_key()
	{
		let body: &str = r#"{"ciks":["320193"]}"#;

		assert_eq!(post_batch(&lazy_db(), None, body).await.0, StatusCode::UNAUTHORIZED);
		assert_eq!(post_batch(&lazy_db(), Some("Bearer wrong"), body).await.0, StatusCode::UNAUTHORIZED);
	}

	#[tokio::test]
	async fn batch_rejects_too_many_ciks_and_answers_empty_without_the_database()
	{
		let authorization: String = format!("Bearer {}", KEY);

		let too_many: String = format!(
			"{{\"ciks\":{}}}",
			serde_json::to_string(&(1..=501).map(|i| i.to_string()).collect::<Vec<String>>()).unwrap(),
		);

		assert_eq!(post_batch(&lazy_db(), Some(&authorization), &too_many).await.0, StatusCode::BAD_REQUEST);

		let (status, body) = post_batch(&lazy_db(), Some(&authorization), r#"{"ciks":[]}"#).await;

		assert_eq!(status, StatusCode::OK);
		assert_eq!(body, "[]");
	}

	/**
	* Needs APP__DATABASE__URL pointing at a scratch database that service-asset has already set up
	*/
	#[tokio::test]
	#[ignore]
	async fn batch_returns_main_ticker_for_known_ciks_only()
	{
		dotenvy::dotenv().ok();

		let db_connection: DatabaseConnection = DatabaseConnection::new().await.unwrap();

		let db: &MySqlPool = db_connection.pool();

		sqlx::query("DELETE FROM asset WHERE security_cik IN ('9999981', '9999982')").execute(db).await.unwrap();

		for (cik, name) in [("9999981", "Batch Two Tickers Corp"), ("9999982", "Batch No Ticker Corp")]
		{
			let asset_id: u64 = sqlx::query(
				r#"
					INSERT INTO asset (security_cik, name, type, sector, industry)
					VALUES (?, ?, 'security', 'Other', 'Other')
				"#
			).bind(
				cik
			).bind(
				name
			).execute(
				db
			).await.unwrap().last_insert_id();

			sqlx::query("INSERT INTO security (asset_id, cik) VALUES (?, ?)").bind(
				asset_id
			).bind(
				cik
			).execute(
				db
			).await.unwrap();
		}

		sqlx::query(
			r#"
				INSERT INTO security_exchange_ticker (security_cik, exchange, ticker)
				VALUES ('9999981', 'NYSE', 'ZZZB'), ('9999981', 'NYSE', 'ZZZA')
			"#
		).execute(
			db
		).await.unwrap();

		let (status, body) = post_batch(
			db,
			Some(&format!("Bearer {}", KEY)),
			r#"{"ciks":["9999982", "9999981", "9999981", "9999983"]}"#,
		).await;

		assert_eq!(status, StatusCode::OK, "{}", body);

		let rows: serde_json::Value = serde_json::from_str(&body).unwrap();

		assert_eq!(
			rows,
			serde_json::json!([
				{ "cik": "9999981", "ticker": "ZZZA", "exchange": "NYSE" },
				{ "cik": "9999982", "ticker": null, "exchange": null },
			]),
			"one row per security with its first ticker, a duplicate CIK once, an unknown CIK left out",
		);

		sqlx::query("DELETE FROM asset WHERE security_cik IN ('9999981', '9999982')").execute(db).await.unwrap();
	}
}
