use crate::schema::Liabilities;

use sqlx::{ FromRow, MySqlPool };


#[derive(Debug, FromRow)]
pub struct RowFilingLiabilities
{}


pub struct TableFilingLiabilities
{
	db: MySqlPool,
}


impl TableFilingLiabilities
{
	pub fn new(db: MySqlPool) -> Self
	{
		Self { db }
	}

	pub async fn create_row(&self, liabilities: &Liabilities) -> Result<(), Box<dyn std::error::Error>>
	{
		sqlx::query(
			r#"INSERT INTO filing_liabilities (filing_accession_number, end, fp, fy, val) VALUES (?, ?, ?, ?, ?)"#
		).bind(
			&liabilities.filing_accession_number
		).bind(
			&liabilities.end
		).bind(
			&liabilities.fp
		).bind(
			&liabilities.fy
		).bind(
			liabilities.val
		).execute(
			&self.db
		).await?;

		Ok(())
	}

	pub async fn read_row(
		&self,
		filing_accession_number: &str,
		end: &str,
	) -> Result<Option<RowFilingLiabilities>, Box<dyn std::error::Error>>
	{
		let existing_row = sqlx::query_as::<_, RowFilingLiabilities>(
			"SELECT * FROM filing_liabilities WHERE filing_accession_number = ? AND end = ?"
		).bind(
			filing_accession_number
		).bind(
			end
		).fetch_optional(
			&self.db
		).await?;

		Ok(existing_row)
	}
}
