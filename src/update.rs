use std::time::Duration;

use serde::Deserialize;

const DIRECT_API: &str = "https://api.github.com/repos/voidcatcn/BongoCat/releases/latest";
const MIRROR_API: &str =
    "https://gh.meali.top/api.github.com/repos/voidcatcn/BongoCat/releases/latest";
const MIRROR_PREFIX: &str = "https://gh.meali.top/";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateInfo {
    pub latest_version: String,
    pub download_url: String,
    pub accelerated: bool,
}

#[derive(Debug, Deserialize)]
struct Release {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Debug, Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
}

pub fn check() -> Result<Option<UpdateInfo>, String> {
    let accelerated = china_region();
    let release = fetch_release(accelerated)?;
    if !is_newer(&release.tag_name, env!("CARGO_PKG_VERSION")) {
        return Ok(None);
    }
    let release_url = proxy_url(&release.html_url, accelerated);
    let download_url = platform_asset(&release.assets, &release.tag_name)
        .map(|asset| proxy_url(&asset.browser_download_url, accelerated))
        .unwrap_or_else(|| release_url.clone());
    Ok(Some(UpdateInfo {
        latest_version: release.tag_name.trim_start_matches(['v', 'V']).to_owned(),
        download_url,
        accelerated,
    }))
}

fn fetch_release(accelerated: bool) -> Result<Release, String> {
    let urls = if accelerated {
        vec![MIRROR_API, DIRECT_API]
    } else {
        vec![DIRECT_API]
    };
    let mut errors = Vec::new();
    for url in urls {
        match fetch_one(url) {
            Ok(release) => return Ok(release),
            Err(error) => errors.push(format!("{url}: {error}")),
        }
    }
    Err(errors.join("；"))
}

fn fetch_one(url: &str) -> Result<Release, String> {
    let user_agent = concat!("BongoCat/", env!("CARGO_PKG_VERSION"));
    let response = ureq::get(url)
        .set("User-Agent", user_agent)
        .set("Accept", "application/vnd.github+json")
        .timeout(Duration::from_secs(12))
        .call()
        .map_err(|error| error.to_string())?;
    response.into_json().map_err(|error| error.to_string())
}

fn china_region() -> bool {
    if let Ok(region) = std::env::var("BONGOCAT_UPDATE_REGION") {
        return matches!(region.to_ascii_lowercase().as_str(), "cn" | "china");
    }
    sys_locale::get_locale().is_some_and(|locale| {
        let locale = locale.to_ascii_lowercase().replace('_', "-");
        locale == "zh-cn" || locale.starts_with("zh-hans-cn")
    })
}

fn proxy_url(url: &str, accelerated: bool) -> String {
    if !accelerated {
        return url.to_owned();
    }
    url.strip_prefix("https://")
        .map(|rest| format!("{MIRROR_PREFIX}{rest}"))
        .unwrap_or_else(|| url.to_owned())
}

fn platform_asset<'a>(assets: &'a [Asset], tag: &str) -> Option<&'a Asset> {
    let version = tag.trim_start_matches(['v', 'V']);
    let preferred = if cfg!(target_os = "windows") {
        vec![
            format!("BongoCat.Setup.{version}.exe"),
            format!("BongoCat-v{version}-windows-x86_64.exe"),
        ]
    } else if cfg!(target_os = "macos") {
        vec![format!("BongoCat-v{version}-macos-universal.zip")]
    } else {
        vec![format!("BongoCat-v{version}-linux-x86_64.tar.gz")]
    };
    preferred
        .iter()
        .find_map(|name| assets.iter().find(|asset| asset.name == *name))
}

fn is_newer(latest: &str, current: &str) -> bool {
    let mut latest = version_parts(latest);
    let mut current = version_parts(current);
    let length = latest.len().max(current.len());
    latest.resize(length, 0);
    current.resize(length, 0);
    latest > current
}

fn version_parts(version: &str) -> Vec<u64> {
    version
        .trim_start_matches(['v', 'V'])
        .split('.')
        .map(|part| {
            part.chars()
                .take_while(|character| character.is_ascii_digit())
                .collect::<String>()
                .parse()
                .unwrap_or_default()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore]
    fn live_release_check_reaches_the_api() {
        let result = check();
        assert!(result.is_ok(), "{result:?}");
    }

    #[test]
    fn version_comparison_handles_v_prefix_and_missing_parts() {
        assert!(is_newer("v0.2.0", "0.1.9"));
        assert!(is_newer("0.1.3", "0.1.2"));
        assert!(!is_newer("v0.1.2", "0.1.2"));
        assert!(!is_newer("0.1.1", "0.1.2"));
    }

    #[test]
    fn mirror_url_uses_the_mainland_accelerator_format() {
        assert_eq!(
            proxy_url(
                "https://github.com/voidcatcn/BongoCat/releases/download/v0.1.2/file.zip",
                true
            ),
            "https://gh.meali.top/github.com/voidcatcn/BongoCat/releases/download/v0.1.2/file.zip"
        );
        assert_eq!(
            proxy_url("https://example.com/file", false),
            "https://example.com/file"
        );
    }

    #[test]
    fn platform_asset_chooses_the_release_for_this_target() {
        let assets = vec![
            Asset {
                name: "BongoCat-v0.2.0-linux-x86_64.tar.gz".to_owned(),
                browser_download_url: "linux".to_owned(),
            },
            Asset {
                name: "BongoCat-v0.2.0-macos-universal.zip".to_owned(),
                browser_download_url: "mac".to_owned(),
            },
            Asset {
                name: "BongoCat.Setup.0.2.0.exe".to_owned(),
                browser_download_url: "setup".to_owned(),
            },
            Asset {
                name: "BongoCat-v0.2.0-windows-x86_64.exe".to_owned(),
                browser_download_url: "windows".to_owned(),
            },
        ];
        let selected = platform_asset(&assets, "v0.2.0").unwrap();
        if cfg!(target_os = "windows") {
            assert_eq!(selected.browser_download_url, "setup");
        } else if cfg!(target_os = "macos") {
            assert_eq!(selected.browser_download_url, "mac");
        } else {
            assert_eq!(selected.browser_download_url, "linux");
        }
    }
}
