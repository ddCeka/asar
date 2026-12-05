use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "asar", version, about, arg_required_else_help = true)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// create asar archive
    #[command(alias = "p")]
    Pack { dir: PathBuf, dest: Option<PathBuf> },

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
        /// Keep the source .asar archive after extracting
        #[arg(short, long)]
        keep: bool,
    },
}

fn main() -> Result<(), asar::Error> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Pack { dir, dest } => {
            asar::pack(&dir, dest.as_deref())?;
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
            asar::extract_file(&archive, &file, dest.as_deref())?;
        }
        Commands::Extract {
            archive,
            dest,
            keep,
        } => {
            asar::extract(&archive, dest.as_deref(), keep)?;
        }
    }

    Ok(())
}
