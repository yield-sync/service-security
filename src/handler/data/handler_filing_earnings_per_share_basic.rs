use std::collections::{ HashMap, HashSet };

use sqlx::MySqlPool;
use crate::schema::DurationFact;

use crate::{ log_debug, log_superdebug };
use crate::database::table_filing_earnings_per_share_basic::TableFilingEarningsPerShareBasic;
use crate::handler::data::filing_quarterly_value::quarterly_value_per_filing;


pub struct HandlerFilingEarningsPerShareBasic
{
	table_filing_earnings_per_share_basic: TableFilingEarningsPerShareBasic,
}


impl HandlerFilingEarningsPerShareBasic
{
	/**
	* @visibility: Public
	*/
	pub fn new(db: MySqlPool) -> Self
	{
		Self
		{
			table_filing_earnings_per_share_basic: TableFilingEarningsPerShareBasic::new(db.clone()),
		}
	}

	/**
	* Store each filing's quarterly basic EPS (see quarterly_value_per_filing)
	*
	* @param known_accession_numbers Filings stored for this security; facts from any other filing are skipped
	*/
	pub async fn synchronize(
		&self,
		earnings_per_share_basic: &Vec<DurationFact>,
		known_accession_numbers: &HashSet<String>,
	) -> Result<(), Box<dyn std::error::Error>>
	{
		log_debug!("Synchronizing filing_earnings_per_share_basic..");

		let values: HashMap<String, f64> = quarterly_value_per_filing(earnings_per_share_basic);

		for (accession_number, earnings_per_share) in values
		{
			if !known_accession_numbers.contains(&accession_number)
			{
				log_superdebug!("Filing {} not in database, skipping earnings per share", accession_number);

				continue;
			}

			if let Some(_) = self.table_filing_earnings_per_share_basic.read_row(&accession_number).await?
			{
				log_superdebug!("Row with filing_accession_number {} already exists in database", accession_number);

				continue;
			}

			self.table_filing_earnings_per_share_basic.create_row(
				&accession_number,
				&format!("{:.6}", earnings_per_share),
			).await?;
		}

		Ok(())
	}
}
