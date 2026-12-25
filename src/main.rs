mod logger;
mod api;
mod database;
mod database_schema;
mod handler;
mod schema;
mod stock;

use std::env;
use std::error::Error;
use std::sync::Arc;

use chrono::Local;
use clap::Parser;
use dotenvy::dotenv;
use tokio::net::TcpListener;
use tokio::signal::unix::{ signal, SignalKind };
use tokio::time::sleep;

use crate::api::ApiState;
use crate::database::database_connection::DatabaseConnection;
use crate::handler::api::handler_api_service_asset::HandlerApiServiceAsset;
use crate::handler::data::handler_security_estimated_earnings::HandlerSecurityEstimatedEarnings;
use crate::handler::{ HandlerDatabaseSecuritySynchronizer, HandlerTime };

type AppResult<T> = Result<T, Box<dyn Error>>;


#[derive(Parser)]
#[command(author, version, about, long_about = None)]
struct Args
{
	/// Skip the startup synchronization and wait for the next 4am run
	#[arg(long, conflicts_with = "once")]
	skip_run_immediately: bool,

	/// Run a single synchronization and exit (for cron / systemd timers)
	#[arg(long)]
	once: bool,

	/// Fetch only the earnings estimates for the securities already in the database, then exit
	#[arg(long, conflicts_with_all = ["once", "skip_run_immediately"])]
	estimates_only: bool,
}


// Entry point: sets up resources, runs the scheduler, and always closes the DB.
#[tokio::main]
async fn main() -> AppResult<()>
{
	dotenv().ok();

	let args = Args::parse();

	log_info!("service-security starting up at {}", Local::now().format("%Y-%m-%d %H:%M:%S"));

	// --once and --estimates-only only sync, so they serve no API and need no key or port
	let lookup_api: Option<(String, TcpListener)> = match args.once || args.estimates_only
	{
		true => None,
		false =>
		{
			let service_key: String = env::var("APP__SERVICE_KEY").map(
				|key| key.trim().to_string()
			).unwrap_or_default();

			if service_key.is_empty()
			{
				return Err("APP__SERVICE_KEY environment variable not set".into());
			}

			let port: String = env::var("PORT").unwrap_or_else(|_| "8080".to_string());

			// [::] so Railway's private network (IPv6) can reach it; 0.0.0.0 on machines without IPv6
			let listener: TcpListener = match TcpListener::bind(format!("[::]:{}", port)).await
			{
				Ok(listener) => listener,
				Err(_) => TcpListener::bind(format!("0.0.0.0:{}", port)).await?,
			};

			log_info!("Lookup API listening on port {}", port);

			Some((service_key, listener))
		}
	};

	let db_connection = Arc::new(DatabaseConnection::new().await?);

	if args.estimates_only
	{
		let result = HandlerSecurityEstimatedEarnings::new(
			db_connection.clone(),
			env::var("API__MASSIVE__KEY").ok(),
			env::var("API__FMP__KEY").ok(),
		).synchronize().await;

		db_connection.pool().close().await;

		return result;
	}

	if let Some((service_key, listener)) = lookup_api
	{
		let service_asset: HandlerApiServiceAsset = HandlerApiServiceAsset::new(
			env::var("APP__SERVICE_ASSET__URL").map_err(|_| "APP__SERVICE_ASSET__URL environment variable not set")?,
			env::var("APP__SERVICE_ASSET__KEY").map_err(|_| "APP__SERVICE_ASSET__KEY environment variable not set")?,
		);

		let state: ApiState = ApiState { db: db_connection.pool().clone(), service_key, service_asset };

		tokio::spawn(
			async move
			{
				if let Err(e) = axum::serve(listener, api::app(state)).await
				{
					log_error!("Lookup API stopped: {}", e);
				}
			}
		);
	}

	let handler_database_security_synchronizer = HandlerDatabaseSecuritySynchronizer::new(db_connection.clone()).await?;

	let result = run(&args, &handler_database_security_synchronizer).await;

	if let Err(e) = &result
	{
		log_error!("Fatal error: {}", e);
	}

	// Cleanup happens exactly once, after a failed run too
	db_connection.pool().close().await;

	result
}

// Runs the optional immediate sync, then the daily 4am loop until a shutdown signal.
async fn run(args: &Args, handler_database_security_synchronizer: &HandlerDatabaseSecuritySynchronizer) -> AppResult<()>
{
	if !args.skip_run_immediately
	{
		log_info!("Running synchronization immediately");

		handler_database_security_synchronizer.synchronize(true).await?;

		log_info!("Immediate execution completed");

		if args.once
		{
			return Ok(());
		}
	}

	let mut sigterm = signal(SignalKind::terminate())?;

	loop
	{
		let delay = HandlerTime::new().calculate_seconds_until_next_4am();
		let delay_seconds = delay.as_secs();

		log_info!(
			"Next execution in {}h {}m {}s",
			delay_seconds / 3600, (delay_seconds % 3600) / 60, delay_seconds % 60
		);

		tokio::select!
		{
			_ = sleep(delay) => {}
			_ = tokio::signal::ctrl_c() =>
			{
				log_info!("Received Ctrl+C, shutting down");
				return Ok(());
			}
			_ = sigterm.recv() =>
			{
				log_info!("Received SIGTERM, shutting down");
				return Ok(());
			}
		}

		match handler_database_security_synchronizer.synchronize(false).await
		{
			Ok(_) => log_info!("Scheduled synchronization completed"),
			Err(e) => log_error!("Scheduled synchronization failed: {} (will retry at next 4am)", e),
		}
	}
}


#[cfg(test)]
mod tests
{
	use super::*;


	#[test]
	fn estimates_only_cannot_be_combined_with_the_other_run_flags()
	{
		assert!(Args::try_parse_from(["service-security", "--estimates-only"]).unwrap().estimates_only);
		assert!(Args::try_parse_from(["service-security", "--estimates-only", "--once"]).is_err());
		assert!(Args::try_parse_from(["service-security", "--estimates-only", "--skip-run-immediately"]).is_err());
	}
}
