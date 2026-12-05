mod error;
mod util;

pub use error::Error;
use glob::glob;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{self, Read, Seek, SeekFrom},
    path::{Component, Path, PathBuf},
};
use util::{align_size, read_u32, sanitize_archive_path, write_u32};

// ASAR format stores file sizes and offsets bounded by 32-bit pickle integers.
const MAX_SIZE: u64 = u32::MAX as u64;

#[derive(Debug, Default, Serialize, Deserialize)]
struct Header {
    #[serde(default)]
    files: BTreeMap<String, Entry>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(untagged)]
enum Entry {
    Directory {
        files: BTreeMap<String, Entry>,
    },
    File {
        // ASAR spec encodes byte offsets as decimal strings to avoid JS 53-bit float precision loss.
        offset: String,
        size: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unpacked: Option<bool>,
    },
}

/// Returns `(payload_offset, parsed_header)`.
fn read_header(reader: &mut File) -> Result<(u64, Header), Error> {
    let mut header_buffer = [0u8; 16];
    reader.read_exact(&mut header_buffer)?;

    let header_size = read_u32(&header_buffer[4..8]) as u64;
    let json_size = read_u32(&header_buffer[12..16]) as usize;

    let mut json_buffer = vec![0u8; json_size];
    reader.read_exact(&mut json_buffer)?;

    let header: Header = serde_json::from_slice(&json_buffer)?;

    // `header_size` excludes the first two 4-byte Chromium Pickle length fields.
    Ok((header_size + 8, header))
}

fn visit_entries(
    entries: &BTreeMap<String, Entry>,
    base: &Path,
    callback: &mut impl FnMut(&Entry, &Path) -> Result<(), Error>,
) -> Result<(), Error> {
    for (name, entry) in entries {
        let current_path = base.join(name);
        let safe_path = sanitize_archive_path(&current_path)
            .ok_or_else(|| Error::InvalidPath(current_path.clone()))?;

        callback(entry, safe_path)?;

        if let Entry::Directory { files } = entry {
            visit_entries(files, safe_path, callback)?;
        }
    }
    Ok(())
}

/// Resolves either a direct `.asar` path or a root game directory containing `app.asar`.
fn resolve_archive_path(target: &Path) -> PathBuf {
    if target.is_dir() {
        for rel in ["resources/app.asar", "resource/app.asar", "app.asar"] {
            let candidate = target.join(rel);
            if candidate.is_file() {
                return candidate;
            }
        }
    }
    target.to_path_buf()
}

/// Resolves `(source_path, dest_asar_path, skip_existing_asar)` when packing a game directory.
fn resolve_pack_paths(source: &Path, dest: Option<&Path>) -> (PathBuf, PathBuf, Option<PathBuf>) {
    if let Some(d) = dest {
        return (source.to_path_buf(), d.to_path_buf(), None);
    }

    if source.is_dir() {
        for (rel_src, rel_dest) in [
            ("resources/app", "resources/app.asar"),
            ("resource/app", "resource/app.asar"),
            ("resources", "resources/app.asar"),
            ("resource", "resource/app.asar"),
        ] {
            let candidate_src = source.join(rel_src);
            if candidate_src.is_dir() {
                let candidate_dest = source.join(rel_dest);
                // Prevent self-packing when output archive lives inside the source folder.
                let skip = if candidate_dest.starts_with(&candidate_src) {
                    Some(candidate_dest.clone())
                } else {
                    None
                };
                return (candidate_src, candidate_dest, skip);
            }
        }

        let default_dest = source.with_extension("asar");
        let skip = if default_dest.starts_with(source) {
            Some(default_dest.clone())
        } else {
            None
        };
        return (source.to_path_buf(), default_dest, skip);
    }

    (source.to_path_buf(), PathBuf::from("app.asar"), None)
}

/// Lists all relative entry paths inside an asar archive or auto-detected game directory.
pub fn list(archive: impl AsRef<Path>) -> Result<Vec<PathBuf>, Error> {
    let archive_path = resolve_archive_path(archive.as_ref());
    let mut file = File::open(archive_path)?;
    let (_, header) = read_header(&mut file)?;

    let mut entries = Vec::new();
    visit_entries(&header.files, Path::new(""), &mut |_, path| {
        entries.push(path.to_path_buf());
        Ok(())
    })?;

    Ok(entries)
}

/// Packs a directory, game folder, or glob pattern into an asar archive.
pub fn pack<S, D>(source: S, dest: Option<D>, keep: bool, verbose: bool) -> Result<(), Error>
where
    S: AsRef<Path>,
    D: AsRef<Path>,
{
    let (resolved_source, resolved_dest, skip_asar) =
        resolve_pack_paths(source.as_ref(), dest.as_ref().map(AsRef::as_ref));

    let mut header = Header::default();
    let mut files_to_pack = Vec::new();
    let mut offset = 0u64;
    let is_dir_source = resolved_source.is_dir();

    if is_dir_source {
        walk_dir(
            &resolved_source,
            &resolved_source,
            &mut header.files,
            &mut offset,
            &mut files_to_pack,
            skip_asar.as_deref(),
            verbose,
        )?;
    } else if let Some(pattern) = resolved_source.to_str() {
        let matches: Vec<PathBuf> = glob(pattern)?.collect::<Result<_, _>>()?;
        if matches.is_empty() {
            return Err(Error::InvalidSource(resolved_source));
        }

        for entry_path in matches {
            if skip_asar.as_deref() == Some(entry_path.as_path()) {
                continue;
            }
            insert_glob_entry(
                &entry_path,
                &mut header.files,
                &mut offset,
                &mut files_to_pack,
                verbose,
            )?;
        }
    } else {
        return Err(Error::InvalidUtf8Path(resolved_source));
    }

    if let Some(parent) = resolved_dest.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }

    let mut buffer = serde_json::to_vec(&header)?;
    let json_size = buffer.len();
    let aligned_size = align_size(json_size);

    // Prepend Chromium Pickle framing (16 bytes) and zero-pad JSON to 4-byte alignment.
    buffer.resize(16 + aligned_size, 0);
    buffer.copy_within(0..json_size, 16);

    write_u32(&mut buffer[0..4], 4);
    write_u32(&mut buffer[4..8], 8 + aligned_size as u32);
    write_u32(&mut buffer[8..12], 4 + aligned_size as u32);
    write_u32(&mut buffer[12..16], json_size as u32);

    fs::write(&resolved_dest, &buffer)?;

    let mut archive = OpenOptions::new().append(true).open(&resolved_dest)?;
    for file_path in &files_to_pack {
        let mut input = File::open(file_path)?;
        io::copy(&mut input, &mut archive)?;
    }
    drop(archive);

    if !keep {
        clean_packed_source(
            &resolved_source,
            &resolved_dest,
            is_dir_source,
            &files_to_pack,
        )?;
    }

    Ok(())
}

fn clean_packed_source(
    resolved_source: &Path,
    resolved_dest: &Path,
    is_dir_source: bool,
    files_to_pack: &[PathBuf],
) -> Result<(), Error> {
    if is_dir_source {
        if resolved_dest.starts_with(resolved_source) {
            // Preserve the newly written archive when it sits inside `resolved_source`
            // (e.g. `gamename/resource/app.asar`).
            for entry in fs::read_dir(resolved_source)? {
                let entry = entry?;
                let path = entry.path();
                if path == resolved_dest {
                    continue;
                }
                if path.is_dir() {
                    fs::remove_dir_all(path)?;
                } else {
                    fs::remove_file(path)?;
                }
            }
        } else {
            fs::remove_dir_all(resolved_source)?;
        }
    } else {
        for file_path in files_to_pack {
            if file_path.exists() {
                fs::remove_file(file_path)?;
            }
        }
    }
    Ok(())
}

fn walk_dir(
    root_dir: &Path,
    dir: &Path,
    tree: &mut BTreeMap<String, Entry>,
    offset: &mut u64,
    files_to_pack: &mut Vec<PathBuf>,
    skip_asar: Option<&Path>,
    verbose: bool,
) -> Result<(), Error> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if skip_asar == Some(path.as_path()) {
            continue;
        }

        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| Error::InvalidUtf8Path(path.clone()))?;

        let meta = entry.metadata()?;
        if meta.is_file() {
            let size = meta.len();
            if size > MAX_SIZE {
                return Err(Error::FileTooLarge {
                    name,
                    size,
                    max: MAX_SIZE,
                });
            }
            if verbose {
                let rel = path.strip_prefix(root_dir).unwrap_or(&path);
                println!("Packing: {}", rel.display());
            }
            tree.insert(
                name,
                Entry::File {
                    offset: offset.to_string(),
                    size,
                    unpacked: None,
                },
            );
            *offset += size;
            files_to_pack.push(path);
        } else if meta.is_dir() {
            let mut sub_files = BTreeMap::new();
            walk_dir(
                root_dir,
                &path,
                &mut sub_files,
                offset,
                files_to_pack,
                skip_asar,
                verbose,
            )?;
            tree.insert(name, Entry::Directory { files: sub_files });
        }
    }
    Ok(())
}

fn insert_glob_entry(
    entry_path: &Path,
    root: &mut BTreeMap<String, Entry>,
    offset: &mut u64,
    files_to_pack: &mut Vec<PathBuf>,
    verbose: bool,
) -> Result<(), Error> {
    let mut components = Vec::new();
    for comp in entry_path.components() {
        match comp {
            Component::CurDir => continue,
            Component::Normal(os_str) => {
                let s = os_str
                    .to_str()
                    .ok_or_else(|| Error::InvalidUtf8Path(entry_path.to_path_buf()))?;
                components.push(s.to_owned());
            }
            _ => return Err(Error::InvalidPath(entry_path.to_path_buf())),
        }
    }

    let Some((leaf_name, parents)) = components.split_last() else {
        return Ok(());
    };

    // Glob results are not guaranteed to yield parent directories before child files.
    let mut current = root;
    for dir_name in parents {
        let entry = current
            .entry(dir_name.clone())
            .or_insert_with(|| Entry::Directory {
                files: BTreeMap::new(),
            });

        match entry {
            Entry::Directory { files } => current = files,
            Entry::File { .. } => return Err(Error::InvalidPath(entry_path.to_path_buf())),
        }
    }

    let meta = entry_path.metadata()?;
    if meta.is_file() {
        let size = meta.len();
        if size > MAX_SIZE {
            return Err(Error::FileTooLarge {
                name: leaf_name.clone(),
                size,
                max: MAX_SIZE,
            });
        }
        if verbose {
            println!("Packing: {}", entry_path.display());
        }
        current.insert(
            leaf_name.clone(),
            Entry::File {
                offset: offset.to_string(),
                size,
                unpacked: None,
            },
        );
        *offset += size;
        files_to_pack.push(entry_path.to_path_buf());
    } else if meta.is_dir() {
        current
            .entry(leaf_name.clone())
            .or_insert_with(|| Entry::Directory {
                files: BTreeMap::new(),
            });
    }

    Ok(())
}

/// Extracts all packed files from an asar archive into `dest`, or into the archive's parent
/// directory when `archive` is an auto-detected game folder and `dest` is `None`.
pub fn extract<A, D>(archive: A, dest: Option<D>, keep: bool, verbose: bool) -> Result<(), Error>
where
    A: AsRef<Path>,
    D: AsRef<Path>,
{
    let input_path = archive.as_ref();
    let archive_path = resolve_archive_path(input_path);
    let is_auto_detected = input_path.is_dir() && archive_path != input_path;

    let mut file = File::open(&archive_path)?;
    let (payload_offset, header) = read_header(&mut file)?;

    let default_dest;
    let out_dir: &Path = match &dest {
        Some(d) => d.as_ref(),
        None if is_auto_detected => {
            default_dest = archive_path
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| PathBuf::from("."));
            &default_dest
        }
        None => Path::new("."),
    };

    fs::create_dir_all(out_dir)?;

    visit_entries(&header.files, Path::new(""), &mut |entry, rel_path| {
        let target_path = out_dir.join(rel_path);
        match entry {
            Entry::Directory { .. } => {
                fs::create_dir_all(&target_path)?;
            }
            Entry::File {
                offset,
                size,
                unpacked,
            } => {
                // Unpacked entries live in an external `.asar.unpacked` directory, not the archive payload.
                if unpacked.unwrap_or(false) {
                    return Ok(());
                }
                if verbose {
                    println!("Extracting: {}", rel_path.display());
                }
                if let Some(parent) = target_path.parent() {
                    fs::create_dir_all(parent)?;
                }
                let offset_val = offset.parse::<u64>()?;
                file.seek(SeekFrom::Start(payload_offset + offset_val))?;

                let mut out_file = File::create(&target_path)?;
                let mut limited = (&mut file).take(*size);
                io::copy(&mut limited, &mut out_file)?;
            }
        }
        Ok(())
    })?;

    // Release file handle before deleting the source archive (required on Windows).
    drop(file);
    if !keep {
        fs::remove_file(&archive_path)?;
    }

    Ok(())
}

/// Extracts a single file from an asar archive into `dest`, or into the archive's parent
/// directory when `archive` is an auto-detected game folder and `dest` is `None`.
pub fn extract_file<A, F, D>(
    archive: A,
    archive_file_path: F,
    dest: Option<D>,
    verbose: bool,
) -> Result<(), Error>
where
    A: AsRef<Path>,
    F: AsRef<Path>,
    D: AsRef<Path>,
{
    let target_rel = sanitize_archive_path(archive_file_path.as_ref())
        .ok_or_else(|| Error::InvalidPath(archive_file_path.as_ref().to_path_buf()))?;

    let file_name = target_rel
        .file_name()
        .ok_or_else(|| Error::InvalidPath(target_rel.to_path_buf()))?;

    let input_path = archive.as_ref();
    let archive_path = resolve_archive_path(input_path);
    let is_auto_detected = input_path.is_dir() && archive_path != input_path;

    let default_dest;
    let out_dir: &Path = match &dest {
        Some(d) => d.as_ref(),
        None if is_auto_detected => {
            default_dest = archive_path
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| PathBuf::from("."));
            &default_dest
        }
        None => Path::new("."),
    };

    fs::create_dir_all(out_dir)?;
    let out_path = out_dir.join(file_name);

    let mut file = File::open(&archive_path)?;
    let (payload_offset, header) = read_header(&mut file)?;

    let mut extracted = false;
    visit_entries(&header.files, Path::new(""), &mut |entry, rel_path| {
        if rel_path == target_rel
            && let Entry::File { offset, size, .. } = entry
        {
            if verbose {
                println!("Extracting: {}", rel_path.display());
            }
            let offset_val = offset.parse::<u64>()?;
            file.seek(SeekFrom::Start(payload_offset + offset_val))?;

            let mut out_file = File::create(&out_path)?;
            let mut limited = (&mut file).take(*size);
            io::copy(&mut limited, &mut out_file)?;
            extracted = true;
        }
        Ok(())
    })?;

    if !extracted {
        return Err(Error::FileNotFound(target_rel.to_path_buf()));
    }

    Ok(())
}
