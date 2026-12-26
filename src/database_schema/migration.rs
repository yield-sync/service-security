static M0001_INITIAL_TABLES: &[&str] = &[
	r#"
		CREATE TABLE IF NOT EXISTS sec_filing_info (
			table_name VARCHAR(64) NOT NULL,
			column_name VARCHAR(64) NOT NULL,
			taxonomy VARCHAR(16) NOT NULL,
			tag VARCHAR(255) NOT NULL,
			unit VARCHAR(32) NOT NULL,
			PRIMARY KEY (table_name, column_name),
			UNIQUE KEY uq_sec_tag (taxonomy, tag, unit)
		)
	"#,
	r#"
		CREATE TABLE IF NOT EXISTS sec_submission_file_hash (
			id BIGINT UNSIGNED AUTO_INCREMENT PRIMARY KEY,
			submission_file_name VARCHAR(255) NOT NULL UNIQUE,
			hash BINARY(64) NOT NULL
		) ENGINE=InnoDB;
	"#,
	r#"
		CREATE TABLE IF NOT EXISTS security (
			asset_id INT NOT NULL UNIQUE,
			FOREIGN KEY (asset_id) REFERENCES asset(id) ON DELETE CASCADE,

			cik VARCHAR(12) NOT NULL PRIMARY KEY,

			-- SEC Info
			sic VARCHAR(12) NULL DEFAULT NULL,
			ein VARCHAR(12) NULL DEFAULT NULL,
			entity_type VARCHAR(255) NULL DEFAULT NULL,
			ipo_date DATE,

			-- Company Info
			ceo VARCHAR(255) NULL DEFAULT NULL,
			full_time_employees INT NOT NULL DEFAULT 0,
			website VARCHAR(255) NULL DEFAULT NULL,
			phone VARCHAR(255) NULL DEFAULT NULL,
			description TEXT NULL DEFAULT NULL,

			-- -- Business Address
			business_street1 VARCHAR(255) NULL DEFAULT NULL,
			business_street2 VARCHAR(255) NULL DEFAULT NULL,
			business_city VARCHAR(255) NULL DEFAULT NULL,
			business_state VARCHAR(255) NULL DEFAULT NULL,
			business_country VARCHAR(255) NULL DEFAULT NULL,
			business_zip VARCHAR(255) NULL DEFAULT NULL,

			-- -- Mailing Address
			mailing_street1 VARCHAR(255) NULL DEFAULT NULL,
			mailing_street2 VARCHAR(255) NULL DEFAULT NULL,
			mailing_city VARCHAR(255) NULL DEFAULT NULL,
			mailing_state VARCHAR(255) NULL DEFAULT NULL,
			mailing_country VARCHAR(255) NULL DEFAULT NULL,
			mailing_zip VARCHAR(255) NULL DEFAULT NULL,

			-- Internal Info
			price_on_refresh DECIMAL(12, 6) NOT NULL DEFAULT 0,

			-- Indexes
			INDEX idx_cik (cik),
			INDEX idx_asset_id (asset_id),
			INDEX idx_industry (entity_type)
		);
	"#,
	r#"
		CREATE TABLE IF NOT EXISTS security_exchange_ticker (
			security_cik VARCHAR(12) NOT NULL,
			FOREIGN KEY (security_cik) REFERENCES security(cik) ON DELETE CASCADE,

			exchange VARCHAR(10) NOT NULL,

			ticker VARCHAR(10) NOT NULL,

			UNIQUE KEY uniq_exchange_ticker (exchange, ticker)
		);
	"#,
	r#"
		CREATE TABLE IF NOT EXISTS security_estimated_earnings_and_revenue (
			security_cik VARCHAR(12) NOT NULL,
			FOREIGN KEY (security_cik) REFERENCES security(cik) ON DELETE CASCADE,

			report_date DATE NOT NULL,

			eps_estimated DECIMAL(12,6) DEFAULT NULL,

			revenue_estimated BIGINT DEFAULT NULL,

			UNIQUE KEY security_cik_report_date (security_cik, report_date)
		);
	"#,
	r#"
		CREATE TABLE IF NOT EXISTS filing (
			security_cik VARCHAR(12) NOT NULL,
			FOREIGN KEY (security_cik) REFERENCES security(cik) ON DELETE CASCADE,

			accession_number VARCHAR(20) NOT NULL PRIMARY KEY,

			form VARCHAR(32) NOT NULL,

			filing_date DATE NOT NULL,

			report_date DATE NULL,

			acceptance DATETIME NOT NULL,

			-- Indexes
			INDEX idx_filing_form (form),
			INDEX idx_filing_filing_date (filing_date),
			INDEX idx_filing_report_date (report_date),
			INDEX idx_filing_cik_report_date (security_cik, report_date)
		);
	"#,
	r#"
		CREATE TABLE IF NOT EXISTS filing_assets (
			filing_accession_number VARCHAR(20) NOT NULL,
			FOREIGN KEY (filing_accession_number) REFERENCES filing(
				accession_number
			) ON DELETE CASCADE,

			end DATE NOT NULL,

			fp VARCHAR(2) NOT NULL,

			fy VARCHAR(4) NOT NULL,

			val DECIMAL(20,2) NOT NULL,

			-- Constraints
			UNIQUE KEY filing_accession_number_filed_end (
				filing_accession_number,
				end
			),

			INDEX idx_end (end)
		);
	"#,
	r#"
		CREATE TABLE IF NOT EXISTS filing_common_stock_shares_outstanding (
			filing_accession_number VARCHAR(20) NOT NULL PRIMARY KEY,

			FOREIGN KEY (filing_accession_number) REFERENCES filing(
				accession_number
			) ON DELETE CASCADE,

			end DATE NOT NULL,

			fp VARCHAR(2) NOT NULL,

			fy VARCHAR(4) NOT NULL,

			val DECIMAL(20,2) NOT NULL
		);
	"#,
	r#"
		CREATE TABLE IF NOT EXISTS filing_earnings_per_share_basic (
			filing_accession_number VARCHAR(20) NOT NULL PRIMARY KEY,
			FOREIGN KEY (filing_accession_number) REFERENCES filing(
				accession_number
			) ON DELETE CASCADE,

			earnings_per_share DECIMAL(12,6) DEFAULT NULL
		);
	"#,
	r#"
		CREATE TABLE IF NOT EXISTS filing_entity_common_stock_shares_outstanding (
			filing_accession_number VARCHAR(20) NOT NULL PRIMARY KEY,
			FOREIGN KEY (filing_accession_number) REFERENCES filing(
				accession_number
			) ON DELETE CASCADE,

			end DATE NOT NULL,

			fp VARCHAR(2) NOT NULL,

			fy VARCHAR(4) NOT NULL,

			val DECIMAL(20,2) NOT NULL
		);
	"#,
	r#"
		CREATE TABLE IF NOT EXISTS filing_liabilities (
			filing_accession_number VARCHAR(20) NOT NULL,
			FOREIGN KEY (filing_accession_number) REFERENCES filing(
				accession_number
			) ON DELETE CASCADE,

			end DATE NOT NULL,

			fp VARCHAR(2) NOT NULL,

			fy VARCHAR(4) NOT NULL,

			val DECIMAL(20,2) NOT NULL,

			-- Constraints
			UNIQUE KEY filing_accession_number_filed_end (
				filing_accession_number,
				end
			),

			INDEX idx_end (end)
		);
	"#,
	r#"
		CREATE TABLE IF NOT EXISTS filing_revenue_from_contract_with_customer (
			filing_accession_number VARCHAR(20) NOT NULL PRIMARY KEY,
			FOREIGN KEY (filing_accession_number) REFERENCES filing(
				accession_number
			) ON DELETE CASCADE,

			-- Companies usually report one of the two concepts; the other is NULL
			excluding_assessed_tax DECIMAL(20,2) NULL DEFAULT NULL,
			including_assessed_tax DECIMAL(20,2) NULL DEFAULT NULL
		);
	"#,
];

static M0002_MOVE_SEC_PROFILE_TO_SECURITY_PROFILE: &[&str] = &[
	r#"
		CREATE TABLE IF NOT EXISTS security_profile (
			security_cik VARCHAR(12) NOT NULL PRIMARY KEY,
			FOREIGN KEY (security_cik) REFERENCES security(cik) ON DELETE CASCADE,
			sic VARCHAR(12) NULL DEFAULT NULL,
			ein VARCHAR(12) NULL DEFAULT NULL,
			entity_type VARCHAR(255) NULL DEFAULT NULL,
			website VARCHAR(255) NULL DEFAULT NULL,
			phone VARCHAR(255) NULL DEFAULT NULL,
			description TEXT NULL DEFAULT NULL,
			-- Business Address
			business_street1 VARCHAR(255) NULL DEFAULT NULL,
			business_street2 VARCHAR(255) NULL DEFAULT NULL,
			business_city VARCHAR(255) NULL DEFAULT NULL,
			business_state VARCHAR(255) NULL DEFAULT NULL,
			business_country VARCHAR(255) NULL DEFAULT NULL,
			business_zip VARCHAR(255) NULL DEFAULT NULL,
			-- Mailing Address
			mailing_street1 VARCHAR(255) NULL DEFAULT NULL,
			mailing_street2 VARCHAR(255) NULL DEFAULT NULL,
			mailing_city VARCHAR(255) NULL DEFAULT NULL,
			mailing_state VARCHAR(255) NULL DEFAULT NULL,
			mailing_country VARCHAR(255) NULL DEFAULT NULL,
			mailing_zip VARCHAR(255) NULL DEFAULT NULL,
			-- Indexes
			INDEX idx_entity_type (entity_type)
		);
	"#,
	// Keep the profiles already pulled instead of waiting for the next full sync
	r#"
		INSERT INTO security_profile (
			security_cik,
			sic,
			ein,
			entity_type,
			website,
			phone,
			description,
			business_street1,
			business_street2,
			business_city,
			business_state,
			business_country,
			business_zip,
			mailing_street1,
			mailing_street2,
			mailing_city,
			mailing_state,
			mailing_country,
			mailing_zip
		)
		SELECT
			cik,
			sic,
			ein,
			entity_type,
			website,
			phone,
			description,
			business_street1,
			business_street2,
			business_city,
			business_state,
			business_country,
			business_zip,
			mailing_street1,
			mailing_street2,
			mailing_city,
			mailing_state,
			mailing_country,
			mailing_zip
		FROM security
		ON DUPLICATE KEY UPDATE security_cik = VALUES(security_cik)
		;
	"#,
	r#"
		ALTER TABLE security
			DROP COLUMN sic,
			DROP COLUMN ein,
			DROP COLUMN entity_type,
			DROP COLUMN website,
			DROP COLUMN phone,
			DROP COLUMN description,
			DROP COLUMN business_street1,
			DROP COLUMN business_street2,
			DROP COLUMN business_city,
			DROP COLUMN business_state,
			DROP COLUMN business_country,
			DROP COLUMN business_zip,
			DROP COLUMN mailing_street1,
			DROP COLUMN mailing_street2,
			DROP COLUMN mailing_city,
			DROP COLUMN mailing_state,
			DROP COLUMN mailing_country,
			DROP COLUMN mailing_zip
		;
	"#,
];

static M0003_FILING_NET_INCOME: &[&str] = &[
	r#"
		CREATE TABLE IF NOT EXISTS filing_net_income (
			filing_accession_number VARCHAR(20) NOT NULL PRIMARY KEY,
			FOREIGN KEY (filing_accession_number) REFERENCES filing(
				accession_number
			) ON DELETE CASCADE,

			-- Negative for a loss
			net_income DECIMAL(20,2) NOT NULL
		);
	"#,
];

static M0004_MOVE_COMPANY_INFO_TO_SECURITY_PROFILE: &[&str] = &[
	r#"
		ALTER TABLE security_profile
			ADD COLUMN ceo VARCHAR(255) NULL DEFAULT NULL,
			ADD COLUMN full_time_employees INT NULL DEFAULT NULL,
			ADD COLUMN ipo_date DATE NULL DEFAULT NULL
		;
	"#,
	// Keep any values already stored. 0 employees meant unknown.
	r#"
		INSERT INTO security_profile (security_cik, ceo, full_time_employees, ipo_date)
		SELECT cik, ceo, NULLIF(full_time_employees, 0), ipo_date
		FROM security
		WHERE ceo IS NOT NULL OR full_time_employees <> 0 OR ipo_date IS NOT NULL
		ON DUPLICATE KEY UPDATE
			ceo = VALUES(ceo),
			full_time_employees = VALUES(full_time_employees),
			ipo_date = VALUES(ipo_date)
		;
	"#,
	r#"
		ALTER TABLE security
			DROP COLUMN ceo,
			DROP COLUMN full_time_employees,
			DROP COLUMN ipo_date,
			DROP COLUMN price_on_refresh
		;
	"#,
];

static M0005_FILING_OPERATING_CASH_FLOW: &[&str] = &[
	r#"
		CREATE TABLE IF NOT EXISTS filing_operating_cash_flow (
			filing_accession_number VARCHAR(20) NOT NULL PRIMARY KEY,
			FOREIGN KEY (filing_accession_number) REFERENCES filing(
				accession_number
			) ON DELETE CASCADE,

			-- Negative when operations used cash
			operating_cash_flow DECIMAL(20,2) NOT NULL
		);
	"#,
];

/**
* Numbered migrations for the tables this service owns. Each runs once and is recorded in
* service_security_schema_migration. Never edit one that has been deployed; add a new one instead.
*/
pub static MIGRATIONS: &[(&str, &[&str])] = &[
	("0001_initial_tables", M0001_INITIAL_TABLES),
	("0002_move_sec_profile_to_security_profile", M0002_MOVE_SEC_PROFILE_TO_SECURITY_PROFILE),
	("0003_filing_net_income", M0003_FILING_NET_INCOME),
	("0004_move_company_info_to_security_profile", M0004_MOVE_COMPANY_INFO_TO_SECURITY_PROFILE),
	("0005_filing_operating_cash_flow", M0005_FILING_OPERATING_CASH_FLOW),
];
