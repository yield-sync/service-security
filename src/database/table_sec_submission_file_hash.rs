use sqlx::{ FromRow, MySqlPool };



#[derive(Debug, FromRow)]
pub struct TableSecSubmissionFileHashRow
{
}

pub struct TableSecSubmissionFileHash
{
	db: MySqlPool,
}

impl TableSecSubmissionFileHash
{
	pub fn new(db: MySqlPool) -> Self
	{
		Self { db }
	}

	pub async fn create_row(&self, submission_file_name: &str, hash: &str,) -> Result<(), Box<dyn std::error::Error>>
	{
		sqlx::query(
			"INSERT INTO sec_submission_file_hash (submission_file_name, hash) VALUES (?, ?) ON DUPLICATE KEY UPDATE hash = VALUES(hash);"
		).bind(
			submission_file_name
		).bind(
			hash
		).execute(
			&self.db
		).await?;

		Ok(())
	}

	pub async fn read_row(
		&self,
		submission_file_name: &str,
		hash: &str,
	) -> Result<Option<TableSecSubmissionFileHashRow>, Box<dyn std::error::Error>>
	{
		let result = sqlx::query_as::<_, TableSecSubmissionFileHashRow>(
			"SELECT * FROM sec_submission_file_hash WHERE submission_file_name = ? AND hash = ?;"
		).bind(
			submission_file_name
		).bind(
			hash
		).fetch_optional(
			&self.db
		).await?;

		Ok(result)
	}
}
