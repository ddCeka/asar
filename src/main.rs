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
    Pack {
        dir: PathBuf,
        dest: Option<PathBuf>,
        /// delete unpacked source files after creating the archive
        #[arg(short, long)]
        clean: bool,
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
        /// keep the source .asar archive after extracting
        #[arg(short, long)]
        keep: bool,
    },
}

fn main() -> Result<(), asar::Error> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Pack { dir, dest, clean } => {
            asar::pack(&dir, dest, clean)?;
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
            asar::extract_file(&archive, &file, dest)?;
        }
        Commands::Extract {
            archive,
            dest,
            keep,
        } => {
            asar::extract(&archive, dest, keep)?;
        }
    }

    Ok(())
}
