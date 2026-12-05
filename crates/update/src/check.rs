//! Asking GitHub for the releases.

use crate::{CheckError, Release, Version, current_version, newest, parse_releases, user_agent};
use std::time::Duration;
use ureq::Agent;
use ureq::tls::{RootCerts, TlsConfig};

/// The list of Celesta's releases, newest first. Thirty covers a year of
/// releases and pre-releases.
pub const RELEASES_URL: &str =
    "https://api.github.com/repos/celesta-studio/Celesta/releases?per_page=30";

/// How long each phase of the request (resolving, connecting, sending,
/// waiting for the answer, each read of the body) may take.
pub const PHASE_TIMEOUT: Duration = Duration::from_secs(10);

/// The most of an answer that is read; GitHub's list of thirty releases is
/// far smaller.
const BODY_LIMIT: u64 = 4 * 1024 * 1024;

/// What a check found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// A newer release to offer.
    Available(Release),
    UpToDate,
}

/// Where releases are asked for: `CELESTA_UPDATE_URL` when it is set and
/// not empty (for testing against another server), otherwise
/// [`RELEASES_URL`].
pub fn releases_url() -> String {
    std::env::var("CELESTA_UPDATE_URL")
        .ok()
        .filter(|url| !url.is_empty())
        .unwrap_or_else(|| RELEASES_URL.to_owned())
}

/// Whether a release newer than the running Celesta is out.
pub fn check(include_prereleases: bool) -> Result<Outcome, CheckError> {
    check_at(&releases_url(), &current_version(), include_prereleases)
}

/// [`check`] against the list at `url`, for a Celesta at `current`.
pub fn check_at(
    url: &str,
    current: &Version,
    include_prereleases: bool,
) -> Result<Outcome, CheckError> {
    let releases = fetch_releases(url)?;
    Ok(match newest(&releases, current, include_prereleases) {
        Some(release) => Outcome::Available(release.clone()),
        None => Outcome::UpToDate,
    })
}

/// The releases listed at `url`, with [`PHASE_TIMEOUT`].
pub fn fetch_releases(url: &str) -> Result<Vec<Release>, CheckError> {
    fetch_releases_within(url, PHASE_TIMEOUT)
}

/// The releases listed at `url`, each phase of the request limited to
/// `timeout`. It sends GitHub's API headers and the `User-Agent`
/// [`user_agent`], and nothing that identifies the user.
pub fn fetch_releases_within(url: &str, timeout: Duration) -> Result<Vec<Release>, CheckError> {
    let phase = Some(timeout);
    let agent: Agent = Agent::config_builder()
        .timeout_resolve(phase)
        .timeout_connect(phase)
        .timeout_send_request(phase)
        .timeout_recv_response(phase)
        .timeout_per_read(phase)
        // The OS trust store, so TLS-intercepting corporate proxies work.
        .tls_config(
            TlsConfig::builder()
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .user_agent(user_agent())
        .build()
        .into();
    let response = agent
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .call()
        .map_err(|error| match error {
            ureq::Error::StatusCode(status) => CheckError::Status(status),
            error => CheckError::Request(error.to_string()),
        })?;
    let body = response
        .into_body()
        .with_config()
        .limit(BODY_LIMIT)
        .read_to_vec()
        .map_err(|error| match error {
            ureq::Error::BodyExceedsLimit(_) => {
                CheckError::Body(format!("it is larger than {BODY_LIMIT} bytes"))
            }
            error => CheckError::Request(error.to_string()),
        })?;
    parse_releases(&body)
}
