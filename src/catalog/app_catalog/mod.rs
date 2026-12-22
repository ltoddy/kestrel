use std::collections::{BTreeMap, HashSet};
use std::os::darwin::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::{env, fs, io};

use objc2::rc::autoreleasepool;
use objc2::runtime::AnyObject;
use objc2_foundation::{NSBundle, NSNumber, NSString, ns_string};

use crate::catalog::InstalledApp;

#[derive(Clone, Debug)]
struct ScanRoot {
    path: PathBuf,
    hide_background: bool,
}

impl ScanRoot {
    fn new(path: impl Into<PathBuf>, hide_background: bool) -> Self {
        Self { path: path.into(), hide_background }
    }
}

#[derive(Clone, Debug)]
pub struct AppCatalog {
    roots: Vec<ScanRoot>,
}

impl AppCatalog {
    fn new(roots: impl IntoIterator<Item: Into<PathBuf>>) -> Self {
        Self { roots: roots.into_iter().map(|path| ScanRoot::new(path, false)).collect() }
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
        let mut catalog = Self::new(roots);
        catalog.roots.push(ScanRoot::new(PathBuf::from("/System/Library/CoreServices"), true));
        catalog
    }

    pub fn scan(&self) -> io::Result<Vec<InstalledApp>> {
        let mut bundles = BTreeMap::new();
        let mut read_any = false;
        let mut first_error = None;
        for root in &self.roots {
            match collect_bundles(&root.path, &mut bundles, root.hide_background) {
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
    hide_background: bool,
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
            if hide_background && is_background_bundle(&bundle) {
                return Ok(());
            }
            bundles.insert(path.to_owned(), bundle);
        }
    } else if metadata.is_dir() {
        for entry in fs::read_dir(path)?.flatten() {
            let _ = collect_bundles(entry.path(), bundles, hide_background);
        }
    }
    Ok(())
}

fn is_background_bundle(bundle: impl AsRef<Path>) -> bool {
    autoreleasepool(|_| {
        let Some(path) = bundle.as_ref().to_str() else {
            return false;
        };
        let path = NSString::from_str(path);
        let Some(bundle) = NSBundle::bundleWithPath(&path) else {
            return false;
        };
        [ns_string!("LSBackgroundOnly"), ns_string!("LSUIElement")].into_iter().any(|key| {
            bundle.objectForInfoDictionaryKey(key).is_some_and(|value| plist_value_is_true(&value))
        })
    })
}

fn plist_value_is_true(value: &AnyObject) -> bool {
    if let Some(number) = value.downcast_ref::<NSNumber>() {
        return number.boolValue();
    }
    value.downcast_ref::<NSString>().is_some_and(|text| {
        matches!(text.to_string().trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes")
    })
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
