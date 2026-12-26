/**
* Runs on every start; keeps sec_filing_info matching this file.
*/
pub static SEED: &[&str] = &[
	// SEC filing info: which SEC tag fills which filing table column
	r#"
		INSERT INTO sec_filing_info (
			table_name,
			column_name,
			taxonomy,
			tag,
			unit
		)
		VALUES
			('filing_assets', 'val', 'us-gaap', 'Assets', 'USD'),
			('filing_liabilities', 'val', 'us-gaap', 'Liabilities', 'USD'),
			('filing_common_stock_shares_outstanding', 'val', 'us-gaap', 'CommonStockSharesOutstanding', 'shares'),
			(
				'filing_entity_common_stock_shares_outstanding',
				'val',
				'dei',
				'EntityCommonStockSharesOutstanding',
				'shares'
			),
			('filing_earnings_per_share_basic', 'earnings_per_share', 'us-gaap', 'EarningsPerShareBasic', 'USD/shares'),
			('filing_net_income', 'net_income', 'us-gaap', 'NetIncomeLoss', 'USD'),
			(
				'filing_operating_cash_flow',
				'operating_cash_flow',
				'us-gaap',
				'NetCashProvidedByUsedInOperatingActivities',
				'USD'
			),
			(
				'filing_revenue_from_contract_with_customer',
				'excluding_assessed_tax',
				'us-gaap',
				'RevenueFromContractWithCustomerExcludingAssessedTax',
				'USD'
			),
			(
				'filing_revenue_from_contract_with_customer',
				'including_assessed_tax',
				'us-gaap',
				'RevenueFromContractWithCustomerIncludingAssessedTax',
				'USD'
			)
		ON DUPLICATE KEY UPDATE
			taxonomy = VALUES(taxonomy),
			tag = VALUES(tag),
			unit = VALUES(unit)
	"#,
];
