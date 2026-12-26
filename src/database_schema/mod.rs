mod migration;
mod seed;
mod view;

use sqlx::mysql::{ MySqlConnectOptions, MySqlConnection };
use sqlx::{ ConnectOptions, Connection, MySqlPool };

use crate::log_info;


/**
* Creates the database named in the URL if it doesn't exist yet. Connects through information_schema first, since the
* named database can't be connected to before it exists.
*/
pub async fn create_database(options: &MySqlConnectOptions) -> Result<(), Box<dyn std::error::Error>>
{
	let name: &str = options.get_database().ok_or("Database URL has no database name")?;

	let mut connection: MySqlConnection = options.clone().database("information_schema").connect().await?;

	sqlx::query(&format!("CREATE DATABASE IF NOT EXISTS `{}`", name.replace('`', "``"))).execute(
		&mut connection
	).await?;

	connection.close().await?;

	Ok(())
}

/**
* Creates this service's tables (migrations run once each), seeds sec_filing_info and drops its retired views.
*
* @dev Needs service-asset to have run first: security points at asset.
*/
pub async fn prepare(db: &MySqlPool) -> Result<(), Box<dyn std::error::Error>>
{
	let (asset_ready,): (i64,) = sqlx::query_as(
		r#"
			SELECT COUNT(*)
			FROM information_schema.columns
			WHERE table_schema = DATABASE() AND table_name = 'asset' AND column_name = 'security_cik'
		"#
	).fetch_one(
		db
	).await?;

	if asset_ready == 0
	{
		return Err("asset.security_cik doesn't exist yet. Start service-asset first.".into());
	}

	sqlx::query(
		r#"
			CREATE TABLE IF NOT EXISTS service_security_schema_migration (
				name VARCHAR(255) NOT NULL PRIMARY KEY,
				applied_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
			)
		"#
	).execute(
		db
	).await?;

	let applied: Vec<(String,)> = sqlx::query_as("SELECT name FROM service_security_schema_migration").fetch_all(
		db
	).await?;

	for (name, statements) in migration::MIGRATIONS
	{
		if applied.iter().any(|(applied_name,)| applied_name == name)
		{
			continue;
		}

		log_info!("Applying migration {}..", name);

		for statement in statements.iter()
		{
			sqlx::raw_sql(statement).execute(db).await.map_err(
				|e| format!("Migration {} failed: {}", name, e)
			)?;
		}

		sqlx::query("INSERT INTO service_security_schema_migration (name) VALUES (?)").bind(name).execute(
			db
		).await?;
	}

	for statement in seed::SEED.iter().chain(view::RECREATED.iter())
	{
		sqlx::raw_sql(statement).execute(db).await?;
	}

	Ok(())
}


/**
* Needs APP__DATABASE__URL pointing at a scratch database that service-asset has already set up
*/
#[cfg(test)]
mod tests
{
	use super::*;


	#[tokio::test]
	#[ignore]
	async fn prepare_drops_the_retired_views()
	{
		dotenvy::dotenv().ok();

		let db: MySqlPool = MySqlPool::connect(&std::env::var("APP__DATABASE__URL").unwrap()).await.unwrap();

		prepare(&db).await.unwrap();

		sqlx::query("CREATE OR REPLACE VIEW v_stock AS SELECT 1 AS id").execute(&db).await.unwrap();
		sqlx::query("CREATE OR REPLACE VIEW v_asset_security AS SELECT 1 AS id").execute(&db).await.unwrap();

		prepare(&db).await.unwrap();

		let (count,): (i64,) = sqlx::query_as(
			r#"
				SELECT COUNT(*)
				FROM information_schema.views
				WHERE table_schema = DATABASE()
				AND (table_name IN ('v_asset_security', 'v_stock') OR table_name LIKE 'v\_security\_%')
			"#
		).fetch_one(
			&db
		).await.unwrap();

		assert_eq!(count, 0);
	}

	#[tokio::test]
	#[ignore]
	async fn company_info_moves_to_security_profile_and_keeps_its_values()
	{
		dotenvy::dotenv().ok();

		let name: &str = "service_security_migration_test";

		let url: String = std::env::var("APP__DATABASE__URL").unwrap();

		let options: MySqlConnectOptions = url.parse::<MySqlConnectOptions>().unwrap().database(name);

		let mut connection: MySqlConnection = options.clone().database("information_schema").connect().await.unwrap();

		sqlx::query(&format!("DROP DATABASE IF EXISTS {}", name)).execute(&mut connection).await.unwrap();

		create_database(&options).await.unwrap();

		let db: MySqlPool = MySqlPool::connect_with(options).await.unwrap();

		// The database as it was before this migration: a stand-in for service-asset's table, then 0001 to 0003
		sqlx::query("CREATE TABLE asset (id INT PRIMARY KEY, security_cik VARCHAR(12))").execute(&db).await.unwrap();
		sqlx::query("INSERT INTO asset VALUES (1, '1'), (2, '2')").execute(&db).await.unwrap();
		sqlx::query(
			r#"
				CREATE TABLE service_security_schema_migration (
					name VARCHAR(255) NOT NULL PRIMARY KEY,
					applied_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
				)
			"#
		).execute(
			&db
		).await.unwrap();

		for (migration_name, statements) in migration::MIGRATIONS.iter().take(3)
		{
			for statement in statements.iter()
			{
				sqlx::raw_sql(statement).execute(&db).await.unwrap();
			}

			sqlx::query("INSERT INTO service_security_schema_migration (name) VALUES (?)").bind(migration_name).execute(
				&db
			).await.unwrap();
		}

		sqlx::query(
			r#"
				INSERT INTO security (asset_id, cik, ceo, full_time_employees, ipo_date)
				VALUES (1, '1', 'Jane Doe', 50, '2001-02-03'), (2, '2', NULL, 0, NULL)
			"#
		).execute(
			&db
		).await.unwrap();
		sqlx::query("INSERT INTO security_profile (security_cik, sic) VALUES ('1', '3571')").execute(&db).await.unwrap();

		prepare(&db).await.unwrap();

		let rows: Vec<(String, String, String, i32, String)> = sqlx::query_as(
			r#"
				SELECT security_cik, sic, ceo, full_time_employees, CAST(ipo_date AS CHAR)
				FROM security_profile
			"#
		).fetch_all(
			&db
		).await.unwrap();

		let (old_columns,): (i64,) = sqlx::query_as(
			r#"
				SELECT COUNT(*)
				FROM information_schema.columns
				WHERE table_schema = DATABASE()
				AND table_name = 'security'
				AND column_name IN ('ceo', 'full_time_employees', 'ipo_date', 'price_on_refresh')
			"#
		).fetch_one(
			&db
		).await.unwrap();

		sqlx::query(&format!("DROP DATABASE {}", name)).execute(&mut connection).await.unwrap();

		assert_eq!(
			rows,
			[("1".to_string(), "3571".to_string(), "Jane Doe".to_string(), 50, "2001-02-03".to_string())],
			"values move onto the existing profile, and a security with none gets no new row",
		);
		assert_eq!(old_columns, 0);
	}

	#[tokio::test]
	#[ignore]
	async fn create_database_creates_a_missing_database()
	{
		dotenvy::dotenv().ok();

		let name: &str = "service_security_create_database_test";

		let url: String = std::env::var("APP__DATABASE__URL").unwrap();

		let options: MySqlConnectOptions = url.parse::<MySqlConnectOptions>().unwrap().database(name);

		let mut connection: MySqlConnection = options.clone().database("information_schema").connect().await.unwrap();

		sqlx::query(&format!("DROP DATABASE IF EXISTS {}", name)).execute(&mut connection).await.unwrap();

		create_database(&options).await.unwrap();

		// Running it again on a database that exists changes nothing
		create_database(&options).await.unwrap();

		let (count,): (i64,) = sqlx::query_as(
			"SELECT COUNT(*) FROM information_schema.schemata WHERE schema_name = ?"
		).bind(
			name
		).fetch_one(
			&mut connection
		).await.unwrap();

		sqlx::query(&format!("DROP DATABASE {}", name)).execute(&mut connection).await.unwrap();

		assert_eq!(count, 1);
	}
}
