use std::collections::{ HashMap, HashSet };
use std::sync::Arc;

use crate::database::database_connection::DatabaseConnection;
use crate::schema::DurationFact;

use crate::{ log_debug, log_superdebug };
use crate::database::table_filing_operating_cash_flow::TableFilingOperatingCashFlow;
use crate::handler::data::filing_quarterly_value::quarterly_value_from_year_to_date;


pub struct HandlerFilingOperatingCashFlow
{
	table_filing_operating_cash_flow: TableFilingOperatingCashFlow,
}


impl HandlerFilingOperatingCashFlow
{
	/**
	* @visibility: Public
	*/
	pub fn new(db_connection: Arc<DatabaseConnection>) -> Self
	{
		Self
		{
			table_filing_operating_cash_flow: TableFilingOperatingCashFlow::new(db_connection.clone()),
		}
	}

	/**
	* Store each filing's quarterly operating cash flow (see quarterly_value_from_year_to_date)
	*
	* @param known_accession_numbers Filings stored for this security; facts from any other filing are skipped
	*/
	pub async fn synchronize(
		&self,
		operating_cash_flow: &Vec<DurationFact>,
		known_accession_numbers: &HashSet<String>,
	) -> Result<(), Box<dyn std::error::Error>>
	{
		log_debug!("Synchronizing filing_operating_cash_flow..");

		let values: HashMap<String, f64> = quarterly_value_from_year_to_date(operating_cash_flow);

		for (accession_number, value) in values
		{
			if !known_accession_numbers.contains(&accession_number)
			{
				log_superdebug!("Filing {} not in database, skipping operating cash flow", accession_number);

				continue;
			}

			if let Some(_) = self.table_filing_operating_cash_flow.read_row(&accession_number).await?
			{
				log_superdebug!("Row with filing_accession_number {} already exists in database", accession_number);

				continue;
			}

			self.table_filing_operating_cash_flow.create_row(&accession_number, &format!("{:.2}", value)).await?;
		}

		Ok(())
	}
}
