use super::{Version, VersionRange};

fn v(text: &str) -> Version {
    Version::parse(text).unwrap()
}

fn assert_range(range: &str, version: &str, expected: bool) {
    let parsed = VersionRange::parse(range).unwrap_or_else(|| panic!("invalid range {range}"));
    assert_eq!(parsed.test(&v(version)), expected, "{range} test {version}");
}

#[test]
fn parse_version() {
    assert_eq!(v("1"), v("1.0.0"));
    assert_eq!(v("1.2"), v("1.2.0"));
    assert_eq!(v("1.2.3-pre.4+build.5").prerelease, ["pre", "4"]);
    assert_eq!(v("1.2.3+build"), v("1.2.3"));
    for invalid in
        ["", "x", "1.2.3.4", "01.2.3", "1.2-pre", "1.2+build", "1.2.3-01", "1.2.3-", "1.2.3+"]
    {
        assert!(Version::parse(invalid).is_none(), "{invalid}");
    }
}

// Ported from TypeScript's `src/testRunner/unittests/semver.ts`
#[test]
fn compare_version() {
    assert_eq!(v("1.0.0"), v("1.0.0"));
    assert!(v("1.0.0") > v("0.0.0"));
    assert!(v("1.0.0") > v("0.1.0"));
    assert!(v("1.0.0") > v("0.0.1"));
    assert!(v("1.1.0") > v("1.0.0"));
    assert!(v("1.0.1") > v("1.0.0"));
    assert!(v("1.0.0") > v("1.0.0-pre"));
    assert!(v("1.0.0-pre.1") > v("1.0.0-pre"));
    assert!(v("1.0.0-pre.1") < v("1.0.0-pre.2"));
    assert!(v("1.0.0-pre.10") > v("1.0.0-pre.2"));
    assert!(v("1.0.0-pre.a") > v("1.0.0-pre.1"));
    assert!(v("1.0.0-a") < v("1.0.0-b"));
    assert_eq!(v("1.0.0+build"), v("1.0.0"));
    assert!(Version::LATEST > v("99999.0.0"));
}

#[test]
fn compare_large_numeric_prerelease() {
    for (left, right) in [
        ("1.0.0-9007199254740992", "1.0.0-9007199254740993"),
        ("1.0.0-18446744073709551616", "1.0.0-18446744073709551615"),
    ] {
        assert!(v(left).cmp(&v(right)).is_eq());
        assert_eq!(v(left), v(right));
        assert_range(left, right, true);
    }
    assert!(v("1.0.0-9007199254740992.1") < v("1.0.0-9007199254740993.2"));
    assert_eq!(v(&format!("1.0.0-{}", "9".repeat(400))), v(&format!("1.0.0-{}", "8".repeat(400))));
}

#[test]
fn range_parse() {
    for valid in [
        "",
        "*",
        "x",
        "1",
        "1.2",
        "1.2.3",
        "<=5.6",
        ">=3.1.0-0",
        "1 - 2",
        "~1 || ^2",
        "||",
        "1 || ",
    ] {
        assert!(VersionRange::parse(valid).is_some(), "{valid}");
    }
    for invalid in [
        "< 1",
        "1 || || 2",
        "1.2.3.4",
        "01",
        "+5",
        "a",
        "!1",
        "1.2-pre",
        "1.2+build",
        "*.invalid",
        "1.*.invalid",
        "*.01",
        "1 - 2 - 3",
    ] {
        assert!(VersionRange::parse(invalid).is_none(), "{invalid}");
    }
}

#[test]
fn range_wildcard() {
    for range in ["", "*", "x", "X", "* || 1", "<=* ", ">=*"] {
        assert_range(range, "1.0.0", true);
        assert_range(range, "0.0.0-0", true);
    }
    assert_range("<*", "0.0.0", false);
    assert_range(">*", "1.0.0", false);
}

#[test]
fn range_whitespace() {
    for whitespace in ['\t', '\n', ' ', '\u{00a0}', '\u{2028}', '\u{feff}'] {
        assert_range(&format!("{whitespace}>=5.5{whitespace}<6{whitespace}"), "5.5.4", true);
        assert_range(&format!("5{whitespace}-{whitespace}6"), "5.5.4", true);
    }
    assert!(VersionRange::parse(">=5.5\u{0085}<6").is_none());
}

#[test]
fn range_partial() {
    assert_range("1", "1.0.0", true);
    assert_range("1", "1.9.9", true);
    assert_range("1", "2.0.0-0", false);
    assert_range("1", "1.0.0-0", true);
    assert_range("1", "0.9.9", false);
    assert_range("1.2", "1.2.0", true);
    assert_range("1.2", "1.2.9", true);
    assert_range("1.2", "1.3.0", false);
    assert_range("1.2.x", "1.2.5", true);
    assert_range("1.2.3", "1.2.3", true);
    assert_range("1.2.3", "1.2.4", false);
    assert_range("=1.2.3", "1.2.3", true);
}

#[test]
fn range_hyphen() {
    assert_range("1.0.0 - 2.0.0", "1.0.0", true);
    assert_range("1.0.0 - 2.0.0", "2.0.0", true);
    assert_range("1.0.0 - 2.0.0", "2.0.1", false);
    assert_range("1.0.0 - 2", "2.9.9", true);
    assert_range("1.0.0 - 2", "3.0.0", false);
    assert_range("1.0.0 - 2.1", "2.1.9", true);
    assert_range("1.0.0 - 2.1", "2.2.0", false);
    assert_range("* - 2", "0.0.0", true);
    assert_range("1 - *", "9.9.9", true);
    assert_range("1 - *", "0.9.9", false);
}

#[test]
fn range_comparators() {
    assert_range(">1.0.0", "1.0.1", true);
    assert_range(">1.0.0", "1.0.0", false);
    assert_range(">1", "2.0.0", true);
    assert_range(">1", "1.9.9", false);
    assert_range(">1.2", "1.3.0", true);
    assert_range(">1.2", "1.2.9", false);
    assert_range(">=1.0.0", "1.0.0", true);
    assert_range(">=1.0.0", "1.0.0-0", false);
    assert_range(">=1", "1.0.0-0", true);
    assert_range("<2.0.0", "1.9.9", true);
    assert_range("<2.0.0", "2.0.0-0", true);
    assert_range("<2", "2.0.0-0", false);
    assert_range("<=2.0.0", "2.0.0", true);
    assert_range("<=2.0.0", "2.0.1", false);
    assert_range("<=5.6", "5.6.3", true);
    assert_range("<=5.6", "5.7.0-dev", false);
    assert_range("<=5.6", "6.0.3", false);
    assert_range(">=3.1.0-0", "3.1.0-dev.1", true);
    assert_range(">=1.0.0 <2.0.0", "1.5.0", true);
    assert_range(">=1.0.0 <2.0.0", "2.0.0", false);
    assert_range("<1 || >=2", "1.5.0", false);
    assert_range("<1 || >=2", "2.0.0", true);
}

#[test]
fn range_tilde_caret() {
    assert_range("~1", "1.9.9", true);
    assert_range("~1", "2.0.0", false);
    assert_range("~1.2", "1.2.9", true);
    assert_range("~1.2", "1.3.0", false);
    assert_range("~1.2.3", "1.2.3", true);
    assert_range("~1.2.3", "1.3.0", false);
    assert_range("^1.2.3", "1.9.9", true);
    assert_range("^1.2.3", "2.0.0", false);
    assert_range("^1.2.3", "1.2.2", false);
    assert_range("^0.1.2", "0.1.9", true);
    assert_range("^0.1.2", "0.2.0", false);
    assert_range("^0.0.1", "0.0.1", true);
    assert_range("^0.0.1", "0.0.2", false);
    assert_range("^0.0", "0.0.9", true);
    assert_range("^0.0", "0.1.0", false);
    assert_range("^0", "0.9.9", true);
    assert_range("^0", "1.0.0", false);
}

#[test]
fn range_latest() {
    for (range, expected) in [
        ("*", true),
        (">=3.1", true),
        ("<=5.6", false),
        ("<6", false),
        ("^5", false),
        ("~5.4", false),
    ] {
        assert_eq!(VersionRange::parse(range).unwrap().test(&Version::LATEST), expected, "{range}");
    }
}
