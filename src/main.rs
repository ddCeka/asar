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
    #[command(visible_alias = "p")]
    Pack { dir: PathBuf, dest: PathBuf },

    /// list files of asar archive
    #[command(visible_aliases = ["l", "ls"])]
    List { archive: PathBuf },

    /// extract one file from archive
    #[command(visible_alias = "ef")]
    ExtractFile { archive: PathBuf, file: PathBuf },

    /// extract archive
    #[command(visible_alias = "e")]
    Extract { archive: PathBuf, dest: PathBuf },
}

fn main() -> Result<(), asar::Error> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Pack { dir, dest } => {
            asar::pack(&dir, &dest)?;
        }
        Commands::List { archive } => {
            for entry in asar::list(&archive)? {
                println!("{}", entry.display());
            }
        }
        Commands::ExtractFile { archive, file } => {
            asar::extract_file(&archive, &file)?;
        }
        Commands::Extract { archive, dest } => {
            asar::extract(&archive, &dest)?;
        }
    }

    Ok(())
}
