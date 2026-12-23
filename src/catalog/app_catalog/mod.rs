use std::collections::{BTreeMap, HashSet};
use std::os::darwin::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::{env, fs, io};

use crate::catalog::InstalledApp;

#[derive(Clone, Debug)]
pub struct AppCatalog {
    roots: Vec<PathBuf>,
}

impl AppCatalog {
    fn new(roots: Vec<PathBuf>) -> Self {
        Self { roots }
    }

    pub fn system() -> Self {
        let mut roots = vec![
            PathBuf::from("/Applications"),
            PathBuf::from("/System/Applications"),
            PathBuf::from("/System/Cryptexes/App/System/Applications/Safari.app"),
            PathBuf::from("/System/Library/CoreServices/Finder.app"),
            PathBuf::from("/System/Library/CoreServices/Applications/Archive Utility.app"),
        ];
        if let Some(home) = env::home_dir().filter(|home| home.is_absolute()) {
            roots.push(home.join("Applications"));
        }
        Self::new(roots)
    }

    pub fn scan(&self) -> io::Result<Vec<InstalledApp>> {
        let mut bundles = BTreeMap::new();
        let mut read_any = false;
        let mut first_error = None;
        for root in &self.roots {
            match collect_bundles(root, &mut bundles) {
                Ok(()) => read_any = true,
                Err(error) => {
                    first_error.get_or_insert(error);
                },
            }
        }
        if !read_any && let Some(error) = first_error {
            return Err(error);
        }

        let mut seen = HashSet::new();
        let mut apps = Vec::new();
        for (path, bundle) in &bundles {
            if seen.insert(bundle)
                && let Some(app) = InstalledApp::from_bundle(path, bundle)
            {
                apps.push(app);
            }
        }
        apps.sort_by_cached_key(|app| app.name().to_lowercase());
        Ok(apps)
    }
}

fn collect_bundles(
    path: impl AsRef<Path>,
    bundles: &mut BTreeMap<PathBuf, PathBuf>,
) -> io::Result<()> {
    let path = path.as_ref();
    let metadata = path.symlink_metadata()?;
    if is_hidden(path, &metadata) {
        return Ok(());
    }
    if has_app_extension(path) {
        if metadata.is_dir() || metadata.is_symlink() {
            let bundle = path.canonicalize()?;
            if metadata.is_symlink() {
                let target = bundle.metadata()?;
                if !target.is_dir() || !has_app_extension(&bundle) || is_hidden(&bundle, &target) {
                    return Ok(());
                }
            }
            bundles.insert(path.to_owned(), bundle);
        }
    } else if metadata.is_dir() {
        for entry in fs::read_dir(path)?.flatten() {
            let _ = collect_bundles(entry.path(), bundles);
        }
    }
    Ok(())
}

fn has_app_extension(path: impl AsRef<Path>) -> bool {
    path.as_ref().extension().is_some_and(|extension| extension.eq_ignore_ascii_case("app"))
}

fn is_hidden(path: impl AsRef<Path>, metadata: &fs::Metadata) -> bool {
    const UF_HIDDEN: u32 = 0x8000;
    metadata.st_flags() & UF_HIDDEN != 0
        || path.as_ref().file_name().is_some_and(|name| name.as_encoded_bytes().starts_with(b"."))
}

#[cfg(test)]
mod tests;
