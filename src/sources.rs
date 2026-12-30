//! Read the files a guest package declares as build inputs.
//!
//! Use [`read`] to take the same snapshot for a build and for later verification.
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Component, Path},
};

/// Reads `build-inputs.txt` under `root` and returns file bytes keyed by relative path.
///
/// List one slash-separated path per line, without comments or blank lines.
/// The returned map includes the original list bytes under `build-inputs.txt`,
/// so even a change in the order of the lines is visible. Files outside
/// the list are skipped.
///
/// # Errors
///
/// Returns [`std::io::ErrorKind::InvalidData`] for a non-UTF-8 list,
/// duplicate entries, an entry for the list itself, or a path with empty,
/// `.` or `..` components, backslashes or colons. Entries must resolve to
/// regular files without symlinks below `root`. File access errors propagate.
pub fn read(root: &Path) -> io::Result<BTreeMap<String, Vec<u8>>> {
    const LIST: &str = "build-inputs.txt";
    let invalid = |name: &str| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("invalid plugin build input: {name}"),
        )
    };
    let file = |name: &str| {
        let mut path = root.to_owned();
        for part in name.split('/') {
            if part.contains(['\\', ':'])
                || !matches!(
                    Path::new(part).components().next(),
                    Some(Component::Normal(_))
                )
            {
                return Err(invalid(name));
            }
            path.push(part);
            if fs::symlink_metadata(&path)?.is_symlink() {
                return Err(invalid(name));
            }
        }
        if !path.is_file() {
            return Err(invalid(name));
        }
        fs::read(&path)
    };
    let list = String::from_utf8(file(LIST)?).map_err(|_| invalid(LIST))?;
    let mut files = BTreeMap::new();
    for name in list.lines() {
        if name == LIST || files.contains_key(name) {
            return Err(invalid(name));
        }
        files.insert(name.to_owned(), file(name)?);
    }
    files.insert(LIST.into(), list.into_bytes());
    Ok(files)
}

#[test]
fn inventory_is_explicit_and_contained() -> io::Result<()> {
    let root = Path::new("target").join(format!("inventory-{}", std::process::id()));
    fs::create_dir_all("target")?;
    fs::create_dir(&root)?;
    let list = root.join("build-inputs.txt");
    fs::write(&list, "source")?;
    fs::write(root.join("source"), b"input")?;
    fs::write(root.join("ignored"), b"other")?;
    let inputs = read(&root)?;
    assert_eq!(inputs.len(), 2);
    assert_eq!(inputs["source"], b"input");
    for invalid in ["../source", "build-inputs.txt", "source\nsource", "missing"] {
        fs::write(&list, invalid)?;
        assert!(read(&root).is_err());
    }
    fs::remove_dir_all(root)
}
