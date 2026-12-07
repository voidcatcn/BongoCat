use std::time::Duration;

use serde::Deserialize;

const DIRECT_API: &str = "https://api.github.com/repos/voidcatcn/BongoCat/releases/latest";
const MIRROR_API: &str =
    "https://gh.meali.top/api.github.com/repos/voidcatcn/BongoCat/releases/latest";
const MIRROR_PREFIX: &str = "https://gh.meali.top/";
const RELEASES_BASE: &str = "https://github.com/voidcatcn/BongoCat/releases";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateInfo {
    pub latest_version: String,
    pub download_url: String,
    pub accelerated: bool,
}

#[derive(Debug, Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Debug, Deserialize)]
struct Asset {
    name: String,
}

pub fn check() -> Result<Option<UpdateInfo>, String> {
    let accelerated = china_region();
    let release = fetch_release(accelerated)?;
    let tag = canonical_release_tag(&release.tag_name)
        .ok_or_else(|| format!("更新服务返回了无效版本号：{}", release.tag_name))?;
    if !is_newer(&tag, env!("CARGO_PKG_VERSION")) {
        return Ok(None);
    }
    let download_url = platform_asset_name(&release.assets, &tag)
        .map(|asset| release_download_url(&tag, asset))
        .unwrap_or_else(|| release_page_url(&tag));
    let download_url = proxy_url(&download_url, accelerated);
    Ok(Some(UpdateInfo {
        latest_version: tag.trim_start_matches(['v', 'V']).to_owned(),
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
    const OFFICIAL_PREFIX: &str = "https://github.com/voidcatcn/BongoCat/releases/";
    url.strip_prefix(OFFICIAL_PREFIX)
        .map(|rest| format!("{MIRROR_PREFIX}github.com/voidcatcn/BongoCat/releases/{rest}"))
        .unwrap_or_else(|| url.to_owned())
}

fn canonical_release_tag(tag: &str) -> Option<String> {
    let version = tag
        .strip_prefix(['v', 'V'])
        .unwrap_or(tag)
        .trim_matches(|character: char| character.is_ascii_whitespace());
    if version.is_empty()
        || version.split('.').any(|part| {
            part.is_empty() || !part.chars().all(|character| character.is_ascii_digit())
        })
    {
        return None;
    }
    Some(format!("v{version}"))
}

fn release_page_url(tag: &str) -> String {
    format!("{RELEASES_BASE}/tag/{tag}")
}

fn release_download_url(tag: &str, asset: &str) -> String {
    format!("{RELEASES_BASE}/download/{tag}/{asset}")
}

fn platform_asset_name<'a>(assets: &'a [Asset], tag: &str) -> Option<&'a str> {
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
    preferred.iter().find_map(|name| {
        assets
            .iter()
            .find(|asset| asset.name == *name)
            .map(|asset| asset.name.as_str())
    })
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
        assert_eq!(
            proxy_url("https://example.com/file", true),
            "https://example.com/file"
        );
    }

    #[test]
    fn release_tags_are_strictly_canonicalized() {
        assert_eq!(canonical_release_tag("v1.2.3"), Some("v1.2.3".to_owned()));
        assert_eq!(canonical_release_tag("1.2.3"), Some("v1.2.3".to_owned()));
        assert_eq!(canonical_release_tag("v1.2.beta"), None);
        assert_eq!(canonical_release_tag("../../malicious"), None);
        assert_eq!(canonical_release_tag("v1..3"), None);
        assert_eq!(canonical_release_tag(""), None);
    }

    #[test]
    fn asset_choice_ignores_server_supplied_urls() {
        let assets = vec![
            Asset {
                name: "BongoCat-v0.2.0-linux-x86_64.tar.gz".to_owned(),
            },
            Asset {
                name: "BongoCat-v0.2.0-macos-universal.zip".to_owned(),
            },
            Asset {
                name: "BongoCat.Setup.0.2.0.exe".to_owned(),
            },
            Asset {
                name: "BongoCat-v0.2.0-windows-x86_64.exe".to_owned(),
            },
        ];
        let selected = platform_asset_name(&assets, "v0.2.0").unwrap();
        if cfg!(target_os = "windows") {
            assert_eq!(selected, "BongoCat.Setup.0.2.0.exe");
        } else if cfg!(target_os = "macos") {
            assert_eq!(selected, "BongoCat-v0.2.0-macos-universal.zip");
        } else {
            assert_eq!(selected, "BongoCat-v0.2.0-linux-x86_64.tar.gz");
        }
    }

    #[test]
    fn download_urls_always_target_the_official_repository() {
        assert_eq!(
            release_download_url("v1.2.3", "asset.exe"),
            "https://github.com/voidcatcn/BongoCat/releases/download/v1.2.3/asset.exe"
        );
        assert_eq!(
            release_page_url("v1.2.3"),
            "https://github.com/voidcatcn/BongoCat/releases/tag/v1.2.3"
        );
    }
}
