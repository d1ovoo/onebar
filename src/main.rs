use anyhow::{bail, Result};
use clap::{Args, Parser, Subcommand};
use onebar::convert::{compare, Options};
use onebar::library::{self, Batch};
use onebar::oak::Oak;
use onebar::pack::{self, Choice};
use onebar::produce::Settings;
use onebar::site;
use onebar::source::{Folder, Source};
use std::path::PathBuf;

/// Turns lesson videos into much smaller versions for slow internet and old phones
#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Fetch and convert lessons from Oak National Academy. Needs an API key in the environment
    /// variable OAK_API_KEY
    Oak {
        /// ks1, ks2, ks3 or ks4
        key_stage: String,
        /// For example maths, science, english, physical-education
        subject: String,
        /// Fetch Oak's lesson data again instead of using the copy in <library>/.cache/oak
        #[arg(long)]
        refresh: bool,
        #[command(flatten)]
        many: Many,
    },
    /// Convert lessons collected by hand: one folder per lesson with source.json and source.<ext>
    Folder {
        path: PathBuf,
        #[command(flatten)]
        many: Many,
    },
    /// Add the files for listening without video to lessons that were converted before this existed
    Listen {
        /// Folder with the converted lessons
        #[arg(long, default_value = "lessons")]
        library: PathBuf,
    },
    /// Make the student website from all converted lessons
    Site {
        /// Folder with the converted lessons
        #[arg(long, default_value = "lessons")]
        library: PathBuf,
        /// Folder for the website
        #[arg(long, default_value = "site")]
        out: PathBuf,
    },
    /// Make a folder and a ZIP with chosen lessons, to copy to SD cards, USB sticks and phones.
    /// Everything in it works without internet
    Pack {
        /// Folder with the converted lessons
        #[arg(long, default_value = "lessons")]
        library: PathBuf,
        /// Folder for the finished packs
        #[arg(long, default_value = "packs")]
        out: PathBuf,
        /// Name of the pack [default: made from the chosen lessons]
        #[arg(long)]
        name: Option<String>,
        /// Make only the folder
        #[arg(long)]
        no_zip: bool,
        #[command(flatten)]
        choice: Choice,
    },
    /// Test tool: convert one lesson into A (plain video), B (images + clips) and C (frozen
    /// video), and compare size and quality
    Compare {
        lesson: PathBuf,
        /// Folder for the results [default: out/<lesson name>]
        #[arg(long)]
        out: Option<PathBuf>,
        #[command(flatten)]
        options: Options,
    },
}

#[derive(Args)]
struct Many {
    /// Folder for the converted lessons. Finished ones are never converted twice
    #[arg(long, default_value = "lessons")]
    library: PathBuf,
    /// Lessons to work on at the same time
    #[arg(long, default_value_t = 3)]
    jobs: usize,
    /// Convert at most this many new lessons
    #[arg(long)]
    limit: Option<usize>,
    /// Convert only the lesson with this id. Can be repeated
    #[arg(long)]
    only: Vec<String>,
    /// Only show what there is to do, with an estimate of time and storage
    #[arg(long)]
    dry_run: bool,
    #[command(flatten)]
    settings: Settings,
}

fn convert(source: &dyn Source, many: Many) -> Result<()> {
    let Many { library, jobs, limit, only, dry_run, settings } = many;
    let batch = Batch { jobs, limit, only, dry_run, settings };
    let s = library::run(source, &library, &batch)?;
    if dry_run {
        return Ok(());
    }
    println!(
        "{} converted, {} already done, {} refused, {} failed",
        s.converted, s.already_done, s.refused, s.failed
    );
    if s.failed > 0 {
        let log = library.join(source.name()).join("failures.jsonl");
        bail!("some lessons failed; see {}. Run the same command to try them again", log.display());
    }
    Ok(())
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Oak { key_stage, subject, refresh, many } => {
            let cache = many.library.join(".cache").join("oak");
            convert(&Oak::new(&key_stage, &subject, &cache)?.refresh(refresh), many)
        }
        Command::Folder { path, many } => convert(&Folder::new(&path), many),
        Command::Listen { library } => {
            println!("{} lessons can now be listened to without video", library::add_listening(&library)?);
            Ok(())
        }
        Command::Site { library, out } => {
            let lessons = site::build(&library, &out)?;
            println!("{lessons} lessons. Open {}", out.join("index.html").display());
            Ok(())
        }
        Command::Pack { library, out, name, no_zip, choice } => {
            let p = pack::build(&library, &out, name.as_deref(), &choice, !no_zip)?;
            println!("{} lessons, {:.1} MB. Open {}", p.lessons, p.bytes as f64 / 1e6, p.folder.join("index.html").display());
            if let Some((zip, bytes)) = &p.zip {
                println!("To send it as one file: {} ({:.1} MB)", zip.display(), *bytes as f64 / 1e6);
                if *bytes >= 4 << 30 {
                    println!("Most SD cards and USB sticks (FAT32) cannot hold a file of 4 GB or more: copy the folder instead");
                }
            }
            Ok(())
        }
        Command::Compare { lesson, out, options } => {
            let out = out.unwrap_or_else(|| {
                PathBuf::from("out").join(lesson.file_stem().unwrap_or_default())
            });
            print!("{}", compare(&lesson, &out, &options)?);
            println!("Look at {}", out.join("review.html").display());
            Ok(())
        }
    }
}
