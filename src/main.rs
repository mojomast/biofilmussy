use anyhow::Result;
use biofilmussy::{analyze, load_plan, render_markdown, sample_plan, write_sample_fixture};
use clap::{Parser, ValueEnum};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, ValueEnum)]
enum OutputFormat {
    Markdown,
    Json,
}

#[derive(Debug, Parser)]
#[command(
    name = "biofilm",
    version,
    about = "Generate microbial surface ecology kitchen hygiene reports"
)]
struct Args {
    /// Directory containing surfaces.json + events.json, or a biofilm-plan.json file
    #[arg(short, long)]
    input: Option<PathBuf>,
    /// Output report path
    #[arg(short, long, default_value = "BIOFILM-REPORT.md")]
    output: PathBuf,
    /// Output format
    #[arg(long, value_enum, default_value_t = OutputFormat::Markdown)]
    format: OutputFormat,
    /// Write sample fixture files to the input directory and exit
    #[arg(long)]
    init_sample: bool,
}

fn main() -> Result<()> {
    let args = Args::parse();
    if args.init_sample {
        let dir = args
            .input
            .clone()
            .unwrap_or_else(|| PathBuf::from(".biofilm"));
        write_sample_fixture(&dir)?;
        println!("Wrote Biofilm sample fixture to {}", dir.display());
        return Ok(());
    }
    let plan = if let Some(input) = args.input.as_deref() {
        load_plan(input)?
    } else {
        sample_plan()
    };
    let report = analyze(&plan);
    match args.format {
        OutputFormat::Markdown => fs::write(&args.output, render_markdown(&report))?,
        OutputFormat::Json => fs::write(&args.output, serde_json::to_string_pretty(&report)?)?,
    }
    println!("Biofilm report written to {}", args.output.display());
    Ok(())
}
