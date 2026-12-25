use std::sync::Arc;
use sqlx::FromRow;
use super::database_connection::DatabaseConnection;


#[derive(Debug, FromRow)]
pub struct SecurityRow
{
}

pub struct TableSecurity
{
	db_connection: Arc<DatabaseConnection>,
}


impl TableSecurity
{
	pub fn new(db_connection: Arc<DatabaseConnection>) -> Self
	{
		Self { db_connection }
	}

	pub async fn get_by_cik(&self, cik: &str) -> Result<Option<SecurityRow>, Box<dyn std::error::Error>>
	{
		let row = sqlx::query_as::<_, SecurityRow>("SELECT cik FROM security WHERE cik = ?").bind(cik).fetch_optional(
			&*self.db_connection.pool()
		).await?;

		Ok(row)
	}

	/**
	* Inserts the security row for an asset that service-asset has already created, and its SEC profile, in one
	* transaction: a failure leaves neither behind.
	*/
	pub async fn create_row(
		&self,
		asset_id: i32,
		cik: &str,
		business_city: &str,
		business_country: &str,
		business_state: &str,
		business_street1: &str,
		business_zip: &str,
		description: &str,
		ein: &str,
		entity_type: &str,
		phone: &str,
		sic: &str,
		website: &str,
	) -> Result<(), Box<dyn std::error::Error>>
	{
		let mut transaction = self.db_connection.pool().begin().await?;

		sqlx::query("INSERT INTO security (asset_id, cik) VALUES (?, ?)").bind(asset_id).bind(cik).execute(
			&mut *transaction
		).await?;

		sqlx::query(
			r#"
				INSERT INTO security_profile (
					security_cik,
					business_city,
					business_country,
					business_state,
					business_street1,
					business_zip,
					description,
					ein,
					entity_type,
					phone,
					sic,
					website
				)
				VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
			"#
		).bind(
			cik
		).bind(
			business_city
		).bind(
			business_country
		).bind(
			business_state
		).bind(
			business_street1
		).bind(
			business_zip
		).bind(
			description
		).bind(
			ein
		).bind(
			entity_type
		).bind(
			phone
		).bind(
			sic
		).bind(
			website
		).execute(
			&mut *transaction
		).await?;

		transaction.commit().await?;

		Ok(())
	}

	/**
	* Write the security's SEC profile, creating the security_profile row if it doesn't exist.
	*/
	pub async fn update_row(
		&self,
		cik: &str,
		business_city: &str,
		business_country: &str,
		business_state: &str,
		business_street1: &str,
		business_zip: &str,
		description: &str,
		ein: &str,
		entity_type: &str,
		phone: &str,
		sic: &str,
		website: &str,
	) -> Result<SecurityRow, Box<dyn std::error::Error>>
	{
		sqlx::query(
			r#"
				INSERT INTO security_profile (
					business_city,
					business_country,
					business_state,
					business_street1,
					business_zip,
					description,
					ein,
					entity_type,
					phone,
					sic,
					website,
					security_cik
				)
				VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
				ON DUPLICATE KEY UPDATE
					business_city = VALUES(business_city),
					business_country = VALUES(business_country),
					business_state = VALUES(business_state),
					business_street1 = VALUES(business_street1),
					business_zip = VALUES(business_zip),
					description = VALUES(description),
					ein = VALUES(ein),
					entity_type = VALUES(entity_type),
					phone = VALUES(phone),
					sic = VALUES(sic),
					website = VALUES(website)
			"#
		).bind(
			business_city
		).bind(
			business_country
		).bind(
			business_state
		).bind(
			business_street1
		).bind(
			business_zip
		).bind(
			description
		).bind(
			ein
		).bind(
			entity_type
		).bind(
			phone
		).bind(
			sic
		).bind(
			website
		).bind(
			cik
		).execute(
			self.db_connection.pool()
		).await?;

		// Fetch and return the updated row
		let security = sqlx::query_as::<_, SecurityRow>(
			"SELECT * FROM security WHERE cik = ?"
		).bind(
	   		cik
		).fetch_one(
			self.db_connection.pool()
		).await?;

		Ok(security)
	}
}


/*
* Needs a scratch yield_sync_v1 database that service-asset has already set up:
*
*	APP__DATABASE__URL=mysql://root:password@127.0.0.1:3306/yield_sync_v1 cargo test -- --ignored --test-threads=1
*/
#[cfg(test)]
mod tests
{
	use super::*;


	/**
	* A prepared database and the asset row service-asset would have created for this CIK.
	*/
	async fn table_with_asset(cik: &str) -> (TableSecurity, i32)
	{
		dotenvy::dotenv().ok();

		let db_connection = Arc::new(DatabaseConnection::new().await.unwrap());

		sqlx::query("DELETE FROM asset WHERE security_cik = ?").bind(cik).execute(db_connection.pool()).await.unwrap();

		let asset_id: i32 = sqlx::query(
			r#"
				INSERT INTO asset (security_cik, name, type, sector, industry)
				VALUES (?, 'Test Corp', 'security', 'Other', 'Other')
			"#
		).bind(
			cik
		).execute(
			db_connection.pool()
		).await.unwrap().last_insert_id() as i32;

		(TableSecurity::new(db_connection), asset_id)
	}

	async fn count(table: &TableSecurity, sql: &str, cik: &str) -> i64
	{
		let (n,): (i64,) = sqlx::query_as(sql).bind(cik).fetch_one(table.db_connection.pool()).await.unwrap();

		n
	}

	#[tokio::test]
	#[ignore]
	async fn create_row_writes_security_and_profile_together()
	{
		let (table, asset_id) = table_with_asset("9999999").await;

		table.create_row(
			asset_id,
			"9999999",
			"Austin",
			"US",
			"TX",
			"1 Test Way",
			"73301",
			"A test company",
			"123456789",
			"operating",
			"555-0100",
			"1234",
			"test.example",
		).await.unwrap();

		assert_eq!(count(&table, "SELECT COUNT(*) FROM security WHERE cik = ?", "9999999").await, 1);
		assert_eq!(count(&table, "SELECT COUNT(*) FROM security_profile WHERE security_cik = ?", "9999999").await, 1);

		// Same CIK again: the security insert fails and nothing new is left behind
		let duplicate = table.create_row(asset_id, "9999999", "", "", "", "", "", "", "", "", "", "", "").await;

		assert!(duplicate.unwrap_err().to_string().contains("Duplicate entry"), "original error is passed through");
		assert_eq!(count(&table, "SELECT COUNT(*) FROM security WHERE cik = ?", "9999999").await, 1);

		sqlx::query("DELETE FROM asset WHERE id = ?").bind(asset_id).execute(table.db_connection.pool()).await.unwrap();
	}

	#[tokio::test]
	#[ignore]
	async fn update_row_recreates_missing_profile()
	{
		let (table, asset_id) = table_with_asset("9999998").await;

		table.create_row(
			asset_id,
			"9999998",
			"Austin",
			"US",
			"TX",
			"1 Test Way",
			"73301",
			"A test company",
			"123456789",
			"operating",
			"555-0100",
			"1234",
			"test.example",
		).await.unwrap();

		sqlx::query("DELETE FROM security_profile WHERE security_cik = '9999998'").execute(
			table.db_connection.pool()
		).await.unwrap();

		table.update_row(
			"9999998",
			"Dallas",
			"US",
			"TX",
			"2 Test Way",
			"75201",
			"Moved",
			"123456789",
			"operating",
			"555-0101",
			"1234",
			"test.example",
		).await.unwrap();

		let (city,): (String,) = sqlx::query_as(
			"SELECT business_city FROM security_profile WHERE security_cik = '9999998'"
		).fetch_one(
			table.db_connection.pool()
		).await.unwrap();

		assert_eq!(city, "Dallas");

		table.update_row(
			"9999998",
			"Houston",
			"US",
			"TX",
			"3 Test Way",
			"77001",
			"Moved again",
			"123456789",
			"operating",
			"555-0102",
			"1234",
			"test.example",
		).await.unwrap();

		let (city,): (String,) = sqlx::query_as(
			"SELECT business_city FROM security_profile WHERE security_cik = '9999998'"
		).fetch_one(
			table.db_connection.pool()
		).await.unwrap();

		assert_eq!(city, "Houston", "the profile is updated");

		sqlx::query("DELETE FROM asset WHERE id = ?").bind(asset_id).execute(table.db_connection.pool()).await.unwrap();
	}
}
