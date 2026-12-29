//! Clap argument definitions for the localcas CLI.

use clap::{Args, Parser, Subcommand};

use super::protocol::{DEFAULT_MAX_OUTPUT_BYTES, MIN_MAX_OUTPUT_BYTES};

pub const DEFAULT_BACKEND: &str = "sage";
pub const DEFAULT_TIMEOUT_MS: u64 = 30_000;
pub const MIN_TIMEOUT_MS: u64 = 1;

fn parse_timeout_ms(raw: &str) -> Result<u64, String> {
    let value: u64 = raw
        .parse()
        .map_err(|_| format!("timeout must be a whole number of milliseconds, got `{raw}`"))?;
    if value < MIN_TIMEOUT_MS {
        return Err(format!("timeout must be at least {MIN_TIMEOUT_MS} ms"));
    }
    Ok(value)
}

fn parse_max_output_bytes(raw: &str) -> Result<usize, String> {
    let value: usize = raw
        .parse()
        .map_err(|_| format!("max output bytes must be a whole number of bytes, got `{raw}`"))?;
    if value < MIN_MAX_OUTPUT_BYTES {
        return Err(format!(
            "max output bytes must be at least {MIN_MAX_OUTPUT_BYTES}"
        ));
    }
    Ok(value)
}

/// Top-level localcas CLI. No subcommand is reserved for launching the GUI
/// when the process is invoked with no arguments at all.
#[derive(Debug, Clone, PartialEq, Eq, Parser)]
#[command(
    name = "localcas",
    version,
    about = "Local computer algebra calculator"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Debug, Clone, PartialEq, Eq, Subcommand)]
pub enum Command {
    /// Evaluate one expression with a backend and exit
    Eval(EvalArgs),
    /// List backend availability and capabilities
    Backends(BackendsArgs),
    /// Parse and lower an expression without launching a worker
    Check(CheckArgs),
    /// Run the persistent newline-delimited JSON protocol over stdio
    Serve(ServeArgs),
}

/// Mutually exclusive executable override aliases for a backend manifest.
#[derive(Debug, Clone, Default, PartialEq, Eq, Args)]
pub struct OverrideArgs {
    /// Override the backend interpreter/executable path
    #[arg(long, value_name = "PATH", conflicts_with = "executable")]
    pub python: Option<String>,
    /// Override the backend interpreter/executable path
    #[arg(long, value_name = "PATH")]
    pub executable: Option<String>,
}

impl OverrideArgs {
    pub fn override_exe(&self) -> Option<&str> {
        self.python.as_deref().or(self.executable.as_deref())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Args)]
pub struct EvalArgs {
    /// Expression to parse, lower, and evaluate
    #[arg(value_name = "EXPRESSION", allow_hyphen_values = true)]
    pub expression: String,
    /// Backend manifest id
    #[arg(long, value_name = "ID", default_value = DEFAULT_BACKEND)]
    pub backend: String,
    #[command(flatten)]
    pub overrides: OverrideArgs,
    /// Evaluation timeout in milliseconds
    #[arg(
        long = "timeout-ms",
        value_name = "MS",
        default_value_t = DEFAULT_TIMEOUT_MS,
        value_parser = parse_timeout_ms
    )]
    pub timeout_ms: u64,
    /// Print a JSON envelope to stdout
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Args)]
pub struct BackendsArgs {
    /// Show only one backend manifest id
    #[arg(long, value_name = "ID")]
    pub backend: Option<String>,
    #[command(flatten)]
    pub overrides: OverrideArgs,
    /// Print a JSON envelope to stdout
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Args)]
pub struct ServeArgs {
    /// Explicitly select the stdio protocol transport (required)
    #[arg(long, required = true)]
    pub stdio: bool,
    /// Built-in backend manifest id (sage or sympy)
    #[arg(long, value_name = "ID", default_value = DEFAULT_BACKEND)]
    pub backend: String,
    #[command(flatten)]
    pub overrides: OverrideArgs,
    /// Evaluation timeout in milliseconds
    #[arg(
        long = "timeout-ms",
        value_name = "MS",
        default_value_t = DEFAULT_TIMEOUT_MS,
        value_parser = parse_timeout_ms
    )]
    pub timeout_ms: u64,
    /// Maximum response line length in bytes
    #[arg(
        long = "max-output-bytes",
        value_name = "BYTES",
        default_value_t = DEFAULT_MAX_OUTPUT_BYTES,
        value_parser = parse_max_output_bytes
    )]
    pub max_output_bytes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Args)]
pub struct CheckArgs {
    /// Expression to parse and lower
    #[arg(value_name = "EXPRESSION", allow_hyphen_values = true)]
    pub expression: String,
    /// Backend manifest id
    #[arg(long, value_name = "ID", default_value = DEFAULT_BACKEND)]
    pub backend: String,
    /// Print a JSON envelope to stdout
    #[arg(long)]
    pub json: bool,
}
