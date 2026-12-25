use std::collections::HashSet;

use chrono::{ NaiveDate, NaiveDateTime };


use sqlx::{ FromRow, MySqlPool };


#[derive(Debug, FromRow)]
pub struct RowSecurityFiling
{}


pub struct TableSecurityFiling
{
	db: MySqlPool,
}


impl TableSecurityFiling
{
	pub fn new(db: MySqlPool) -> Self
	{
		Self { db }
	}

	pub async fn create_row(
		&self,
		security_cik: &str,
		accession_number: &str,
		form: &str,
		filing_date: &NaiveDate,
		report_date: &Option<NaiveDate>,
		acceptance: &NaiveDateTime,
	) -> Result<(), Box<dyn std::error::Error>>
	{
		sqlx::query(
			r#"
				INSERT INTO filing (security_cik, accession_number, form, filing_date, report_date, acceptance)
				VALUES (?, ?, ?, ?, ?, ?)
			"#,
		).bind(
			security_cik
		).bind(
			accession_number
		).bind(
			form
		).bind(
			filing_date
		).bind(
			report_date
		).bind(
			acceptance
		).execute(
			&self.db
		).await?;

		Ok(())
	}

	/**
	* Accession numbers of every filing stored for a security. Facts that point at a filing outside this set would fail
	* the filing foreign key, so the fact handlers skip them.
	*/
	pub async fn read_accession_numbers(
		&self,
		security_cik: &str,
	) -> Result<HashSet<String>, Box<dyn std::error::Error>>
	{
		let rows: Vec<(String,)> = sqlx::query_as("SELECT accession_number FROM filing WHERE security_cik = ?").bind(
			security_cik
		).fetch_all(
			&self.db
		).await?;

		Ok(rows.into_iter().map(|(accession_number,)| accession_number).collect())
	}

	pub async fn read_row(
			&self,
			accession_number: &str,
		) -> Result<Option<RowSecurityFiling>, Box<dyn std::error::Error>>
		{
			let existing_row = sqlx::query_as::<_, RowSecurityFiling>(
				"SELECT * FROM filing WHERE accession_number = ?"
			).bind(
				accession_number
			).fetch_optional(
				&self.db
			).await?;

			Ok(existing_row)
		}
}
