use sqlx::MySqlPool;
use crate::schema::CommonStockSharesOutstanding;

use crate::{ log_debug, log_superdebug, };
use crate::database::table_filing_common_stock_shares_outstanding::TableFilingCommonStockSharesOutstanding;


pub struct HandlerFilingCommonStockSharesOutstanding
{
	table_filing_common_stock_shares_outstanding: TableFilingCommonStockSharesOutstanding,
}


impl HandlerFilingCommonStockSharesOutstanding
{
	/**
	* @visibility: Public
	*/
	pub fn new(db: MySqlPool) -> Self
	{
		Self
		{
			table_filing_common_stock_shares_outstanding: TableFilingCommonStockSharesOutstanding::new(
				db.clone()
			),
		}
	}

	pub async fn synchronize(
		&self,
		common_stock_shares_outstanding: &Vec<CommonStockSharesOutstanding>,
	) -> Result<(), Box<dyn std::error::Error>>
	{
		log_debug!("Synchronizing filing_common_stock_shares_outstanding..");

		for csso in common_stock_shares_outstanding
		{
			// Check if the data is already in the database
			if let Some(_) = self.table_filing_common_stock_shares_outstanding.read_row(
				&csso.filing_accession_number
			).await?
			{
				log_superdebug!(
					"Row with filing_accession_number {} already exists in database",
					csso.filing_accession_number
				);

				continue;
			}

			self.table_filing_common_stock_shares_outstanding.create_row(&csso).await?;
		}

		Ok(())
	}
}
