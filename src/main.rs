use anyhow::{Context, Result};
use clap::Parser;
use indicatif::{ProgressBar, ProgressStyle};
use rand::rngs::OsRng;
use rand::RngCore;
use std::fs::{self, File, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
use std::path::PathBuf;

/// Securely overwrite files to make them unrecoverable.
#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    /// Files to shred
    #[arg(required = true)]
    files: Vec<PathBuf>,

    /// Overwrite N times instead of the default (3)
    #[arg(short = 'n', long, default_value_t = 3)]
    iterations: usize,

    /// Overwrite and remove the file
    #[arg(short = 'u', long)]
    remove: bool,

    /// Add a final overwrite with zeros to hide shredding
    #[arg(short = 'z', long)]
    zero: bool,

    /// Show progress
    #[arg(short, long)]
    verbose: bool,
}

const BUFFER_SIZE: usize = 64 * 1024; // 64KB buffer

fn main() -> Result<()> {
    let args = Args::parse();

    for path in &args.files {
        if !path.exists() {
            eprintln!("shred: {}: No such file", path.display());
            continue;
        }

        if let Err(e) = shred_file(path, &args) {
            eprintln!("shred: {}: Failed to shred - {}", path.display(), e);
        }
    }

    Ok(())
}

fn shred_file(path: &PathBuf, args: &Args) -> Result<()> {
    // 1. Get file metadata to determine size
    let metadata = fs::metadata(path).context("Failed to read metadata")?;
    let file_len = metadata.len();

    // 2. Open file for writing without truncating
    let mut file = OpenOptions::new()
        .write(true)
        .open(path)
        .context("Failed to open file for writing")?;

    let total_passes = args.iterations + if args.zero { 1 } else { 0 };

    // 3. Perform Random Overwrite Passes
    for i in 1..=args.iterations {
        if args.verbose {
            println!(
                "shred: {}: pass {}/{} (random)...",
                path.display(),
                i,
                total_passes
            );
        }
        fill_file_randomly(&mut file, file_len)?;
        file.sync_data().context("Failed to sync data to disk")?;
    }

    // 4. Optional: Zero Overwrite Pass
    if args.zero {
        if args.verbose {
            println!(
                "shred: {}: pass {}/{} (000000)...",
                path.display(),
                total_passes,
                total_passes
            );
        }
        fill_file_zeros(&mut file, file_len)?;
        file.sync_data().context("Failed to sync data to disk")?;
    }

    // 5. Optional: Remove file
    if args.remove {
        if args.verbose {
            println!("shred: {}: removing", path.display());
        }
        fs::remove_file(path).context("Failed to remove file")?;
    }

    Ok(())
}

fn fill_file_randomly(file: &mut File, len: u64) -> Result<()> {
    file.seek(SeekFrom::Start(0))?;

    let mut rng = OsRng; // Cryptographically secure RNG
    let mut buffer = vec![0u8; BUFFER_SIZE];
    let mut written = 0u64;

    // Add a progress bar for large files
    let pb = ProgressBar::new(len);
    pb.set_style(ProgressStyle::default_bar()
        .template("{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {bytes}/{total_bytes} ({eta})")?
        .progress_chars("#>-"));

    while written < len {
        let remaining = len - written;
        let to_write = std::cmp::min(remaining as usize, BUFFER_SIZE);

        // Fill buffer with random bytes
        rng.fill_bytes(&mut buffer[0..to_write]);

        file.write_all(&buffer[0..to_write])?;
        written += to_write as u64;
        pb.inc(to_write as u64);
    }
    pb.finish_and_clear();
    Ok(())
}

fn fill_file_zeros(file: &mut File, len: u64) -> Result<()> {
    file.seek(SeekFrom::Start(0))?;

    let buffer = vec![0u8; BUFFER_SIZE];
    let mut written = 0u64;

    let pb = ProgressBar::new(len);
    pb.set_style(ProgressStyle::default_bar()
        .template("{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {bytes}/{total_bytes} ({eta})")?
        .progress_chars("#>-"));

    while written < len {
        let remaining = len - written;
        let to_write = std::cmp::min(remaining as usize, BUFFER_SIZE);

        file.write_all(&buffer[0..to_write])?;
        written += to_write as u64;
        pb.inc(to_write as u64);
    }
    pb.finish_and_clear();
    Ok(())
}