use crate::schema::EntityCommonStockSharesOutstanding;

use sqlx::{ FromRow, MySqlPool };


#[derive(Debug, FromRow)]
pub struct RowFilingEntityCommonStockSharesOutstanding
{}


pub struct TableFilingEntityCommonStockSharesOutstanding
{
	db: MySqlPool,
}


impl TableFilingEntityCommonStockSharesOutstanding
{
	pub fn new(db: MySqlPool) -> Self
	{
		Self { db }
	}

	pub async fn create_row(
		&self,
		entity_common_stock_shares_outstanding: &EntityCommonStockSharesOutstanding,
	) -> Result<(), Box<dyn std::error::Error>>
	{
		sqlx::query(
			r#"
				INSERT INTO filing_entity_common_stock_shares_outstanding (
					filing_accession_number,
					end,
					fp,
					fy,
					val
				)
				VALUES (?, ?, ?, ?, ?)
			"#
		).bind(
			&entity_common_stock_shares_outstanding.filing_accession_number
		).bind(
			&entity_common_stock_shares_outstanding.end
		).bind(
			&entity_common_stock_shares_outstanding.fp
		).bind(
			&entity_common_stock_shares_outstanding.fy
		).bind(
			&entity_common_stock_shares_outstanding.val
		).execute(
			&self.db
		).await?;

		Ok(())
	}

	pub async fn read_row(
		&self,
		filing_accession_number: &str,
	) -> Result<Option<RowFilingEntityCommonStockSharesOutstanding>, Box<dyn std::error::Error>>
	{
		let existing_row = sqlx::query_as::<_, RowFilingEntityCommonStockSharesOutstanding>(
			"SELECT * FROM filing_entity_common_stock_shares_outstanding WHERE filing_accession_number = ?"
		).bind(
			filing_accession_number
		).fetch_optional(
			&self.db
		).await?;

		Ok(existing_row)
	}
}
