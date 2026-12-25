use sqlx::mysql::MySqlRow;

use sqlx::MySqlPool;


pub struct TableSecurityExchangeTicker
{
	db: MySqlPool,
}

impl TableSecurityExchangeTicker
{
	pub fn new(db: MySqlPool) -> Self
	{
		Self { db }
	}

	pub async fn read_rows(&self, security_cik: &str) -> Result<Vec<MySqlRow>, Box<dyn std::error::Error>>
	{
		let existing_rows = sqlx::query("SELECT * FROM security_exchange_ticker WHERE security_cik = ?").bind(
			security_cik
		).fetch_all(
			&self.db
		).await?;

		Ok(existing_rows)
	}

	pub async fn create_row(
		&self,
		security_cik: &str,
		exchange: &str,
		ticker: &str,
	) -> Result<(), Box<dyn std::error::Error>>
	{
		sqlx::query(
			r#"
				INSERT INTO security_exchange_ticker (security_cik, EXCHANGE, ticker)
				VALUES (?, ?, ?) ON DUPLICATE KEY UPDATE security_cik = VALUES(security_cik)
			"#
		).bind(
			security_cik
		).bind(
			exchange
		).bind(
			ticker
		).execute(
			&self.db
		).await?;

		Ok(())
	}


	pub async fn delete_row(&self, exchange: String, ticker: String) -> Result<(), Box<dyn std::error::Error>>
	{
		sqlx::query("DELETE FROM security_exchange_ticker WHERE exchange = ? AND ticker = ?").bind(exchange).bind(
			ticker
		).execute(
			&self.db
		).await?;

		Ok(())
	}
}
