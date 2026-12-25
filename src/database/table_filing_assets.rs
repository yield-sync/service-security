use crate::schema::Assets;

use sqlx::{ FromRow, MySqlPool };


#[derive(Debug, FromRow)]
pub struct RowFilingAssets
{}


pub struct TableFilingAssets
{
	db: MySqlPool,
}


impl TableFilingAssets
{
	pub fn new(db: MySqlPool) -> Self
	{
		Self { db }
	}

	pub async fn create_row(&self, assets: &Assets) -> Result<(), Box<dyn std::error::Error>>
	{
		sqlx::query(
			r#"INSERT INTO filing_assets (filing_accession_number, end, fp, fy, val) VALUES (?, ?, ?, ?, ?)"#
		).bind(
			&assets.filing_accession_number
		).bind(
			&assets.end
		).bind(
			&assets.fp
		).bind(
			&assets.fy
		).bind(
			assets.val
		).execute(
			&self.db
		).await?;

		Ok(())
	}

	pub async fn read_row(
		&self,
		filing_accession_number: &str,
		end: &str,
	) -> Result<Option<RowFilingAssets>, Box<dyn std::error::Error>>
	{
		let existing_row = sqlx::query_as::<_, RowFilingAssets>(
			"SELECT * FROM filing_assets WHERE filing_accession_number = ? AND end = ?"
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
