use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::AnyObject;
use objc2_foundation::{NSBundle, NSFileManager, NSString, ns_string};

#[derive(Clone, Debug)]
pub struct InstalledApp {
    name: String,
    path: PathBuf,
    keywords: Vec<String>,
}

impl InstalledApp {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn keywords(&self) -> &[String] {
        &self.keywords
    }

    pub fn open(&self) -> io::Result<()> {
        let output = Command::new("/usr/bin/open").arg("-a").arg(&self.path).output()?;
        if output.status.success() {
            Ok(())
        } else {
            Err(io::Error::other(format!(
                "{}: {}",
                output.status,
                String::from_utf8_lossy(&output.stderr).trim()
            )))
        }
    }

    pub fn from_bundle(path: &Path, bundle: &Path) -> Option<Self> {
        let stem = bundle.file_stem()?.to_str()?.trim();
        if stem.is_empty() {
            return None;
        }
        let name = localized_name(bundle, stem).unwrap_or_else(|| stem.to_owned());
        let alias = path.file_stem()?.to_str().unwrap_or(stem);
        let keywords = search_keywords(&[&name, stem, alias]);
        Some(Self { name, path: path.to_owned(), keywords })
    }
}

fn localized_name(bundle: &Path, stem: &str) -> Option<String> {
    autoreleasepool(|_| {
        let path = NSString::from_str(bundle.to_str()?);
        let finder = label(&NSFileManager::defaultManager().displayNameAtPath(&path));
        if finder.as_deref().is_some_and(|name| name != stem) {
            return finder;
        }
        let bundle = NSBundle::bundleWithPath(&path)?;
        let display = ns_string!("CFBundleDisplayName");
        let short = ns_string!("CFBundleName");
        if let Some(localized) = bundle.localizedInfoDictionary() {
            for key in [display, short] {
                if let Some(name) = string_label(localized.objectForKey(key)) {
                    return Some(name);
                }
            }
        }
        string_label(bundle.objectForInfoDictionaryKey(display))
            .or(finder)
            .or_else(|| string_label(bundle.objectForInfoDictionaryKey(short)))
    })
}

fn string_label(value: Option<Retained<AnyObject>>) -> Option<String> {
    label(value?.downcast_ref::<NSString>()?)
}

fn label(value: &NSString) -> Option<String> {
    let text = value.to_string();
    let text = text.trim();
    let name = match text.rsplit_once('.') {
        Some((base, ext)) if ext.eq_ignore_ascii_case("app") => base.trim_end(),
        _ => text,
    };
    (!name.is_empty()).then(|| name.to_owned())
}

fn search_keywords(labels: &[&str]) -> Vec<String> {
    let mut keywords = Vec::new();
    for label in labels {
        let label = label.trim().to_lowercase();
        if label.is_empty() || keywords.contains(&label) {
            continue;
        }
        let initials: String = label
            .split(|c: char| !c.is_alphanumeric())
            .filter_map(|word| word.chars().next())
            .collect();
        keywords.push(label);
        if initials.chars().nth(1).is_some() && !keywords.contains(&initials) {
            keywords.push(initials);
        }
    }
    keywords
}

#[cfg(test)]
mod tests {
    use objc2_foundation::NSString;

    use crate::catalog::installed_app::{label, search_keywords};

    #[test]
    fn keywords_keep_searchable_names_and_distinct_initials() {
        let keywords = search_keywords(&[
            " Visual Studio-Code ",
            "visual studio-code",
            "VSC",
            "  ",
            "工具 箱",
            "日历",
        ]);
        assert_eq!(keywords, ["visual studio-code", "vsc", "工具 箱", "工箱", "日历"]);
    }

    #[test]
    fn display_name_removes_only_a_trailing_app_extension() {
        for (input, expected) in [
            ("  Notes.v2 .ApP  ", Some("Notes.v2")),
            ("Reader.app Beta", Some("Reader.app Beta")),
            ("日历", Some("日历")),
            (" .app ", None),
            ("  ", None),
        ] {
            assert_eq!(label(&NSString::from_str(input)).as_deref(), expected, "{input:?}");
        }
    }
}
