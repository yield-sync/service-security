use sqlx::MySqlPool;
use crate::schema::Assets;

use crate::{ log_debug, log_superdebug };
use crate::database::table_filing_assets::TableFilingAssets;


pub struct HandlerFilingAssets
{
	table_filing_assets: TableFilingAssets,
}


impl HandlerFilingAssets
{
	/**
	* @visibility: Public
	*/
	pub fn new(db: MySqlPool) -> Self
	{
		Self
		{
			table_filing_assets: TableFilingAssets::new(db.clone()),
		}
	}

	pub async fn synchronize(&self, assets: &Vec<Assets>,) -> Result<(), Box<dyn std::error::Error>>
	{
		log_debug!("Synchronizing filing_assets..");

		for a in assets
		{
			// Check if the data is already in the database
			if let Some(_) = self.table_filing_assets.read_row(&a.filing_accession_number, &a.end).await?
			{
				log_superdebug!(
					"Row with filing_accession_number {} already exists in database",
					a.filing_accession_number
				);

				continue;
			}

			self.table_filing_assets.create_row(&a).await?;
		}

		Ok(())
	}
}
