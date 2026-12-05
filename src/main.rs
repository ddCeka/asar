use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "asar", version, about, arg_required_else_help = true)]
struct Cli {
    /// Print each file as it is processed
    #[arg(short, long, global = true)]
    verbose: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// create asar archive
    #[command(alias = "p")]
    Pack {
        dir: PathBuf,
        dest: Option<PathBuf>,
        /// Keep source files after packing
        #[arg(short, long)]
        keep: bool,
    },

    /// list files of asar archive
    #[command(aliases = ["l", "ls"])]
    List { archive: PathBuf },

    /// extract one file from archive
    #[command(alias = "ef")]
    ExtractFile {
        archive: PathBuf,
        file: PathBuf,
        dest: Option<PathBuf>,
    },

    /// extract archive
    #[command(alias = "e")]
    Extract {
        archive: PathBuf,
        dest: Option<PathBuf>,
        /// Keep the archive file after extraction
        #[arg(short, long)]
        keep: bool,
    },
}

fn main() -> Result<(), asar::Error> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Pack { dir, dest, keep } => {
            asar::pack(&dir, dest, keep, cli.verbose)?;
        }
        Commands::List { archive } => {
            for entry in asar::list(&archive)? {
                println!("{}", entry.display());
            }
        }
        Commands::ExtractFile {
            archive,
            file,
            dest,
        } => {
            asar::extract_file(&archive, &file, dest, cli.verbose)?;
        }
        Commands::Extract {
            archive,
            dest,
            keep,
        } => {
            asar::extract(&archive, dest, keep, cli.verbose)?;
        }
    }

    Ok(())
}
