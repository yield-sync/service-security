use std::collections::{ BTreeMap, HashMap };
use std::ops::RangeInclusive;

use chrono::{ Duration, NaiveDate };

use crate::schema::DurationFact;


/// Length in days of a fiscal quarter, wide enough for 13- and 14-week quarters
const QUARTER_DAYS: RangeInclusive<i64> = 70..=110;

/// Length in days of a fiscal year, wide enough for 52- and 53-week years
const YEAR_DAYS: RangeInclusive<i64> = 340..=390;

/// Slack when deciding whether a quarter falls inside a fiscal year
const YEAR_START_SLACK_DAYS: i64 = 7;

/// A quarter ending this close to the fiscal year end is the fourth quarter, not one of the first three
const Q4_EXCLUSION_DAYS: i64 = 30;


fn days(fact: &DurationFact) -> i64
{
	(fact.end - fact.start).num_days()
}

fn is_quarter(fact: &DurationFact) -> bool
{
	QUARTER_DAYS.contains(&days(fact))
}

fn is_year(fact: &DurationFact) -> bool
{
	YEAR_DAYS.contains(&days(fact))
}


/**
* The quarterly value each filing reports for its own period.
*
* A filing reports several values for one concept: its own quarter, year-to-date totals and prior-year comparatives.
* The filing's own period is the latest `end` among its facts. From the facts that end there:
*
* - a quarter-length fact is used as is (10-Q, and 10-Ks that break out the fourth quarter);
* - otherwise, a year-length fact (a 10-K) becomes the fourth quarter: the year minus the three earlier quarters of
*   that fiscal year. When any of those quarters is unknown, the filing gets no value rather than an annual one, so
*   every stored value covers one quarter.
*
* For EPS the derived fourth quarter is an approximation, since quarterly EPS uses each quarter's share count.
*
* @returns filing accession number -> quarterly value
*/
pub fn quarterly_value_per_filing(facts: &[DurationFact]) -> HashMap<String, f64>
{
	let mut by_filing: BTreeMap<&str, Vec<&DurationFact>> = BTreeMap::new();

	for fact in facts
	{
		by_filing.entry(fact.filing_accession_number.as_str()).or_default().push(fact);
	}

	// Every quarter-length value reported anywhere, by period. A filing's own-period value wins over a comparative.
	let mut quarters: HashMap<(NaiveDate, NaiveDate), f64> = HashMap::new();

	for fact in facts.iter().filter(|f| is_quarter(f))
	{
		quarters.entry((fact.start, fact.end)).or_insert(fact.val);
	}

	let mut values: HashMap<String, f64> = HashMap::new();
	let mut years: Vec<&DurationFact> = Vec::new();

	for (accession_number, filing_facts) in &by_filing
	{
		let Some(period_end) = filing_facts.iter().map(|f| f.end).max() else
		{
			continue;
		};

		let own: Vec<&&DurationFact> = filing_facts.iter().filter(|f| f.end == period_end).collect();

		if let Some(quarter) = own.iter().find(|f| is_quarter(f))
		{
			values.insert(accession_number.to_string(), quarter.val);
			quarters.insert((quarter.start, quarter.end), quarter.val);

			continue;
		}

		if let Some(year) = own.iter().find(|f| is_year(f))
		{
			years.push(year);
		}
	}

	for year in years
	{
		let earliest_start: NaiveDate = year.start - Duration::days(YEAR_START_SLACK_DAYS);
		let latest_end: NaiveDate = year.end - Duration::days(Q4_EXCLUSION_DAYS);

		let earlier_quarters: Vec<f64> = quarters.iter().filter(
			|((start, end), _)| *start >= earliest_start && *end <= latest_end
		).map(
			|(_, val)| *val
		).collect();

		if earlier_quarters.len() != 3
		{
			continue;
		}

		values.insert(year.filing_accession_number.clone(), year.val - earlier_quarters.iter().sum::<f64>());
	}

	values
}

/**
* The quarterly value of each filing for a concept reported year to date, like the cash flow statement: a Q2 10-Q
* reports six months, a Q3 10-Q nine and a 10-K the whole year.
*
* A filing's own period is the latest `end` among its facts, and its year-to-date value is the shortest fact ending
* there (a longer one is a trailing twelve months). A quarter-length one (Q1) is used as is. Otherwise the quarter is
* that value minus the one with the same start that ends a quarter earlier. When that one is unknown, the filing gets
* no value rather than a multi-quarter one.
*
* @returns filing accession number -> quarterly value
*/
pub fn quarterly_value_from_year_to_date(facts: &[DurationFact]) -> HashMap<String, f64>
{
	let mut by_filing: BTreeMap<&str, Vec<&DurationFact>> = BTreeMap::new();

	for fact in facts
	{
		by_filing.entry(fact.filing_accession_number.as_str()).or_default().push(fact);
	}

	let mut own_periods: Vec<&DurationFact> = Vec::new();

	for filing_facts in by_filing.values()
	{
		let Some(period_end) = filing_facts.iter().map(|f| f.end).max() else
		{
			continue;
		};

		let shortest = filing_facts.iter().filter(|f| f.end == period_end).min_by_key(|f| days(f));

		if let Some(fact) = shortest
		{
			own_periods.push(fact);
		}
	}

	let mut values: HashMap<String, f64> = HashMap::new();

	for fact in &own_periods
	{
		if is_quarter(fact)
		{
			values.insert(fact.filing_accession_number.clone(), fact.val);

			continue;
		}

		let is_previous = |other: &&DurationFact|
		{
			(other.start - fact.start).num_days().abs() <= YEAR_START_SLACK_DAYS
				&& QUARTER_DAYS.contains(&(fact.end - other.end).num_days())
		};

		// The earlier filing's own value wins over a comparative repeated in a later one
		let previous = own_periods.iter().copied().find(is_previous).or_else(|| facts.iter().find(is_previous));

		if let Some(previous) = previous
		{
			values.insert(fact.filing_accession_number.clone(), fact.val - previous.val);
		}
	}

	values
}


#[cfg(test)]
mod tests
{
	use super::*;


	fn date(s: &str) -> NaiveDate
	{
		NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
	}

	fn fact(accn: &str, start: &str, end: &str, val: f64) -> DurationFact
	{
		DurationFact { filing_accession_number: accn.to_string(), start: date(start), end: date(end), val }
	}

	fn without_filing(facts: Vec<DurationFact>, accn: &str) -> Vec<DurationFact>
	{
		facts.into_iter().filter(|f| f.filing_accession_number != accn).collect()
	}

	/// Calendar-year company: three 10-Qs and a 10-K, each with year-to-date and prior-year comparatives
	fn calendar_year() -> Vec<DurationFact>
	{
		vec![
			// Q1 10-Q: own quarter and prior-year Q1
			fact("q1", "2024-01-01", "2024-03-31", 10.0),
			fact("q1", "2023-01-01", "2023-03-31", 8.0),
			// Q2 10-Q: own quarter, year to date, prior-year quarter
			fact("q2", "2024-04-01", "2024-06-30", 11.0),
			fact("q2", "2024-01-01", "2024-06-30", 21.0),
			fact("q2", "2023-04-01", "2023-06-30", 9.0),
			// Q3 10-Q
			fact("q3", "2024-07-01", "2024-09-30", 12.0),
			fact("q3", "2024-01-01", "2024-09-30", 33.0),
			// 10-K: annual figures only
			fact("fy", "2024-01-01", "2024-12-31", 46.0),
			fact("fy", "2023-01-01", "2023-12-31", 40.0),
		]
	}


	#[test]
	fn ten_q_uses_its_own_quarter()
	{
		let values = quarterly_value_per_filing(&calendar_year());

		assert_eq!(values.get("q1"), Some(&10.0));
		assert_eq!(values.get("q2"), Some(&11.0));
		assert_eq!(values.get("q3"), Some(&12.0));
	}

	#[test]
	fn ten_k_becomes_fourth_quarter()
	{
		let values = quarterly_value_per_filing(&calendar_year());

		// 46 - (10 + 11 + 12)
		assert_eq!(values.get("fy"), Some(&13.0));
	}

	#[test]
	fn ten_k_without_all_three_quarters_gets_no_value()
	{
		let facts: Vec<DurationFact> = without_filing(calendar_year(), "q2");

		let values = quarterly_value_per_filing(&facts);

		assert_eq!(values.get("fy"), None);
	}

	#[test]
	fn ten_k_with_a_fourth_quarter_fact_uses_it()
	{
		let mut facts: Vec<DurationFact> = calendar_year();

		facts.push(fact("fy", "2024-10-01", "2024-12-31", 14.0));

		let values = quarterly_value_per_filing(&facts);

		assert_eq!(values.get("fy"), Some(&14.0));
	}

	#[test]
	fn comparatives_fill_a_missing_ten_q()
	{
		// No Q2 10-Q in the data, but next year's Q2 10-Q reports 2024 Q2 as its prior-year comparative
		let mut facts: Vec<DurationFact> = without_filing(calendar_year(), "q2");

		facts.push(fact("q2-2025", "2025-04-01", "2025-06-30", 15.0));
		facts.push(fact("q2-2025", "2024-04-01", "2024-06-30", 11.0));

		let values = quarterly_value_per_filing(&facts);

		assert_eq!(values.get("fy"), Some(&13.0));
		assert_eq!(values.get("q2-2025"), Some(&15.0));
	}

	/// Cash flow as filed: every 10-Q and the 10-K report the year so far
	fn year_to_date() -> Vec<DurationFact>
	{
		vec![
			fact("q1", "2024-01-01", "2024-03-31", 10.0),
			fact("q2", "2024-01-01", "2024-06-30", 25.0),
			fact("q2", "2023-01-01", "2023-06-30", 18.0),
			fact("q3", "2024-01-01", "2024-09-30", 20.0),
			fact("fy", "2024-01-01", "2024-12-31", 50.0),
			// A trailing twelve months next to the year to date
			fact("q3", "2023-10-01", "2024-09-30", 99.0),
		]
	}

	#[test]
	fn year_to_date_values_become_quarters()
	{
		let values = quarterly_value_from_year_to_date(&year_to_date());

		assert_eq!(values.get("q1"), Some(&10.0));
		assert_eq!(values.get("q2"), Some(&15.0));
		assert_eq!(values.get("q3"), Some(&-5.0));
		assert_eq!(values.get("fy"), Some(&30.0));
	}

	#[test]
	fn year_to_date_without_the_quarter_before_gets_no_value()
	{
		let values = quarterly_value_from_year_to_date(&without_filing(year_to_date(), "q2"));

		assert_eq!(values.get("q3"), None);
		assert_eq!(values.get("fy"), Some(&30.0));
	}

	#[test]
	fn fifty_three_week_year()
	{
		// Fiscal year ending the last Saturday of September, like Apple
		let facts: Vec<DurationFact> = vec![
			fact("q1", "2022-09-25", "2022-12-31", 1.88),
			fact("q2", "2023-01-01", "2023-04-01", 1.53),
			fact("q3", "2023-04-02", "2023-07-01", 1.27),
			fact("fy", "2022-09-25", "2023-09-30", 6.16),
		];

		let values = quarterly_value_per_filing(&facts);

		assert!((values["fy"] - 1.48).abs() < 1e-9);
	}
}
