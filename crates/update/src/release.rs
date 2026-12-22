//! Celesta's releases as GitHub lists them, and which one to offer.

pub use semver::Version;
use serde::Deserialize;

/// A published Celesta release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    /// Its page on GitHub, with the release notes and downloads. `None` when
    /// the listed URL is not an https one on github.com, so it is safe to open.
    pub page: Option<String>,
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
                page: Some(release.html_url).filter(|url| is_github_page(url)),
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

/// Whether `url` is an https URL on github.com. The slash ends the host, so
/// neither a longer host (`github.com.evil.example`) nor user information
/// (`github.com@evil.example`) passes.
fn is_github_page(url: &str) -> bool {
    url.starts_with("https://github.com/")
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
            release.page.as_deref(),
            Some("https://github.com/celesta-studio/Celesta/releases/tag/v0.12.0")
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
    fn only_an_https_github_page_is_kept() {
        let page = |url: &str| {
            let body = serde_json::json!([{ "tag_name": "v0.12.0", "html_url": url }]);
            let releases = parse_releases(body.to_string().as_bytes()).unwrap();
            assert_eq!(releases.len(), 1, "{url:?} keeps its release");
            releases[0].page.clone()
        };
        for url in [
            "https://github.com/celesta-studio/Celesta/releases/tag/v0.12.0",
            "https://github.com/",
        ] {
            assert_eq!(page(url).as_deref(), Some(url));
        }
        for url in [
            "",
            "github.com/celesta-studio/Celesta",
            "//github.com/celesta-studio/Celesta",
            "http://github.com/celesta-studio/Celesta",
            "https://github.com",
            "https://github.com.evil.example/",
            "https://github.com@evil.example/",
            "https://github.com:x@evil.example/",
            "https://user@github.com/",
            "https://github.com:8443/",
            "https://github.com\\@evil.example/",
            "https://evil.example/https://github.com/",
            "https://api.github.com/",
            " https://github.com/",
            "file:///etc/passwd",
            "file://github.com/share",
            "javascript:alert(1)",
            "celesta://github.com/",
            "http://127.0.0.1:8000/releases/tag/v0.12.0",
        ] {
            assert_eq!(page(url), None, "{url:?}");
        }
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
