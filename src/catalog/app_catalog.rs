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

fn collect_bundles(path: &Path, bundles: &mut BTreeMap<PathBuf, PathBuf>) -> io::Result<()> {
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
            let _ = collect_bundles(&entry.path(), bundles);
        }
    }
    Ok(())
}

fn has_app_extension(path: &Path) -> bool {
    path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("app"))
}

fn is_hidden(path: &Path, metadata: &fs::Metadata) -> bool {
    const UF_HIDDEN: u32 = 0x8000;
    metadata.st_flags() & UF_HIDDEN != 0
        || path.file_name().is_some_and(|name| name.as_encoded_bytes().starts_with(b"."))
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;
    use std::{fs, io};

    use tempfile::tempdir;

    use crate::catalog::AppCatalog;

    #[test]
    fn scan_finds_visible_bundles_but_does_not_descend_into_them() -> io::Result<()> {
        let temp = tempdir()?;
        let root = temp.path().join("Applications");
        let alpha = root.join("Utilities/alpha.ApP");
        let zebra = root.join("Zebra.app");
        fs::create_dir_all(alpha.join("Contents/Helper.app"))?;
        fs::create_dir_all(&zebra)?;
        fs::create_dir_all(root.join(".cache/Hidden.app"))?;
        fs::create_dir_all(root.join(".Secret.app"))?;
        fs::write(root.join("NotABundle.app"), b"")?;

        let apps = AppCatalog::new(vec![root]).scan()?;
        let paths: Vec<_> = apps.iter().map(|app| app.path()).collect();
        assert_eq!(paths, [alpha, zebra]);
        Ok(())
    }

    #[test]
    fn scan_lists_alias_target_once_and_indexes_both_names() -> io::Result<()> {
        let temp = tempdir()?;
        let root = temp.path().join("Applications");
        let bundle = root.join("Original App.app");
        let alias = root.join("Alias Name.app");
        fs::create_dir_all(&bundle)?;
        symlink(&bundle, &alias)?;

        let apps = AppCatalog::new(vec![root]).scan()?;
        assert_eq!(apps.len(), 1);
        let app = &apps[0];
        assert_eq!(app.path(), alias);
        for keyword in ["original app", "oa", "alias name", "an"] {
            assert!(app.keywords().iter().any(|key| key == keyword), "missing {keyword}");
        }
        Ok(())
    }

    #[test]
    fn scan_skips_broken_links_and_links_to_non_bundles() -> io::Result<()> {
        let temp = tempdir()?;
        let root = temp.path().join("Applications");
        fs::create_dir(&root)?;
        symlink(root.join("missing"), root.join("Broken.app"))?;
        symlink(&root, root.join("NotABundle.app"))?;

        assert!(AppCatalog::new(vec![root]).scan()?.is_empty());
        Ok(())
    }

    #[test]
    fn scan_returns_matches_even_when_another_root_is_missing() -> io::Result<()> {
        let temp = tempdir()?;
        let bundle = temp.path().join("Calendar.app");
        fs::create_dir(&bundle)?;

        let apps = AppCatalog::new(vec![temp.path().join("missing"), bundle.clone()]).scan()?;
        let paths: Vec<_> = apps.iter().map(|app| app.path()).collect();
        assert_eq!(paths, [bundle]);
        Ok(())
    }

    #[test]
    fn scan_reports_not_found_when_no_root_can_be_read() -> io::Result<()> {
        let temp = tempdir()?;
        let result = AppCatalog::new(vec![temp.path().join("missing")]).scan();

        assert_eq!(result.expect_err("missing root must fail").kind(), io::ErrorKind::NotFound);
        Ok(())
    }
}
