//! Port of TypeScript's `src/compiler/semver.ts`, used to match `typesVersions` keys.
//!
//! TypeScript implements its own subset of node-semver, so the range grammar and the
//! prerelease handling here follow TypeScript rather than npm or Cargo semantics.

use std::cmp::Ordering;

#[derive(Debug, Clone)]
pub struct Version {
    major: u64,
    minor: u64,
    patch: u64,
    prerelease: Vec<String>,
}

impl Version {
    /// A version greater than any version a range can name.
    pub const LATEST: Self = Self { major: u64::MAX, minor: 0, patch: 0, prerelease: Vec::new() };

    const fn new(major: u64, minor: u64, patch: u64) -> Self {
        Self { major, minor, patch, prerelease: Vec::new() }
    }

    /// TS: `Version.tryParse`. Minor and patch may be omitted (`5`, `5.4`).
    pub fn parse(text: &str) -> Option<Self> {
        let VersionParts { major, minor, patch, prerelease } = VersionParts::parse(text)?;
        let major = parse_numeric(major)?;
        let minor = minor.map_or(Some(0), parse_numeric)?;
        let patch = patch.map_or(Some(0), parse_numeric)?;
        Some(Self { major, minor, patch, prerelease })
    }

    fn increment(&self, field: Field) -> Self {
        match field {
            Field::Major => Self::new(self.major.saturating_add(1), 0, 0),
            Field::Minor => Self::new(self.major, self.minor.saturating_add(1), 0),
            Field::Patch => Self::new(self.major, self.minor, self.patch.saturating_add(1)),
        }
    }

    fn with_prerelease_zero(mut self) -> Self {
        self.prerelease = vec!["0".to_string()];
        self
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        self.major
            .cmp(&other.major)
            .then(self.minor.cmp(&other.minor))
            .then(self.patch.cmp(&other.patch))
            .then_with(|| compare_prerelease(&self.prerelease, &other.prerelease))
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Version {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for Version {}

/// TS: `comparePrereleaseIdentifiers`
fn compare_prerelease(left: &[String], right: &[String]) -> Ordering {
    match (left.is_empty(), right.is_empty()) {
        (true, true) => return Ordering::Equal,
        (true, false) => return Ordering::Greater,
        (false, true) => return Ordering::Less,
        (false, false) => {}
    }
    for (l, r) in left.iter().zip(right) {
        let ordering = compare_prerelease_identifier(l, r);
        if ordering != Ordering::Equal {
            return ordering;
        }
    }
    left.len().cmp(&right.len())
}

fn compare_prerelease_identifier(left: &str, right: &str) -> Ordering {
    match (is_numeric_identifier(left), is_numeric_identifier(right)) {
        (true, true) => {
            // TypeScript coerces numeric identifiers to JavaScript numbers before comparison.
            let left = left.parse::<f64>().expect("numeric prerelease identifier");
            let right = right.parse::<f64>().expect("numeric prerelease identifier");
            left.total_cmp(&right)
        }
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        (false, false) => left.cmp(right),
    }
}

#[derive(Debug, Clone, Copy)]
enum Field {
    Major,
    Minor,
    Patch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Operator {
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
}

#[derive(Debug)]
struct Comparator {
    operator: Operator,
    operand: Version,
}

impl Comparator {
    fn test(&self, version: &Version) -> bool {
        let ordering = version.cmp(&self.operand);
        match self.operator {
            Operator::Lt => ordering.is_lt(),
            Operator::Le => ordering.is_le(),
            Operator::Gt => ordering.is_gt(),
            Operator::Ge => ordering.is_ge(),
            Operator::Eq => ordering.is_eq(),
        }
    }
}

/// TS: `VersionRange`
#[derive(Debug)]
pub struct VersionRange {
    alternatives: Vec<Vec<Comparator>>,
}

impl VersionRange {
    /// TS: `VersionRange.tryParse` / `parseRange`
    pub fn parse(text: &str) -> Option<Self> {
        let mut alternatives = vec![];
        for range in text.trim_matches(is_js_whitespace).split("||") {
            if range.is_empty() {
                continue;
            }
            alternatives.push(parse_alternative(range)?);
        }
        Some(Self { alternatives })
    }

    pub fn test(&self, version: &Version) -> bool {
        self.alternatives.is_empty()
            || self
                .alternatives
                .iter()
                .any(|comparators| comparators.iter().all(|c| c.test(version)))
    }
}

fn parse_alternative(range: &str) -> Option<Vec<Comparator>> {
    let range = range.trim_matches(is_js_whitespace);
    let mut comparators = vec![];
    if let Some((left, right)) = match_hyphen(range) {
        parse_hyphen(left, right, &mut comparators)?;
    } else {
        // `"".split(/\s+/)` yields `[""]`, which fails to parse below.
        if range.is_empty() {
            return None;
        }
        for simple in range.split(is_js_whitespace).filter(|part| !part.is_empty()) {
            let (operator, partial) = match_simple(simple)?;
            parse_comparator(operator, partial, &mut comparators)?;
        }
    }
    Some(comparators)
}

/// TS: `hyphenRegExp`
fn match_hyphen(range: &str) -> Option<(&str, &str)> {
    let mut parts = range.split(is_js_whitespace).filter(|part| !part.is_empty());
    let (left, hyphen, right) = (parts.next()?, parts.next()?, parts.next()?);
    (parts.next().is_none() && hyphen == "-" && is_range_operand(left) && is_range_operand(right))
        .then_some((left, right))
}

// JavaScript's `trim` and `\s` include BOM but exclude Unicode NEXT LINE.
fn is_js_whitespace(c: char) -> bool {
    matches!(c, '\u{0009}'..='\u{000d}' | ' ' | '\u{00a0}' | '\u{1680}'
        | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}'
        | '\u{205f}' | '\u{3000}' | '\u{feff}')
}

/// TS: `rangeRegExp`
fn match_simple(simple: &str) -> Option<(&str, &str)> {
    let operator = ["<=", ">=", "~", "^", "<", ">", "="]
        .into_iter()
        .find(|operator| simple.starts_with(operator))
        .unwrap_or("");
    let partial = &simple[operator.len()..];
    is_range_operand(partial).then_some((operator, partial))
}

/// TS: `[a-z0-9-+.*]+` with the `i` flag
fn is_range_operand(s: &str) -> bool {
    !s.is_empty()
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'+' | b'.' | b'*'))
}

struct VersionParts<'a> {
    major: &'a str,
    minor: Option<&'a str>,
    patch: Option<&'a str>,
    prerelease: Vec<String>,
}

impl<'a> VersionParts<'a> {
    fn parse(text: &'a str) -> Option<Self> {
        let (text, build) = split_build(text);
        if build.is_some_and(|build| !is_valid_build(build)) {
            return None;
        }
        let (core, prerelease) = split_prerelease(text);
        let mut parts = core.split('.');
        let major = parts.next()?;
        let minor = parts.next();
        let patch = parts.next();
        // Like TS's regex, prerelease and build are only allowed after a full `x.y.z`.
        if parts.next().is_some() || ((prerelease.is_some() || build.is_some()) && patch.is_none())
        {
            return None;
        }
        Some(Self { major, minor, patch, prerelease: parse_prerelease(prerelease)? })
    }
}

struct Partial<'a> {
    version: Version,
    major: &'a str,
    minor: &'a str,
    patch: &'a str,
}

/// TS: `parsePartial`. Omitted minor and patch are treated as wildcards.
fn parse_partial(text: &str) -> Option<Partial<'_>> {
    let VersionParts { major, minor, patch, prerelease } = VersionParts::parse(text)?;
    let (minor, patch) = (minor.unwrap_or("*"), patch.unwrap_or("*"));
    let (major_num, minor_num, patch_num) = (
        parse_partial_component(major)?,
        parse_partial_component(minor)?,
        parse_partial_component(patch)?,
    );
    let version = Version {
        major: major_num,
        minor: if is_wildcard(major) { 0 } else { minor_num },
        patch: if is_wildcard(major) || is_wildcard(minor) { 0 } else { patch_num },
        prerelease,
    };
    Some(Partial { version, major, minor, patch })
}

/// TS: `parseHyphen`
fn parse_hyphen(left: &str, right: &str, comparators: &mut Vec<Comparator>) -> Option<()> {
    let left = parse_partial(left)?;
    let right = parse_partial(right)?;
    if !is_wildcard(left.major) {
        comparators.push(Comparator { operator: Operator::Ge, operand: left.version });
    }
    if !is_wildcard(right.major) {
        comparators.push(if is_wildcard(right.minor) {
            Comparator { operator: Operator::Lt, operand: right.version.increment(Field::Major) }
        } else if is_wildcard(right.patch) {
            Comparator { operator: Operator::Lt, operand: right.version.increment(Field::Minor) }
        } else {
            Comparator { operator: Operator::Le, operand: right.version }
        });
    }
    Some(())
}

/// TS: `parseComparator`
fn parse_comparator(operator: &str, text: &str, comparators: &mut Vec<Comparator>) -> Option<()> {
    let partial = parse_partial(text)?;
    if is_wildcard(partial.major) {
        if matches!(operator, "<" | ">") {
            comparators.push(Comparator {
                operator: Operator::Lt,
                operand: Version::new(0, 0, 0).with_prerelease_zero(),
            });
        }
        return Some(());
    }
    match operator {
        "~" | "^" => expand_shorthand(operator, partial, comparators),
        "<" | ">=" => expand_lower_bound(operator, partial, comparators),
        "<=" | ">" => expand_upper_bound(operator, partial, comparators),
        "=" | "" => expand_equality(partial, comparators),
        _ => return None,
    }
    Some(())
}

fn expand_shorthand(operator: &str, partial: Partial<'_>, comparators: &mut Vec<Comparator>) {
    let Partial { version, minor, patch, .. } = partial;
    let field = if operator == "~" {
        if is_wildcard(minor) { Field::Major } else { Field::Minor }
    } else if version.major > 0 || is_wildcard(minor) {
        Field::Major
    } else if version.minor > 0 || is_wildcard(patch) {
        Field::Minor
    } else {
        Field::Patch
    };
    let upper = version.increment(field);
    comparators.push(Comparator { operator: Operator::Ge, operand: version });
    comparators.push(Comparator { operator: Operator::Lt, operand: upper });
}

fn expand_lower_bound(operator: &str, partial: Partial<'_>, comparators: &mut Vec<Comparator>) {
    let Partial { version, minor, patch, .. } = partial;
    let operator = if operator == "<" { Operator::Lt } else { Operator::Ge };
    let operand = if is_wildcard(minor) || is_wildcard(patch) {
        version.with_prerelease_zero()
    } else {
        version
    };
    comparators.push(Comparator { operator, operand });
}

fn expand_upper_bound(operator: &str, partial: Partial<'_>, comparators: &mut Vec<Comparator>) {
    let Partial { version, minor, patch, .. } = partial;
    let wildcard_operator = if operator == "<=" { Operator::Lt } else { Operator::Ge };
    comparators.push(if is_wildcard(minor) {
        Comparator {
            operator: wildcard_operator,
            operand: version.increment(Field::Major).with_prerelease_zero(),
        }
    } else if is_wildcard(patch) {
        Comparator {
            operator: wildcard_operator,
            operand: version.increment(Field::Minor).with_prerelease_zero(),
        }
    } else {
        Comparator {
            operator: if operator == "<=" { Operator::Le } else { Operator::Gt },
            operand: version,
        }
    });
}

fn expand_equality(partial: Partial<'_>, comparators: &mut Vec<Comparator>) {
    let Partial { version, minor, patch, .. } = partial;
    if is_wildcard(minor) || is_wildcard(patch) {
        let field = if is_wildcard(minor) { Field::Major } else { Field::Minor };
        let upper = version.increment(field).with_prerelease_zero();
        comparators
            .push(Comparator { operator: Operator::Ge, operand: version.with_prerelease_zero() });
        comparators.push(Comparator { operator: Operator::Lt, operand: upper });
    } else {
        comparators.push(Comparator { operator: Operator::Eq, operand: version });
    }
}

fn parse_partial_component(part: &str) -> Option<u64> {
    if is_wildcard(part) { Some(0) } else { parse_numeric(part) }
}

fn is_wildcard(part: &str) -> bool {
    matches!(part, "*" | "x" | "X")
}

fn split_build(text: &str) -> (&str, Option<&str>) {
    text.split_once('+').map_or((text, None), |(text, build)| (text, Some(build)))
}

fn split_prerelease(text: &str) -> (&str, Option<&str>) {
    text.split_once('-').map_or((text, None), |(core, prerelease)| (core, Some(prerelease)))
}

/// `0|[1-9]\d*`
fn is_numeric_identifier(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) && (s == "0" || !s.starts_with('0'))
}

fn parse_numeric(s: &str) -> Option<u64> {
    if is_numeric_identifier(s) { s.parse().ok() } else { None }
}

/// TS: `prereleaseRegExp`. Each identifier is numeric without leading zeros, or alphanumeric.
fn parse_prerelease(prerelease: Option<&str>) -> Option<Vec<String>> {
    let Some(prerelease) = prerelease else { return Some(vec![]) };
    prerelease
        .split('.')
        .map(|part| {
            let valid = is_numeric_identifier(part)
                || (part.bytes().next().is_some_and(|b| b.is_ascii_alphabetic() || b == b'-')
                    && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'));
            valid.then(|| part.to_string())
        })
        .collect()
}

/// TS: `buildRegExp`
fn is_valid_build(build: &str) -> bool {
    build.split('.').all(|part| {
        !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    })
}

#[cfg(test)]
mod test;
