use std::sync::Arc;

use super::database_connection::DatabaseConnection;

use sqlx::FromRow;


#[derive(Debug, FromRow)]
pub struct RowFilingNetIncome
{}


pub struct TableFilingNetIncome
{
	db_connection: Arc<DatabaseConnection>,
}


impl TableFilingNetIncome
{
	pub fn new(db_connection: Arc<DatabaseConnection>) -> Self
	{
		Self { db_connection }
	}

	/**
	* @param net_income Decimal string (DECIMAL(20,2)), so the value is stored without float rounding
	*/
	pub async fn create_row(
		&self,
		filing_accession_number: &str,
		net_income: &str,
	) -> Result<(), Box<dyn std::error::Error>>
	{
		sqlx::query("INSERT INTO filing_net_income (filing_accession_number, net_income) VALUES (?, ?)").bind(
			filing_accession_number
		).bind(
			net_income
		).execute(
			self.db_connection.pool()
		).await?;

		Ok(())
	}

	pub async fn read_row(
		&self,
		filing_accession_number: &str,
	) -> Result<Option<RowFilingNetIncome>, Box<dyn std::error::Error>>
	{
		let existing_row = sqlx::query_as::<_, RowFilingNetIncome>(
			"SELECT * FROM filing_net_income WHERE filing_accession_number = ?"
		).bind(
			filing_accession_number
		).fetch_optional(
			self.db_connection.pool()
		).await?;

		Ok(existing_row)
	}
}
