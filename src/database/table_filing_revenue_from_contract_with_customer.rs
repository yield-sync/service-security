use sqlx::{ FromRow, MySqlPool };


#[derive(Debug, FromRow)]
pub struct RowFilingRevenueFromContractWithCustomer
{}


pub struct TableFilingRevenueFromContractWithCustomer
{
	db: MySqlPool,
}


impl TableFilingRevenueFromContractWithCustomer
{
	pub fn new(db: MySqlPool) -> Self
	{
		Self { db }
	}

	/**
	* Values are decimal strings (DECIMAL(20,2)). Companies usually report only one of the two; the other is NULL.
	*/
	pub async fn create_row(
		&self,
		filing_accession_number: &str,
		excluding_assessed_tax: Option<&str>,
		including_assessed_tax: Option<&str>,
	) -> Result<(), Box<dyn std::error::Error>>
	{
		sqlx::query(
			r#"
				INSERT INTO filing_revenue_from_contract_with_customer (
					filing_accession_number,
					excluding_assessed_tax,
					including_assessed_tax
				)
				VALUES (?, ?, ?)
			"#
		).bind(
			filing_accession_number
		).bind(
			excluding_assessed_tax
		).bind(
			including_assessed_tax
		).execute(
			&self.db
		).await?;

		Ok(())
	}

	pub async fn read_row(
		&self,
		filing_accession_number: &str,
	) -> Result<Option<RowFilingRevenueFromContractWithCustomer>, Box<dyn std::error::Error>>
	{
		let existing_row = sqlx::query_as::<_, RowFilingRevenueFromContractWithCustomer>(
			"SELECT * FROM filing_revenue_from_contract_with_customer WHERE filing_accession_number = ?"
		).bind(
			filing_accession_number
		).fetch_optional(
			&self.db
		).await?;

		Ok(existing_row)
	}
}
