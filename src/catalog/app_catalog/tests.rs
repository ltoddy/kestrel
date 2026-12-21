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
