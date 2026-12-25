use sqlx::{ FromRow, MySqlPool };


#[derive(Debug, FromRow)]
pub struct RowFilingEarningsPerShareBasic
{}


pub struct TableFilingEarningsPerShareBasic
{
	db: MySqlPool,
}


impl TableFilingEarningsPerShareBasic
{
	pub fn new(db: MySqlPool) -> Self
	{
		Self { db }
	}

	/**
	* @param earnings_per_share Decimal string (DECIMAL(12,6)), so the value is stored without float rounding
	*/
	pub async fn create_row(
		&self,
		filing_accession_number: &str,
		earnings_per_share: &str,
	) -> Result<(), Box<dyn std::error::Error>>
	{
		sqlx::query(
			r#"
				INSERT INTO filing_earnings_per_share_basic (
					filing_accession_number,
					earnings_per_share
				)
				VALUES (?, ?)
			"#
		).bind(
			filing_accession_number
		).bind(
			earnings_per_share
		).execute(
			&self.db
		).await?;

		Ok(())
	}

	pub async fn read_row(
		&self,
		filing_accession_number: &str,
	) -> Result<Option<RowFilingEarningsPerShareBasic>, Box<dyn std::error::Error>>
	{
		let existing_row = sqlx::query_as::<_, RowFilingEarningsPerShareBasic>(
			"SELECT * FROM filing_earnings_per_share_basic WHERE filing_accession_number = ?"
		).bind(
			filing_accession_number
		).fetch_optional(
			&self.db
		).await?;

		Ok(existing_row)
	}
}
