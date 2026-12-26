use chrono::NaiveDate;


#[derive(Debug)]
pub struct Assets
{
	pub filing_accession_number: String,
	pub end: String,
	pub fp: String,
	pub fy: i64,
	pub val: i64,
}

#[derive(Debug)]
pub struct CommonStockSharesOutstanding
{
	pub filing_accession_number: String,
	pub end: String,
	pub fp: String,
	pub fy: i64,
	pub val: i64,
}

#[derive(Debug)]
pub struct EntityCommonStockSharesOutstanding
{
	pub filing_accession_number: String,
	pub end: String,
	pub fp: String,
	pub fy: i64,
	pub val: i64,
}

#[derive(Debug)]
pub struct Liabilities
{
	pub filing_accession_number: String,
	pub end: String,
	pub fp: String,
	pub fy: i64,
	pub val: i64,
}

/**
* One value reported over a period (income statement items such as EPS and revenue), as it appears in companyfacts.
* A filing reports several of these per concept: its own period, year-to-date totals and prior-year comparatives.
*/
#[derive(Debug, Clone)]
pub struct DurationFact
{
	pub filing_accession_number: String,
	pub start: NaiveDate,
	pub end: NaiveDate,
	pub val: f64,
}

#[derive(Debug)]
pub struct Companyfacts
{
	pub assets: Vec<Assets>,
	pub common_stock_shares_outstanding: Vec<CommonStockSharesOutstanding>,
	pub entity_common_stock_shares_outstanding: Vec<EntityCommonStockSharesOutstanding>,
	pub liabilities: Vec<Liabilities>,
	/// us-gaap:EarningsPerShareBasic (USD/shares)
	pub earnings_per_share_basic: Vec<DurationFact>,
	/// us-gaap:NetIncomeLoss (USD)
	pub net_income: Vec<DurationFact>,
	/// us-gaap:NetCashProvidedByUsedInOperatingActivities (USD), year to date in 10-Qs
	pub operating_cash_flow: Vec<DurationFact>,
	/// us-gaap:RevenueFromContractWithCustomerExcludingAssessedTax (USD)
	pub revenue_excluding_assessed_tax: Vec<DurationFact>,
	/// us-gaap:RevenueFromContractWithCustomerIncludingAssessedTax (USD)
	pub revenue_including_assessed_tax: Vec<DurationFact>,
}
