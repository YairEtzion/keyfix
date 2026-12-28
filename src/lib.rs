//! keyfix core: platform-independent detection engine.
//! The macOS shim (src/macos.rs) feeds it key events and applies the fixes it returns.
pub mod engine;
pub mod layout;
pub mod pack;

#[cfg(any(target_os = "macos", feature = "check_macos"))]
pub mod macos;

/// Parse the output of `lsappinfo info -only bundleid <asn>`, e.g. `"CFBundleIdentifier"="com.apple.TextEdit"`
pub fn parse_lsappinfo_bundle(s: &str) -> Option<String> {
    let i = s.find("=\"")?;
    let rest = &s[i + 2..];
    let j = rest.find('"')?;
    Some(rest[..j].to_string())
}

#[cfg(test)]
mod tests {
    use super::parse_lsappinfo_bundle as p;
    #[test]
    fn parses_bundle_ids() {
        assert_eq!(p("\"CFBundleIdentifier\"=\"com.apple.TextEdit\"\n").as_deref(), Some("com.apple.TextEdit"));
        assert_eq!(p("\"CFBundleIdentifier\"=[ NULL ]\n"), None);
        assert_eq!(p(""), None);
    }
}
