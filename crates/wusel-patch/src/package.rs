// SPDX-License-Identifier: GPL-3.0-or-later

//! What is in a package: a `.zip` or a `.tar.gz`.

use anyhow::{Context, Result, bail, ensure};
use flate2::read::MultiGzDecoder;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;
use zip::ZipArchive;

/// The new package as one `.tar`. That of a `.tar.gz` is there already; for a `.zip` it is made.
pub fn as_tar(package: &Path) -> Result<Vec<u8>> {
    if is_zip(package) { tar_of_zip(package) } else { unzipped(package) }
}

/// The files of a package with at least so many bytes, by their paths without the folder that
/// everything in it lies in.
pub fn large_files(package: &Path, least: usize) -> Result<Vec<(String, Vec<u8>)>> {
    let (mut names, mut files) = (Vec::new(), Vec::new());
    let mut tar = tar::Archive::new(std::io::Cursor::new(as_tar(package)?));
    for entry in tar.entries()? {
        let mut entry = entry?;
        let name = String::from_utf8(entry.path_bytes().into_owned())?;
        names.push(name.clone());
        if entry.header().entry_type().is_file() && entry.size() >= least as u64 {
            let mut data = Vec::new();
            entry.read_to_end(&mut data)?;
            files.push((name, data));
        }
    }
    if let Some(top) = names.first().and_then(|n| Some(format!("{}/", n.split('/').next()?)))
        && names.iter().all(|n| n.starts_with(&top))
    {
        files.iter_mut().for_each(|f| _ = f.0.drain(..top.len()));
    }
    Ok(files)
}

fn is_zip(package: &Path) -> bool {
    package.extension().is_some_and(|e| e == "zip")
}

fn unzipped(package: &Path) -> Result<Vec<u8>> {
    let mut all = Vec::new();
    MultiGzDecoder::new(BufReader::new(File::open(package)?)).read_to_end(&mut all)?;
    Ok(all)
}

fn tar_of_zip(package: &Path) -> Result<Vec<u8>> {
    let mut zip = ZipArchive::new(BufReader::new(File::open(package)?))?;
    let mut tar = tar::Builder::new(Vec::new());
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i)?;
        ensure!(!entry.is_symlink(), "{} is a link", entry.name());
        if entry.enclosed_name().is_none() {
            bail!("a bad path in the package");
        }
        // (some programs on Windows write it the other way round)
        let name = entry.name().replace('\\', "/");
        let is_folder = name.ends_with('/');
        let mut head = tar::Header::new_gnu();
        head.set_entry_type(if is_folder { tar::EntryType::Directory } else { tar::EntryType::Regular });
        head.set_mode(entry.unix_mode().map_or(if is_folder { 0o755 } else { 0o644 }, |m| m & 0o777));
        head.set_mtime(0);
        let mut data = Vec::new();
        entry.read_to_end(&mut data).with_context(|| name.clone())?;
        head.set_size(data.len() as u64);
        tar.append_data(&mut head, name, &data[..])?;
    }
    Ok(tar.into_inner()?)
}
