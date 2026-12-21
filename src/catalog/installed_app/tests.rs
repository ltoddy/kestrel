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
