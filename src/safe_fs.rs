//! File operations on staff folders that behave the same on Windows and Linux.
//!
//! Every path check that walks components, every canonical path and every
//! move that must not overwrite goes through here, so Windows path forms
//! (drive prefixes, `\\?\` verbatim paths) are handled in one place.

use std::fs;
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};

use sha2::{Digest, Sha256};

/// Like [`fs::canonicalize`], but on Windows returns the familiar `C:\…`
/// form instead of `\\?\C:\…` whenever that form names the same path.
/// Paths that need the verbatim form (very long, reserved names) keep it,
/// so callers must still accept a [`Component::Prefix`].
pub fn canonicalize(path: &Path) -> io::Result<PathBuf> {
    dunce::canonicalize(path)
}

/// Fails if `path` has a `..` component or any existing component of it is a
/// symlink or junction. Components past the first missing one are not checked.
pub fn reject_links_above(path: &Path) -> io::Result<()> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()?.join(path)
    };
    let mut current = PathBuf::new();
    for component in absolute.components() {
        if matches!(component, Component::ParentDir) {
            return Err(io::Error::other("Parent components are not allowed"));
        }
        current.push(component.as_os_str());
        // A Windows drive prefix is not a directory until the root follows.
        // A verbatim prefix (`\\?\C:`) already counts as rooted, but alone it
        // names the volume device, not its root folder.
        if matches!(component, Component::Prefix(_)) || !current.has_root() {
            continue;
        }
        match fs::symlink_metadata(&current) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(io::Error::other("Redirected directory"));
            }
            Ok(_) => (),
            Err(error) if error.kind() == io::ErrorKind::NotFound => break,
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

/// Whether `path` is a directory itself, not a link to one.
pub fn is_real_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| metadata.file_type().is_dir())
}

/// Whether `path` is a regular file itself, not a link to one.
pub fn is_real_file(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| metadata.file_type().is_file())
}

/// Creates `path` if missing (its parent must exist) and checks it is a real
/// directory, not a link.
pub fn ensure_real_dir(path: &Path) -> io::Result<()> {
    match fs::create_dir(path) {
        Ok(()) => (),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => (),
        Err(error) => return Err(error),
    }
    if !is_real_dir(path) {
        return Err(io::Error::other("Redirected or invalid directory"));
    }
    Ok(())
}

/// Resolves `relative` (plain names only) under `root` to a regular file,
/// refusing links on the way. `check_dir` sees each directory passed through.
/// A missing component gives an [`io::ErrorKind::NotFound`] error.
pub fn real_file_under(
    root: &Path,
    relative: &Path,
    mut check_dir: impl FnMut(&Path) -> io::Result<()>,
) -> io::Result<PathBuf> {
    let mut path = root.to_owned();
    for component in relative.components() {
        let Component::Normal(name) = component else {
            return Err(io::Error::other("Invalid photo path"));
        };
        path.push(name);
        let kind = fs::symlink_metadata(&path)?.file_type();
        if kind.is_symlink() {
            return Err(io::Error::other("Redirected photo path"));
        }
        if kind.is_dir() {
            check_dir(&path)?;
        }
    }
    if !fs::symlink_metadata(&path)?.is_file() {
        return Err(io::Error::other("Invalid photo"));
    }
    Ok(path)
}

/// Moves a file by copying and syncing it to a new `destination`, then
/// removing `source`. Never replaces an existing file: an occupied
/// destination fails with [`io::ErrorKind::AlreadyExists`]. Works across
/// drives. On failure the partial copy is removed and `source` is kept.
pub fn move_without_clobber(source: &Path, destination: &Path) -> io::Result<()> {
    let mut source_file = fs::File::open(source)?;
    let mut destination_file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)?;
    let copied = io::copy(&mut source_file, &mut destination_file)
        .and_then(|_| destination_file.flush())
        .and_then(|_| destination_file.sync_all());
    drop(destination_file);
    drop(source_file);
    if let Err(error) = copied.and_then(|_| fs::remove_file(source)) {
        let _ = fs::remove_file(destination);
        return Err(error);
    }
    Ok(())
}

/// Writes `bytes` to a temporary file beside `path` and renames it over
/// `path`, creating the parent folder if needed, so a crash never leaves a
/// half-written file.
pub fn replace_file_atomically(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    fs::write(&tmp, bytes)?;
    fs::rename(&tmp, path)
}

/// The lowercase hex SHA-256 of a file's contents.
pub fn file_hash(path: &Path) -> io::Result<String> {
    let mut file = fs::File::open(path)?;
    let mut hash = Sha256::new();
    io::copy(&mut file, &mut hash)?;
    Ok(format!("{:x}", hash.finalize()))
}

/// Whether `path` is a regular file whose contents hash to `hash`.
pub fn is_real_file_with_hash(path: &Path, hash: &str) -> io::Result<bool> {
    Ok(fs::symlink_metadata(path)?.file_type().is_file() && file_hash(path)? == hash)
}

/// Whether two files hold exactly the same bytes.
pub fn same_bytes(a: &Path, b: &Path) -> io::Result<bool> {
    let (mut a, mut b) = (fs::File::open(a)?, fs::File::open(b)?);
    if a.metadata()?.len() != b.metadata()?.len() {
        return Ok(false);
    }
    let (mut left, mut right) = ([0u8; 16384], [0u8; 16384]);
    loop {
        let n = a.read(&mut left)?;
        if n == 0 {
            return Ok(true);
        }
        b.read_exact(&mut right[..n])?;
        if left[..n] != right[..n] {
            return Ok(false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn move_without_clobber_keeps_an_existing_destination() {
        let temp = tempfile::tempdir().unwrap();
        let (source, destination) = (temp.path().join("a"), temp.path().join("b"));
        fs::write(&source, b"new").unwrap();
        fs::write(&destination, b"old").unwrap();
        let error = move_without_clobber(&source, &destination).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(&source).unwrap(), b"new");
        assert_eq!(fs::read(&destination).unwrap(), b"old");
    }

    #[test]
    fn move_without_clobber_moves_into_a_canonical_folder() {
        let temp = tempfile::tempdir().unwrap();
        let folder = temp.path().join("folder");
        fs::create_dir(&folder).unwrap();
        let source = temp.path().join("photo.jpg");
        fs::write(&source, b"photo").unwrap();
        let destination = canonicalize(&folder).unwrap().join("photo.jpg");
        reject_links_above(&destination).unwrap();
        move_without_clobber(&source, &destination).unwrap();
        assert!(!source.exists());
        assert_eq!(fs::read(folder.join("photo.jpg")).unwrap(), b"photo");
    }

    #[cfg(unix)]
    #[test]
    fn links_are_refused_above_and_under_a_root() {
        let temp = tempfile::tempdir().unwrap();
        let real = temp.path().join("real");
        fs::create_dir(&real).unwrap();
        fs::write(real.join("photo.jpg"), b"photo").unwrap();
        let link = temp.path().join("link");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        assert!(reject_links_above(&link.join("photo.jpg")).is_err());
        assert!(reject_links_above(&real.join("missing/child")).is_ok());
        assert!(real_file_under(temp.path(), Path::new("link/photo.jpg"), |_| Ok(())).is_err());
        assert!(real_file_under(temp.path(), Path::new("real/photo.jpg"), |_| Ok(())).is_ok());
        assert!(!is_real_dir(&link));
        assert!(is_real_dir(&real));
    }

    #[test]
    fn replace_file_atomically_overwrites_and_leaves_no_temporary_file() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("dir/settings.toml");
        replace_file_atomically(&path, b"one").unwrap();
        replace_file_atomically(&path, b"two").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"two");
        assert_eq!(fs::read_dir(temp.path().join("dir")).unwrap().count(), 1);
    }
}
