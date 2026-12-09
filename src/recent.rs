//! The desktop file history shared with OxyStudio.

use crate::private_file;
use std::{
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
};

const MAX_RECENT: usize = 12;

fn history_path() -> Option<PathBuf> {
    dirs::data_local_dir()
        .filter(|path| path.is_absolute())
        .map(|path| path.join("OxyConvert/recent.json"))
}

pub(crate) fn load() -> Vec<PathBuf> {
    history_path().map_or_else(Vec::new, |path| read(&path))
}

fn read(path: &Path) -> Vec<PathBuf> {
    let mut bytes = Vec::new();
    if File::open(path)
        .and_then(|file| file.take(1024 * 1024).read_to_end(&mut bytes))
        .is_err()
    {
        return Vec::new();
    }
    let mut files: Vec<PathBuf> = serde_json::from_slice(&bytes).unwrap_or_default();
    files.retain(|path| path.is_absolute());
    files.truncate(MAX_RECENT);
    files
}

pub(crate) fn remember(file: &Path) -> io::Result<()> {
    if let Some(path) = history_path() {
        let file = std::path::absolute(file)?;
        if file.is_file() && file.to_str().is_some() {
            remember_at(&path, &file)?;
        }
    }
    Ok(())
}

fn remember_at(history: &Path, file: &Path) -> io::Result<()> {
    if let Some(parent) = history.parent() {
        fs::create_dir_all(parent)?;
    }
    let _lock = private_file::lock(history)?;
    let mut files = read(history);
    if files.first().is_some_and(|first| first == file) {
        return Ok(());
    }
    files.retain(|path| path != file);
    files.insert(0, file.to_owned());
    files.truncate(MAX_RECENT);
    private_file::write(history, &serde_json::to_vec(&files)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_keeps_the_newest_open_first_without_duplicates() {
        let folder =
            std::env::temp_dir().join(format!("oxyconvert-recent-test-{}", std::process::id()));
        let history = folder.join("recent.json");
        let first = folder.join("A script.txt");
        let second = folder.join("Example.oxyaddon");
        for path in [&first, &second, &first] {
            remember_at(&history, path).unwrap();
        }
        assert_eq!(read(&history), [first, second]);
        fs::remove_dir_all(folder).unwrap();
    }
}
