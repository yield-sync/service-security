use std::sync::Arc;

use super::database_connection::DatabaseConnection;

use sqlx::FromRow;


#[derive(Debug, FromRow)]
pub struct RowFilingOperatingCashFlow
{}


pub struct TableFilingOperatingCashFlow
{
	db_connection: Arc<DatabaseConnection>,
}


impl TableFilingOperatingCashFlow
{
	pub fn new(db_connection: Arc<DatabaseConnection>) -> Self
	{
		Self { db_connection }
	}

	/**
	* @param operating_cash_flow Decimal string (DECIMAL(20,2)), so the value is stored without float rounding
	*/
	pub async fn create_row(
		&self,
		filing_accession_number: &str,
		operating_cash_flow: &str,
	) -> Result<(), Box<dyn std::error::Error>>
	{
		sqlx::query(
			r#"
				INSERT INTO filing_operating_cash_flow (filing_accession_number, operating_cash_flow)
				VALUES (?, ?)
			"#
		).bind(
			filing_accession_number
		).bind(
			operating_cash_flow
		).execute(
			self.db_connection.pool()
		).await?;

		Ok(())
	}

	pub async fn read_row(
		&self,
		filing_accession_number: &str,
	) -> Result<Option<RowFilingOperatingCashFlow>, Box<dyn std::error::Error>>
	{
		let existing_row = sqlx::query_as::<_, RowFilingOperatingCashFlow>(
			"SELECT * FROM filing_operating_cash_flow WHERE filing_accession_number = ?"
		).bind(
			filing_accession_number
		).fetch_optional(
			self.db_connection.pool()
		).await?;

		Ok(existing_row)
	}
}
