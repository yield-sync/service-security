use std::collections::HashSet;

use sqlx::MySqlPool;
use crate::schema::Liabilities;

use crate::{ log_debug, log_superdebug };
use crate::database::table_filing_liabilities::TableFilingLiabilities;


pub struct HandlerFilingLiabilities
{
	table_filing_liabilities: TableFilingLiabilities,
}


impl HandlerFilingLiabilities
{
	/**
	* @visibility: Public
	*/
	pub fn new(db: MySqlPool) -> Self
	{
		Self
		{
			table_filing_liabilities: TableFilingLiabilities::new(db.clone()),
		}
	}

	/**
	* @param known_accession_numbers Filings stored for this security; facts from any other filing are skipped
	*/
	pub async fn synchronize(
		&self,
		liabilities: &Vec<Liabilities>,
		known_accession_numbers: &HashSet<String>,
	) -> Result<(), Box<dyn std::error::Error>>
	{
		log_debug!("Synchronizing filing_liabilities..");

		for l in liabilities
		{
			if !known_accession_numbers.contains(&l.filing_accession_number)
			{
				log_superdebug!("Filing {} not in database, skipping liabilities", l.filing_accession_number);

				continue;
			}

			// Check if the data is already in the database
			if let Some(_) = self.table_filing_liabilities.read_row(&l.filing_accession_number, &l.end).await?
			{
				log_superdebug!(
					"Row with filing_accession_number {} already exists in database",
					l.filing_accession_number
				);

				continue;
			}

			self.table_filing_liabilities.create_row(&l).await?;
		}

		Ok(())
	}
}
