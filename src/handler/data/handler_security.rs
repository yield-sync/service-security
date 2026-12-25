use std::sync::Arc;

use crate::database::database_connection::DatabaseConnection;
use crate::database::table_security::TableSecurity;
use crate::handler::data::sic_sector_industry::sector_and_industry_from_sic;
use crate::handler::HandlerApiServiceAsset;

use crate::{ log_debug };


#[derive(Debug)]
pub struct SynchronizeSecurity
{
	pub cik: String,
	pub business_country: String,
	pub business_city: String,
	pub business_state: String,
	pub business_street1: String,
	pub business_zip: String,
	pub description: String,
	pub ein: String,
	pub entity_type: String,
	pub name: String,
	pub phone: String,
	pub sic: String,
	pub website: String,
}


pub struct HandlerSecurity
{
	h_api_service_asset: HandlerApiServiceAsset,
	t_security: TableSecurity,
}


impl HandlerSecurity
{
	/**
	* @visibility: Public
	*/
	pub fn new(db_connection: Arc<DatabaseConnection>, h_api_service_asset: HandlerApiServiceAsset) -> Self
	{
		Self
		{
			h_api_service_asset,
			t_security: TableSecurity::new(db_connection.clone()),
		}
	}


	/**
	* Ensures a security exists. service-asset creates (or updates) its asset row and returns the asset id, then the
	* security row is inserted or updated here.
	* Hash comparison and updates are done by the caller (HandlerSecurityProfile).
	*/
	pub async fn synchronize(
		&self,
		synchronize_security: &SynchronizeSecurity
	) -> Result<(), Box<dyn std::error::Error>>
	{
		log_debug!("Synchronizing security..");

		let (sector, industry) = sector_and_industry_from_sic(&synchronize_security.sic);

		log_debug!("SIC {} -> sector {}, industry {}", synchronize_security.sic, sector, industry);

		let asset_id: i32 = self.h_api_service_asset.put_security(
			&synchronize_security.cik,
			&synchronize_security.name,
			sector,
			industry,
		).await?;

		if let Some(_) = self.t_security.get_by_cik(&synchronize_security.cik).await?
		{
			log_debug!("Security found in database. Updating it now..");

			self.t_security.update_row(
				&synchronize_security.cik,
				&synchronize_security.business_city,
				&synchronize_security.business_country,
				&synchronize_security.business_state,
				&synchronize_security.business_street1,
				&synchronize_security.business_zip,
				&synchronize_security.description,
				&synchronize_security.ein,
				&synchronize_security.entity_type,
				&synchronize_security.phone,
				&synchronize_security.sic,
				&synchronize_security.website,
			).await?;
		}
		else
		{
			log_debug!("Security not found in database. Inserting it now..");

			self.t_security.create_row(
				asset_id,
				&synchronize_security.cik,
				&synchronize_security.business_city,
				&synchronize_security.business_country,
				&synchronize_security.business_state,
				&synchronize_security.business_street1,
				&synchronize_security.business_zip,
				&synchronize_security.description,
				&synchronize_security.ein,
				&synchronize_security.entity_type,
				&synchronize_security.phone,
				&synchronize_security.sic,
				&synchronize_security.website,
			).await?;

			log_debug!("Created security {} (asset {})", synchronize_security.cik, asset_id);
		}

		Ok(())
	}
}


/**
* Needs a scratch yield_sync_v1 database that service-asset has already set up:
*
*	APP__DATABASE__URL=mysql://root:password@127.0.0.1:3306/yield_sync_v1 cargo test -- --ignored --test-threads=1
*/
#[cfg(test)]
mod tests
{
	use super::*;
	use std::sync::Mutex;

	use axum::extract::State;
	use axum::http::HeaderMap;
	use axum::http::StatusCode;
	use axum::routing::post;
	use axum::Json;
	use axum::Router;
	use serde_json::json;
	use serde_json::Value;
	use tokio::net::TcpListener;


	type Requests = Arc<Mutex<Vec<(Option<String>, Value)>>>;

	/**
	* A stand-in for service-asset: records every request (Authorization header and body) and answers with the given
	* status and asset id. Returns its URL and the recorded requests.
	*/
	async fn fake_service_asset(status: StatusCode, asset_id: i32) -> (String, Requests)
	{
		let requests: Requests = Arc::new(Mutex::new(Vec::new()));

		let app = Router::new().route(
			"/asset/security",
			post(
				|
					State((status, asset_id, requests)): State<(StatusCode, i32, Requests)>,
					headers: HeaderMap,
					Json(body): Json<Value>,
				| async move
				{
					let authorization: Option<String> = headers.get("authorization").map(
						|v| v.to_str().unwrap().to_string()
					);

					requests.lock().unwrap().push((authorization, body));

					(status, Json(json!({ "asset_id": asset_id })))
				}
			),
		).with_state(
			(status, asset_id, requests.clone())
		);

		let listener: TcpListener = TcpListener::bind("127.0.0.1:0").await.unwrap();
		let url: String = format!("http://{}", listener.local_addr().unwrap());

		tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

		(url, requests)
	}

	fn test_security(cik: &str, city: &str) -> SynchronizeSecurity
	{
		SynchronizeSecurity {
			cik: cik.to_string(),
			business_country: "US".to_string(),
			business_city: city.to_string(),
			business_state: "TX".to_string(),
			business_street1: "1 Test Way".to_string(),
			business_zip: "73301".to_string(),
			description: "A test company".to_string(),
			ein: "123456789".to_string(),
			entity_type: "operating".to_string(),
			name: "Test Corp".to_string(),
			phone: "555-0100".to_string(),
			sic: "3571".to_string(),
			website: "test.example".to_string(),
		}
	}

	async fn test_db() -> Arc<DatabaseConnection>
	{
		dotenvy::dotenv().ok();

		let db_connection = Arc::new(DatabaseConnection::new().await.unwrap());

		db_connection
	}

	#[tokio::test]
	#[ignore]
	async fn synchronize_creates_then_updates_security_through_service_asset()
	{
		let db_connection = test_db().await;
		let pool = db_connection.pool();

		sqlx::query("DELETE FROM asset WHERE security_cik = '9999995'").execute(pool).await.unwrap();

		// What service-asset would have created for this CIK
		let asset_id: i32 = sqlx::query(
			r#"
				INSERT INTO asset (security_cik, name, type, sector, industry)
				VALUES ('9999995', 'Test Corp', 'security', 'Other', 'Other')
			"#
		).execute(
			pool
		).await.unwrap().last_insert_id() as i32;

		let (url, requests) = fake_service_asset(StatusCode::OK, asset_id).await;

		let handler = HandlerSecurity::new(
			db_connection.clone(),
			HandlerApiServiceAsset::new(url, "test-key".to_string()),
		);

		handler.synchronize(&test_security("9999995", "Austin")).await.unwrap();

		let (linked_asset_id, city): (i32, String) = sqlx::query_as(
			r#"
				SELECT s.asset_id, sp.business_city
				FROM security s
				JOIN security_profile sp ON sp.security_cik = s.cik
				WHERE s.cik = '9999995'
			"#
		).fetch_one(
			pool
		).await.unwrap();

		assert_eq!(linked_asset_id, asset_id, "security points at the asset service-asset returned");
		assert_eq!(city, "Austin");

		handler.synchronize(&test_security("9999995", "Houston")).await.unwrap();

		let (count, city): (i64, String) = sqlx::query_as(
			r#"
				SELECT COUNT(*), MAX(sp.business_city)
				FROM security s
				JOIN security_profile sp ON sp.security_cik = s.cik
				WHERE s.cik = '9999995'
			"#
		).fetch_one(
			pool
		).await.unwrap();

		assert_eq!(count, 1, "second sync updates instead of inserting");
		assert_eq!(city, "Houston");

		let (sector, industry) = sector_and_industry_from_sic("3571");
		let requests = requests.lock().unwrap().clone();

		assert_eq!(requests.len(), 2, "service-asset is asked on every sync");
		assert_eq!(requests[0].0.as_deref(), Some("Bearer test-key"));
		assert_eq!(
			requests[0].1,
			json!({ "cik": "9999995", "name": "Test Corp", "sector": sector, "industry": industry }),
		);

		sqlx::query("DELETE FROM asset WHERE security_cik = '9999995'").execute(pool).await.unwrap();
	}

	#[tokio::test]
	#[ignore]
	async fn service_asset_error_stops_before_writing_the_security()
	{
		let db_connection = test_db().await;
		let pool = db_connection.pool();

		sqlx::query("DELETE FROM security WHERE cik = '9999996'").execute(pool).await.unwrap();

		let (url, _) = fake_service_asset(StatusCode::UNAUTHORIZED, 0).await;

		let handler = HandlerSecurity::new(
			db_connection.clone(),
			HandlerApiServiceAsset::new(url, "wrong".to_string()),
		);

		let result = handler.synchronize(&test_security("9999996", "Austin")).await;

		assert!(result.unwrap_err().to_string().contains("401"), "service-asset's error is passed up");

		let (count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM security WHERE cik = '9999996'").fetch_one(
			pool
		).await.unwrap();

		assert_eq!(count, 0);
	}
}
