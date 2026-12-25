//! Run on a worker thread. Only official public release metadata and package samples
//! are requested. A download always requires a click and opens in the browser.
use reqwest::blocking::Client;
use semver::Version;
use std::io::Read;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
const SAMPLE_BYTES: usize = 64 * 1024;
const DAY: u64 = 24 * 3600;

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub fn due(last: u64, now: u64) -> bool {
    last == 0 || last > now || now - last >= DAY
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    GitCode,
    GitHub,
}

pub const SOURCES: [Source; 2] = [Source::GitCode, Source::GitHub];

impl Source {
    pub fn name(self) -> &'static str {
        match self {
            Self::GitCode => "GitCode",
            Self::GitHub => "GitHub",
        }
    }

    fn repo(self) -> &'static str {
        match self {
            Self::GitCode => "https://gitcode.com/gcw_kaRMzLd9/MDZ-Edit",
            Self::GitHub => "https://github.com/vorvyn/MDZ-Edit",
        }
    }

    fn api(self) -> &'static str {
        match self {
            Self::GitCode => {
                "https://api.gitcode.com/api/v5/repos/gcw_kaRMzLd9/MDZ-Edit/releases/latest"
            }
            Self::GitHub => "https://api.github.com/repos/vorvyn/MDZ-Edit/releases/latest",
        }
    }

    fn latest(self, client: &Client) -> Option<Version> {
        let api = || {
            let response = client
                .get(self.api())
                .send()
                .ok()?
                .error_for_status()
                .ok()?;
            let data = serde_json::from_reader(response.take(512 * 1024)).ok()?;
            parse_release(&data)
        };
        api().or_else(|| {
            // GitHub's public redirect also works when the anonymous API quota is exhausted.
            if self != Self::GitHub {
                return None;
            }
            let url = format!("{}/releases", self.repo());
            let page = client
                .get(format!("{url}/latest"))
                .send()
                .ok()?
                .error_for_status()
                .ok()?;
            stable_tag(page.url().as_str().strip_prefix(&format!("{url}/tag/"))?)
        })
    }

    fn package_url(self, version: &Version, package: Package) -> String {
        let suffix = match package {
            Package::Setup => "setup.exe",
            Package::Portable => "portable.zip",
        };
        format!(
            "{}/releases/download/v{version}/MDZ-Edit-{version}-win-x64-{suffix}",
            self.repo()
        )
    }

    fn measure(self, client: &Client, version: &Version, package: Package) -> Option<Duration> {
        let url = self.package_url(version, package);
        let start = Instant::now();
        let response = client
            .get(url)
            .header(
                reqwest::header::RANGE,
                format!("bytes=0-{}", SAMPLE_BYTES - 1),
            )
            .send()
            .ok()?;
        if !matches!(response.status().as_u16(), 200 | 206) || !package.valid_sample(response) {
            return None;
        }
        Some(start.elapsed())
    }
}

fn stable_tag(tag: &str) -> Option<Version> {
    let v = Version::parse(tag.strip_prefix('v')?).ok()?;
    (v.pre.is_empty() && v.build.is_empty()).then_some(v)
}

fn parse_release(value: &serde_json::Value) -> Option<Version> {
    if value["draft"] == true || value["prerelease"] == true {
        return None;
    }
    stable_tag(value["tag_name"].as_str()?)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Package {
    Portable,
    Setup,
}

impl Package {
    fn current() -> Self {
        #[cfg(windows)]
        {
            use winreg::{RegKey, enums::HKEY_CURRENT_USER};
            let key = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\MDZ Edit";
            let installed = RegKey::predef(HKEY_CURRENT_USER)
                .open_subkey(key)
                .and_then(|reg| reg.get_value::<String, _>("InstallLocation"));
            if let Ok(exe) = std::env::current_exe()
                && let Some(parent) = exe.parent()
            {
                return Self::for_directory(parent, installed.ok().as_deref());
            }
        }
        Self::Portable
    }

    #[cfg(windows)]
    fn for_directory(parent: &std::path::Path, installed: Option<&str>) -> Self {
        let installed_here = match installed {
            Some(dir) => parent
                .to_string_lossy()
                .trim_start_matches(r"\\?\")
                .eq_ignore_ascii_case(dir.trim_end_matches('\\')),
            // A portable copy can coexist with the installer. When the key cannot
            // be read, require both the NSIS uninstaller and the project's docs.
            None => parent.join("uninstall.exe").is_file() && parent.join("DECISIONS.md").is_file(),
        };
        if installed_here {
            Self::Setup
        } else {
            Self::Portable
        }
    }

    // A CDN may return a login/error page with status 200, or ignore Range.
    fn valid_sample(self, mut reader: impl Read) -> bool {
        let mut bytes = vec![0; SAMPLE_BYTES];
        reader.read_exact(&mut bytes).is_ok()
            && match self {
                Self::Setup => bytes.starts_with(b"MZ"),
                Self::Portable => bytes.starts_with(b"PK\x03\x04"),
            }
    }
}

#[derive(Debug, Default)]
pub struct Report {
    pub versions: [Option<Version>; 2],
    pub available: Option<Version>,
    pub times: [Option<Duration>; 2],
    pub download: Option<(Source, Package)>,
}

impl Report {
    pub fn target(&self) -> Option<String> {
        let version = self.available.as_ref()?;
        if let Some((source, package)) = self.download {
            return Some(source.package_url(version, package));
        }
        // The release may be visible before the attachment has finished uploading.
        let index = self
            .versions
            .iter()
            .position(|v| v.as_ref() == Some(version))?;
        Some(format!("{}/releases", SOURCES[index].repo()))
    }
}

fn both<T: Send>(run: impl Fn(Source) -> Option<T> + Sync) -> [Option<T>; 2] {
    thread::scope(|scope| {
        let run = &run;
        let tasks =
            SOURCES.map(|source| thread::Builder::new().spawn_scoped(scope, move || run(source)));
        tasks.map(|t| t.ok()?.join().ok().flatten())
    })
}

fn compare(
    current: &Version,
    package: Package,
    versions: [Option<Version>; 2],
    measure: impl Fn(Source, &Version) -> Option<Duration> + Sync,
) -> Report {
    let available = versions
        .iter()
        .flatten()
        .max()
        .filter(|v| *v > current)
        .cloned();
    let mut report = Report {
        versions,
        available,
        ..Report::default()
    };
    if let Some(latest) = &report.available {
        // Only compare the newest tag. A failed API can still have a reachable CDN.
        report.times = both(|source| {
            let known = &report.versions[source as usize];
            if known.as_ref().is_some_and(|v| v < latest) {
                return None;
            }
            measure(source, latest)
        });
        report.download = SOURCES
            .into_iter()
            .zip(report.times)
            .filter_map(|(source, time)| Some((source, time?)))
            .min_by_key(|(_, time)| *time)
            .map(|(source, _)| (source, package));
    }
    report
}

fn client() -> reqwest::Result<Client> {
    Client::builder()
        .user_agent(concat!("MDZ-Edit/", env!("CARGO_PKG_VERSION")))
        .https_only(true)
        .redirect(reqwest::redirect::Policy::limited(5))
        .connect_timeout(Duration::from_secs(3))
        .timeout(Duration::from_secs(7))
        .build()
}

pub fn check() -> Report {
    let Ok(client) = client() else {
        return Report::default();
    };
    let package = Package::current();
    compare(
        &Version::parse(CURRENT).unwrap(),
        package,
        both(|source| source.latest(&client)),
        |source, version| source.measure(&client, version, package),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn accepts_only_stable_release_tags() {
        let stable = json!({"tag_name":"v0.10.0","prerelease":false});
        assert_eq!(parse_release(&stable), Some(Version::new(0, 10, 0)));
        for bad in [
            "1.0",
            "v1.0.0-beta.1",
            "v1.0.0+debug",
            "v1.0.0/path",
            "garbage",
        ] {
            assert_eq!(stable_tag(bad), None);
        }
        for field in ["draft", "prerelease"] {
            let mut bad = stable.clone();
            bad[field] = json!(true);
            assert_eq!(parse_release(&bad), None);
        }
    }

    #[test]
    fn checks_date_and_handles_clock_changes() {
        assert!(due(0, 1));
        assert!(!due(10, DAY + 9));
        assert!(due(10, DAY + 10));
        assert!(due(12, 10));
    }

    #[test]
    fn newer_version_first_then_fastest_asset() {
        let current = Version::new(0, 9, 0);
        let releases = [stable_tag("v0.9.1"), stable_tag("v0.10.0")];
        let report = compare(&current, Package::Setup, releases, |source, version| {
            assert_eq!(version, &Version::new(0, 10, 0));
            Some(Duration::from_millis(if source == Source::GitHub {
                900
            } else {
                10
            }))
        });
        assert_eq!(
            report.target().unwrap(),
            "https://github.com/vorvyn/MDZ-Edit/releases/download/v0.10.0/MDZ-Edit-0.10.0-win-x64-setup.exe"
        );
        for winner in SOURCES {
            let report = compare(
                &current,
                Package::Portable,
                [stable_tag("v0.10.0"), stable_tag("v0.10.0")],
                |source, _| {
                    Some(Duration::from_millis(if source == winner {
                        130
                    } else {
                        1500
                    }))
                },
            );
            assert_eq!(report.download, Some((winner, Package::Portable)));
            assert!(report.target().unwrap().ends_with("-portable.zip"));
        }
    }

    #[test]
    fn handles_missing_releases_and_incomplete_uploads() {
        let current = Version::new(1, 2, 0);
        for releases in [
            [None, None],
            [stable_tag("v1.2.0"), None],
            [None, stable_tag("v1.0.0")],
        ] {
            let report = compare(&current, Package::Portable, releases, |_, _| {
                Some(Duration::ZERO)
            });
            assert_eq!(report.target(), None);
            assert_eq!(report.times, [None, None]);
        }
        let report = compare(
            &current,
            Package::Portable,
            [stable_tag("v1.3.0"), None],
            |_, _| None,
        );
        assert_eq!(
            report.target().unwrap(),
            "https://gitcode.com/gcw_kaRMzLd9/MDZ-Edit/releases"
        );
        assert!(report.download.is_none());
    }

    #[cfg(windows)]
    #[test]
    fn portable_and_installed_copies_can_coexist() {
        use std::path::Path;
        let path = Path::new(r"\\?\D:\应用\MDZ Edit");
        assert_eq!(
            Package::for_directory(path, Some(r"d:\应用\MDZ EDIT\")),
            Package::Setup
        );
        assert_eq!(
            Package::for_directory(path, Some(r"D:\Other")),
            Package::Portable
        );
    }

    #[test]
    fn rejects_truncated_responses_and_error_pages() {
        let mut data = vec![0; SAMPLE_BYTES];
        data[..4].copy_from_slice(b"<htm");
        assert!(!Package::Setup.valid_sample(&data[..]));
        data[..4].copy_from_slice(b"PK\x03\x04");
        assert!(!Package::Setup.valid_sample(&data[..]));
        assert!(!Package::Portable.valid_sample(&data[..20]));
        assert!(Package::Portable.valid_sample(&data[..]));
        data[..2].copy_from_slice(b"MZ");
        assert!(Package::Setup.valid_sample(&data[..]));
    }

    #[test]
    #[ignore = "uses live public GitCode and GitHub releases"]
    fn live_sources() {
        let client = client().unwrap();
        let versions = both(|source| source.latest(&client));
        eprintln!("GitCode, GitHub: {versions:?}");
        for package in [Package::Portable, Package::Setup] {
            let report = compare(
                &Version::new(0, 0, 0),
                package,
                versions.clone(),
                |source, v| source.measure(&client, v, package),
            );
            eprintln!(
                "{package:?}: {:?}, selected {:?}",
                report.times, report.download
            );
            assert!(report.download.is_some());
        }
        assert!(versions.iter().all(Option::is_some));
    }
}
