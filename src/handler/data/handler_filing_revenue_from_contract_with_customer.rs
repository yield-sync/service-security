use std::collections::{ HashMap, HashSet };

use sqlx::MySqlPool;
use crate::schema::DurationFact;

use crate::{ log_debug, log_superdebug };
use crate::database::table_filing_revenue_from_contract_with_customer::TableFilingRevenueFromContractWithCustomer;
use crate::handler::data::filing_quarterly_value::quarterly_value_per_filing;


pub struct HandlerFilingRevenueFromContractWithCustomer
{
	table_filing_revenue_from_contract_with_customer: TableFilingRevenueFromContractWithCustomer,
}


impl HandlerFilingRevenueFromContractWithCustomer
{
	/**
	* @visibility: Public
	*/
	pub fn new(db: MySqlPool) -> Self
	{
		Self
		{
			table_filing_revenue_from_contract_with_customer: TableFilingRevenueFromContractWithCustomer::new(
				db.clone()
			),
		}
	}

	/**
	* Store each filing's quarterly revenue, excluding and including assessed tax (see quarterly_value_per_filing)
	*
	* @param known_accession_numbers Filings stored for this security; facts from any other filing are skipped
	*/
	pub async fn synchronize(
		&self,
		excluding_assessed_tax: &Vec<DurationFact>,
		including_assessed_tax: &Vec<DurationFact>,
		known_accession_numbers: &HashSet<String>,
	) -> Result<(), Box<dyn std::error::Error>>
	{
		log_debug!("Synchronizing filing_revenue_from_contract_with_customer..");

		let excluding: HashMap<String, f64> = quarterly_value_per_filing(excluding_assessed_tax);
		let including: HashMap<String, f64> = quarterly_value_per_filing(including_assessed_tax);

		let accession_numbers: HashSet<&String> = excluding.keys().chain(including.keys()).collect();

		for accession_number in accession_numbers
		{
			if !known_accession_numbers.contains(accession_number)
			{
				log_superdebug!("Filing {} not in database, skipping revenue", accession_number);

				continue;
			}

			if let Some(_) = self.table_filing_revenue_from_contract_with_customer.read_row(accession_number).await?
			{
				log_superdebug!("Row with filing_accession_number {} already exists in database", accession_number);

				continue;
			}

			let excluding_value: Option<String> = excluding.get(accession_number).map(|v| format!("{:.2}", v));
			let including_value: Option<String> = including.get(accession_number).map(|v| format!("{:.2}", v));

			self.table_filing_revenue_from_contract_with_customer.create_row(
				accession_number,
				excluding_value.as_deref(),
				including_value.as_deref(),
			).await?;
		}

		Ok(())
	}
}
