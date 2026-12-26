use chrono::NaiveDate;
use serde_json::Value;
use std::path::PathBuf;
use zip::ZipArchive;

use std::fs::{ File };

use crate::schema::{
	Assets,
	Companyfacts,
	CommonStockSharesOutstanding,
	DurationFact,
	EntityCommonStockSharesOutstanding,
	Liabilities,
};


pub struct HandlerFileCompanyfactsZip
{
	archive: ZipArchive<File>,
}


impl HandlerFileCompanyfactsZip
{
	fn extract_assets(&mut self, json_submission: &Value) -> Result<Vec<Assets>, Box<dyn std::error::Error>>
	{
		let assets: Vec<Assets> = json_submission.get(
			"facts"
		).and_then(
			|v| v.get("us-gaap")
		).and_then(
			|v| v.get("Assets")
		).and_then(
			|v| v.get("units")
		).and_then(
			|v| v.get("USD")
		).and_then(
			|v| v.as_array()
		).filter(
			|arr| !arr.is_empty()
		).map(
			|arr| {
				arr.iter().filter_map(|item| {
					Some(
						Assets
						{
							filing_accession_number: item.get("accn")?.as_str()?.to_owned(),
							end: item.get("end")?.as_str()?.to_owned(),
							fp: item.get("fp")?.as_str()?.to_owned(),
							fy: item.get("fy")?.as_i64()?,
							val: item.get("val")?.as_i64()?,
						}
					)
				}).collect()
			}
		).unwrap_or_default();

		Ok(assets)
	}

	fn extract_common_stock_shares_outstanding(
		&mut self,
		json_submission: &Value
	) -> Result<Vec<CommonStockSharesOutstanding>, Box<dyn std::error::Error>>
	{
		let common_stock_shares_outstanding: Vec<CommonStockSharesOutstanding> = json_submission.get(
			"facts"
		).and_then(
			|v| v.get("us-gaap")
		).and_then(
			|v| v.get("CommonStockSharesOutstanding")
		).and_then(
			|v| v.get("units")
		).and_then(
			|v| v.get("shares")
		).and_then(
			|v| v.as_array()
		).filter(
			|arr| !arr.is_empty()
		).map(
			|arr| {
				arr.iter().filter_map(|item| {
					Some(
						CommonStockSharesOutstanding
						{
							filing_accession_number: item.get("accn")?.as_str()?.to_owned(),
							end: item.get("end")?.as_str()?.to_owned(),
							fp: item.get("fp")?.as_str()?.to_owned(),
							fy: item.get("fy")?.as_i64()?,
							val: item.get("val")?.as_i64()?,
						}
					)
				}).collect()
			}
		).unwrap_or_default();

		Ok(common_stock_shares_outstanding)
	}

	fn extract_entity_common_stock_shares_outstanding(
		&mut self,
		json_submission: &Value
	) -> Result<Vec<EntityCommonStockSharesOutstanding>, Box<dyn std::error::Error>>
	{
		let entity_common_stock_shares_outstanding: Vec<EntityCommonStockSharesOutstanding> = json_submission.get(
			"facts"
		).and_then(
			|v| v.get("dei")
		).and_then(
			|v| v.get("EntityCommonStockSharesOutstanding")
		).and_then(
			|v| v.get("units")
		).and_then(
			|v| v.get("shares")
		).and_then(
			|v| v.as_array()
		).filter(
			|arr| !arr.is_empty()
		).map(
			|arr| {
				arr.iter().filter_map(|item| {
					Some(
						EntityCommonStockSharesOutstanding
						{
							filing_accession_number: item.get("accn")?.as_str()?.to_owned(),
							end: item.get("end")?.as_str()?.to_owned(),
							fp: item.get("fp")?.as_str()?.to_owned(),
							fy: item.get("fy")?.as_i64()?,
							val: item.get("val")?.as_i64()?,
						}
					)
				}).collect()
			}
		).unwrap_or_default();

		Ok(entity_common_stock_shares_outstanding)
	}


	fn extract_liabilities(&mut self, json_submission: &Value) -> Result<Vec<Liabilities>, Box<dyn std::error::Error>>
	{
		let liabilities: Vec<Liabilities> = json_submission.get(
			"facts"
		).and_then(
			|v| v.get("us-gaap")
		).and_then(
			|v| v.get("Liabilities")
		).and_then(
			|v| v.get("units")
		).and_then(
			|v| v.get("USD")
		).and_then(
			|v| v.as_array()
		).filter(
			|arr| !arr.is_empty()
		).map(
			|arr| {
				arr.iter().filter_map(|item| {
					Some(
						Liabilities
						{
							filing_accession_number: item.get("accn")?.as_str()?.to_owned(),
							end: item.get("end")?.as_str()?.to_owned(),
							fp: item.get("fp")?.as_str()?.to_owned(),
							fy: item.get("fy")?.as_i64()?,
							val: item.get("val")?.as_i64()?,
						}
					)
				}).collect()
			}
		).unwrap_or_default();

		Ok(liabilities)
	}

	/**
	* Facts reported over a period (with a `start`), e.g. facts.us-gaap.EarningsPerShareBasic.units["USD/shares"].
	* Instant facts and entries missing a field are skipped.
	*/
	fn extract_duration_facts(json_submission: &Value, taxonomy: &str, concept: &str, unit: &str) -> Vec<DurationFact>
	{
		let date = |item: &Value, key: &str| -> Option<NaiveDate>
		{
			NaiveDate::parse_from_str(item.get(key)?.as_str()?, "%Y-%m-%d").ok()
		};

		json_submission.get(
			"facts"
		).and_then(
			|v| v.get(taxonomy)
		).and_then(
			|v| v.get(concept)
		).and_then(
			|v| v.get("units")
		).and_then(
			|v| v.get(unit)
		).and_then(
			|v| v.as_array()
		).map(
			|arr| {
				arr.iter().filter_map(|item| {
					Some(
						DurationFact
						{
							filing_accession_number: item.get("accn")?.as_str()?.to_owned(),
							start: date(item, "start")?,
							end: date(item, "end")?,
							val: item.get("val")?.as_f64()?,
						}
					)
				}).collect()
			}
		).unwrap_or_default()
	}


	pub fn new(path: PathBuf) -> Result<Self, Box<dyn std::error::Error>>
	{
		let file = File::open(&path)?;

		let archive = ZipArchive::new(file)?;

		Ok(Self { archive, })
	}

	/**
	* Load JSON from a file inside companyfacts.zip
	*/
	pub fn load_json_from_file(&mut self, file_name: &str,) -> Result<Value, Box<dyn std::error::Error>>
	{
		// ZipArchive requires mutable access because reading advances internal cursor
		let mut zipped_file = self.archive.by_name(file_name)?;

		if zipped_file.is_dir()
		{
			return Err(format!("{} is a directory", file_name).into());
		}

		// Deserialize directly from the file reader (streaming)
		let value: Value = serde_json::from_reader(&mut zipped_file)?;

		Ok(value)
	}

	pub fn extract_data(&mut self, file_name: &str) -> Result<Companyfacts, Box<dyn std::error::Error>>
	{
		let json_submission: Value = self.load_json_from_file(file_name)?;

		let assets: Vec<Assets> = self.extract_assets(&json_submission)?;

		let common_stock_shares_outstanding: Vec<
			CommonStockSharesOutstanding
		> = self.extract_common_stock_shares_outstanding(
			&json_submission
		)?;

		let entity_common_stock_shares_outstanding: Vec<
			EntityCommonStockSharesOutstanding
		> = self.extract_entity_common_stock_shares_outstanding(
			&json_submission
		)?;

		let liabilities: Vec<Liabilities> = self.extract_liabilities(&json_submission)?;

		let earnings_per_share_basic: Vec<DurationFact> = Self::extract_duration_facts(
			&json_submission,
			"us-gaap",
			"EarningsPerShareBasic",
			"USD/shares",
		);

		let net_income: Vec<DurationFact> = Self::extract_duration_facts(
			&json_submission,
			"us-gaap",
			"NetIncomeLoss",
			"USD",
		);

		let operating_cash_flow: Vec<DurationFact> = Self::extract_duration_facts(
			&json_submission,
			"us-gaap",
			"NetCashProvidedByUsedInOperatingActivities",
			"USD",
		);

		let revenue_excluding_assessed_tax: Vec<DurationFact> = Self::extract_duration_facts(
			&json_submission,
			"us-gaap",
			"RevenueFromContractWithCustomerExcludingAssessedTax",
			"USD",
		);

		let revenue_including_assessed_tax: Vec<DurationFact> = Self::extract_duration_facts(
			&json_submission,
			"us-gaap",
			"RevenueFromContractWithCustomerIncludingAssessedTax",
			"USD",
		);

		Ok(
			Companyfacts {
				assets,
				common_stock_shares_outstanding,
				entity_common_stock_shares_outstanding,
				liabilities,
				earnings_per_share_basic,
				net_income,
				operating_cash_flow,
				revenue_excluding_assessed_tax,
				revenue_including_assessed_tax,
			}
		)
	}

	pub fn file_exists(&mut self, file_name: &str) -> bool
	{
		self.archive.by_name(file_name).is_ok()
	}
}


#[cfg(test)]
mod tests
{
	use std::io::Write;

	use zip::write::FileOptions;
	use zip::ZipWriter;

	use super::*;


	#[test]
	fn extract_data_reads_net_income()
	{
		let path: PathBuf = std::env::temp_dir().join(format!("companyfacts_net_income_{}.zip", std::process::id()));

		let mut writer: ZipWriter<File> = ZipWriter::new(File::create(&path).unwrap());

		writer.start_file("CIK0000000001.json", FileOptions::default()).unwrap();
		writer.write_all(
			br#"{"facts": {"us-gaap": {"NetIncomeLoss": {"units": {"USD": [
				{"accn": "a", "start": "2025-01-01", "end": "2025-03-31", "val": -1250000}
			]}}}}}"#
		).unwrap();
		writer.finish().unwrap();

		let companyfacts: Companyfacts = HandlerFileCompanyfactsZip::new(path.clone()).unwrap().extract_data(
			"CIK0000000001.json"
		).unwrap();

		std::fs::remove_file(&path).unwrap();

		assert_eq!(companyfacts.net_income.len(), 1);
		assert_eq!(companyfacts.net_income[0].filing_accession_number, "a");
		assert_eq!(companyfacts.net_income[0].val, -1250000.0, "a loss stays negative");
	}
}
