use std::collections::{ HashMap, HashSet };
use std::sync::Arc;

use crate::database::database_connection::DatabaseConnection;
use crate::schema::DurationFact;

use crate::{ log_debug, log_superdebug };
use crate::database::table_filing_net_income::TableFilingNetIncome;
use crate::handler::data::filing_quarterly_value::quarterly_value_per_filing;


pub struct HandlerFilingNetIncome
{
	table_filing_net_income: TableFilingNetIncome,
}


impl HandlerFilingNetIncome
{
	/**
	* @visibility: Public
	*/
	pub fn new(db_connection: Arc<DatabaseConnection>) -> Self
	{
		Self
		{
			table_filing_net_income: TableFilingNetIncome::new(db_connection.clone()),
		}
	}

	/**
	* Store each filing's quarterly net income (see quarterly_value_per_filing)
	*
	* @param known_accession_numbers Filings stored for this security; facts from any other filing are skipped
	*/
	pub async fn synchronize(
		&self,
		net_income: &Vec<DurationFact>,
		known_accession_numbers: &HashSet<String>,
	) -> Result<(), Box<dyn std::error::Error>>
	{
		log_debug!("Synchronizing filing_net_income..");

		let values: HashMap<String, f64> = quarterly_value_per_filing(net_income);

		for (accession_number, value) in values
		{
			if !known_accession_numbers.contains(&accession_number)
			{
				log_superdebug!("Filing {} not in database, skipping net income", accession_number);

				continue;
			}

			if let Some(_) = self.table_filing_net_income.read_row(&accession_number).await?
			{
				log_superdebug!("Row with filing_accession_number {} already exists in database", accession_number);

				continue;
			}

			self.table_filing_net_income.create_row(&accession_number, &format!("{:.2}", value)).await?;
		}

		Ok(())
	}
}


/**
* Needs APP__DATABASE__URL pointing at a scratch database that service-asset has already set up
*/
#[cfg(test)]
mod tests
{
	use chrono::NaiveDate;

	use super::*;


	fn fact(accession_number: &str, start: &str, end: &str, val: f64) -> DurationFact
	{
		DurationFact
		{
			filing_accession_number: accession_number.to_string(),
			start: NaiveDate::parse_from_str(start, "%Y-%m-%d").unwrap(),
			end: NaiveDate::parse_from_str(end, "%Y-%m-%d").unwrap(),
			val,
		}
	}

	#[tokio::test]
	#[ignore]
	async fn synchronize_stores_quarterly_values_for_known_filings_once()
	{
		dotenvy::dotenv().ok();

		let db_connection = Arc::new(DatabaseConnection::new().await.unwrap());
		let db = db_connection.pool();

		sqlx::query("DELETE FROM asset WHERE security_cik = '9999951'").execute(db).await.unwrap();

		let asset_id: u64 = sqlx::query(
			r#"
				INSERT INTO asset (security_cik, name, type, sector, industry)
				VALUES ('9999951', 'Net Income Corp', 'security', 'Other', 'Other')
			"#
		).execute(
			db
		).await.unwrap().last_insert_id();

		sqlx::query("INSERT INTO security (asset_id, cik) VALUES (?, '9999951')").bind(asset_id).execute(
			db
		).await.unwrap();

		sqlx::query(
			r#"
				INSERT INTO filing (security_cik, accession_number, form, filing_date, report_date, acceptance) VALUES
				('9999951', 'ni-q1', '10-Q', '2024-05-01', '2024-03-31', '2024-05-01 16:00:00'),
				('9999951', 'ni-q2', '10-Q', '2024-08-01', '2024-06-30', '2024-08-01 16:00:00'),
				('9999951', 'ni-q3', '10-Q', '2024-11-01', '2024-09-30', '2024-11-01 16:00:00'),
				('9999951', 'ni-fy', '10-K', '2025-02-01', '2024-12-31', '2025-02-01 16:00:00')
			"#
		).execute(
			db
		).await.unwrap();

		let known: HashSet<String> = ["ni-q1", "ni-q2", "ni-q3", "ni-fy"].map(String::from).into();

		let facts: Vec<DurationFact> = vec![
			fact("ni-q1", "2024-01-01", "2024-03-31", 100.0),
			fact("ni-q2", "2024-04-01", "2024-06-30", -40.0),
			fact("ni-q3", "2024-07-01", "2024-09-30", 25.0),
			fact("ni-fy", "2024-01-01", "2024-12-31", 90.0),
			fact("ni-unknown", "2023-01-01", "2023-03-31", 1.0),
		];

		let handler: HandlerFilingNetIncome = HandlerFilingNetIncome::new(db_connection.clone());

		handler.synchronize(&facts, &known).await.unwrap();
		handler.synchronize(&facts, &known).await.unwrap();

		let rows: Vec<(String, String)> = sqlx::query_as(
			r#"
				SELECT filing_accession_number, CAST(net_income AS CHAR)
				FROM filing_net_income
				WHERE filing_accession_number LIKE 'ni-%'
				ORDER BY filing_accession_number
			"#
		).fetch_all(
			db
		).await.unwrap();

		sqlx::query("DELETE FROM asset WHERE id = ?").bind(asset_id).execute(db).await.unwrap();

		let expected: Vec<(String, String)> = [
			("ni-fy", "5.00"),
			("ni-q1", "100.00"),
			("ni-q2", "-40.00"),
			("ni-q3", "25.00"),
		].map(|(a, v)| (a.to_string(), v.to_string())).into();

		assert_eq!(rows, expected, "the 10-K is stored as Q4, a loss stays negative, and nothing is duplicated");
	}
}
