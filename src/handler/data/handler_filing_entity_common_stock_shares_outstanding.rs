use sqlx::MySqlPool;
use crate::schema::EntityCommonStockSharesOutstanding;

use crate::{ log_debug, log_superdebug };
use crate::database::table_filing_entity_common_stock_shares_outstanding::TableFilingEntityCommonStockSharesOutstanding;


pub struct HandlerFilingEntityCommonStockSharesOutstanding
{
	table_filing_entity_common_stock_shares_outstanding: TableFilingEntityCommonStockSharesOutstanding,
}


impl HandlerFilingEntityCommonStockSharesOutstanding
{
	/**
	* @visibility: Public
	*/
	pub fn new(db: MySqlPool) -> Self
	{
		Self
		{
			table_filing_entity_common_stock_shares_outstanding: TableFilingEntityCommonStockSharesOutstanding::new(
				db.clone()
			),
		}
	}

	pub async fn synchronize(
		&self,
		entity_common_stock_shares_outstanding: &Vec<EntityCommonStockSharesOutstanding>,
	) -> Result<(), Box<dyn std::error::Error>>
	{
		log_debug!("Synchronizing filing_common_stock_shares_outstanding..");

		for ecsso in entity_common_stock_shares_outstanding
		{
			// Check if the data is already in the database
			if let Some(_) = self.table_filing_entity_common_stock_shares_outstanding.read_row(
				&ecsso.filing_accession_number
			).await?
			{
				log_superdebug!(
					"Row with filing_accession_number {} already exists in database",
					ecsso.filing_accession_number
				);

				continue;
			}

			self.table_filing_entity_common_stock_shares_outstanding.create_row(&ecsso).await?;
		}

		Ok(())
	}
}
