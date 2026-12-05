//! Celesta's releases as GitHub lists them, and which one to offer.

pub use semver::Version;
use serde::Deserialize;

/// A published Celesta release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    /// Its page on GitHub, with the release notes and downloads.
    pub page: String,
    pub prerelease: bool,
    pub assets: Vec<Asset>,
}

/// A file attached to a release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
    /// GitHub's digest of the file, such as `sha256:<hex>`, when it has one.
    pub digest: Option<String>,
}

/// Why a check found no answer. Its message is what the editor shows under
/// "Could not check for updates".
#[derive(Debug, thiserror::Error)]
pub enum CheckError {
    #[error("could not reach GitHub: {0}")]
    Request(String),
    #[error("GitHub answered {0}")]
    Status(u16),
    #[error("GitHub's answer could not be read: {0}")]
    Body(String),
}

#[derive(Deserialize)]
struct GitHubRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GitHubAsset>,
}

#[derive(Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
    size: u64,
    #[serde(default)]
    digest: Option<String>,
}

/// The releases in GitHub's list `body`, in its order. Drafts and releases
/// whose tag is not `v` and a semantic version (another product's tags) are
/// left out.
pub fn parse_releases(body: &[u8]) -> Result<Vec<Release>, CheckError> {
    let listed: Vec<GitHubRelease> =
        serde_json::from_slice(body).map_err(|error| CheckError::Body(error.to_string()))?;
    Ok(listed
        .into_iter()
        .filter(|release| !release.draft)
        .filter_map(|release| {
            let version = release.tag_name.strip_prefix('v')?.parse().ok()?;
            Some(Release {
                version,
                page: release.html_url,
                prerelease: release.prerelease,
                assets: release
                    .assets
                    .into_iter()
                    .map(|asset| Asset {
                        name: asset.name,
                        url: asset.browser_download_url,
                        size: asset.size,
                        digest: asset.digest,
                    })
                    .collect(),
            })
        })
        .collect())
}

/// The newest release after `current`, if there is one. Pre-releases count
/// when `include_prereleases` is set or `current` is a pre-release itself.
pub fn newest<'a>(
    releases: &'a [Release],
    current: &Version,
    include_prereleases: bool,
) -> Option<&'a Release> {
    let prereleases = include_prereleases || !current.pre.is_empty();
    releases
        .iter()
        .filter(|release| prereleases || (!release.prerelease && release.version.pre.is_empty()))
        .filter(|release| release.version > *current)
        .max_by(|a, b| a.version.cmp(&b.version))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &[u8] = include_bytes!("../tests/fixtures/releases.json");

    fn releases() -> Vec<Release> {
        parse_releases(FIXTURE).unwrap()
    }

    fn version(text: &str) -> Version {
        text.parse().unwrap()
    }

    #[test]
    fn drafts_and_foreign_tags_are_left_out() {
        let versions: Vec<String> = releases()
            .iter()
            .map(|release| release.version.to_string())
            .collect();
        assert_eq!(versions, ["0.12.1-alpha.1", "0.12.0", "0.11.0"]);
    }

    #[test]
    fn assets_keep_their_digest() {
        let releases = releases();
        let release = &releases[1];
        assert_eq!(
            release.page,
            "https://github.com/celesta-studio/Celesta/releases/tag/v0.12.0"
        );
        assert!(!release.prerelease);
        let dmg = &release.assets[0];
        assert_eq!(dmg.name, "Celesta-0.12.0-macos-arm64.dmg");
        assert_eq!(
            dmg.url,
            "https://github.com/celesta-studio/Celesta/releases/download/v0.12.0/Celesta-0.12.0-macos-arm64.dmg"
        );
        assert_eq!(dmg.size, 123_456_789);
        assert_eq!(
            dmg.digest.as_deref(),
            Some("sha256:ab12ab12ab12ab12ab12ab12ab12ab12ab12ab12ab12ab12ab12ab12ab12ab12")
        );
        assert_eq!(release.assets[1].digest, None);
    }

    #[test]
    fn the_newest_release_is_offered() {
        let releases = releases();
        let offered = newest(&releases, &version("0.11.0"), false).unwrap();
        assert_eq!(offered.version, version("0.12.0"));
    }

    #[test]
    fn prereleases_only_when_asked() {
        let releases = releases();
        let offered = newest(&releases, &version("0.11.0"), true).unwrap();
        assert_eq!(offered.version, version("0.12.1-alpha.1"));
    }

    #[test]
    fn a_prerelease_build_is_offered_prereleases() {
        let releases = releases();
        let offered = newest(&releases, &version("0.12.1-alpha.0"), false).unwrap();
        assert_eq!(offered.version, version("0.12.1-alpha.1"));
    }

    #[test]
    fn nothing_newer_is_none() {
        let releases = releases();
        assert!(newest(&releases, &version("0.12.0"), false).is_none());
        assert!(newest(&releases, &version("0.12.1-alpha.1"), true).is_none());
    }

    #[test]
    fn a_body_that_is_not_a_release_list_is_an_error() {
        assert!(matches!(parse_releases(b"{}"), Err(CheckError::Body(_))));
        assert!(matches!(
            parse_releases(b"<html>rate limited</html>"),
            Err(CheckError::Body(_))
        ));
    }
}
