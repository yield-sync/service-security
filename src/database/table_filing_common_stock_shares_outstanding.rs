use crate::schema::CommonStockSharesOutstanding;

use sqlx::{ FromRow, MySqlPool };


#[derive(Debug, FromRow)]
pub struct RowFilingCommonStockSharesOutstanding
{}


pub struct TableFilingCommonStockSharesOutstanding
{
	db: MySqlPool,
}


impl TableFilingCommonStockSharesOutstanding
{
	pub fn new(db: MySqlPool) -> Self
	{
		Self { db }
	}

	pub async fn create_row(
		&self,
		common_stock_shares_outstanding: &CommonStockSharesOutstanding
	) -> Result<(), Box<dyn std::error::Error>>
	{
		sqlx::query(
			r#"
				INSERT INTO filing_common_stock_shares_outstanding (
					filing_accession_number,
					end,
					fp,
					fy,
					val
				)
				VALUES (?, ?, ?, ?, ?)
			"#
		).bind(
			&common_stock_shares_outstanding.filing_accession_number
		).bind(
			&common_stock_shares_outstanding.end
		).bind(
			&common_stock_shares_outstanding.fp
		).bind(
			&common_stock_shares_outstanding.fy
		).bind(
			common_stock_shares_outstanding.val
		).execute(
			&self.db
		).await?;

		Ok(())
	}

	pub async fn read_row(
		&self,
		filing_accession_number: &str,
	) -> Result<Option<RowFilingCommonStockSharesOutstanding>, Box<dyn std::error::Error>>
	{
		let existing_row = sqlx::query_as::<_, RowFilingCommonStockSharesOutstanding>(
			"SELECT * FROM filing_common_stock_shares_outstanding WHERE filing_accession_number = ?"
		).bind(
			filing_accession_number
		).fetch_optional(
			&self.db
		).await?;

		Ok(existing_row)
	}
}
