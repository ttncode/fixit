//! Tray "Check for updates": the newest GitHub release, then its installer and signature, then a
//! check that fixit's release key signed it, then a silent install. Adapted from Chord's update.rs.

use minisign_verify::{PublicKey, Signature};

use crate::json;

const REPO: &str = "ttncode/fixit";
/// The second line of `minisign.pub`. The secret key lives only in the MINISIGN_SECRET_KEY secret.
const RELEASE_PUBLIC_KEY: &str = "RWS5msJs3UeFih9J9J+PwfLSwZWgvgoG8Al4XpWEz5/KAM3nKOg2b83P";

#[derive(Debug, Clone, PartialEq)]
pub struct Release {
    pub version: String,
    pub installer: String,
    pub signature: String,
}

/// Reads GitHub's "latest release" reply. `None` unless it names an installer and its signature.
pub fn parse_latest(reply: &str) -> Option<Release> {
    let release = json::parse(reply).ok()?;
    let version = release.get("tag_name")?.as_str()?.strip_prefix('v')?;
    numbers(version)?;

    // Only this repository's own downloads, so a tampered reply cannot point anywhere else.
    let installer = format!("https://github.com/{REPO}/releases/download/v{version}/fixit-setup-{version}.exe");
    let signature = format!("{installer}.minisig");
    let assets = release.get("assets")?;
    let urls: Vec<&str> =
        (0..).map_while(|i| assets.at(i)).filter_map(|asset| asset.get("browser_download_url")?.as_str()).collect();
    (urls.contains(&installer.as_str()) && urls.contains(&signature.as_str()))
        .then(|| Release { version: version.to_string(), installer, signature })
}

/// True when `latest` (e.g. "0.3.0") is a higher version than `current`.
pub fn is_newer(latest: &str, current: &str) -> bool {
    matches!((numbers(latest), numbers(current)), (Some(l), Some(c)) if l > c)
}

/// True when `current` is a newer MAJOR or MINOR than `previous`: the update is worth one notice.
pub fn is_feature_update(previous: &str, current: &str) -> bool {
    matches!((numbers(previous), numbers(current)), (Some(p), Some(c)) if c[..2] > p[..2])
}

fn numbers(version: &str) -> Option<Vec<u32>> {
    let parts = version.split('.').map(|n| n.parse::<u32>().ok()).collect::<Option<Vec<_>>>()?;
    (parts.len() == 3).then_some(parts)
}

/// A checksum alone proves nothing: whoever can replace the installer on the release page can
/// replace SHA256SUMS.txt beside it. Only the release key's signature counts.
pub fn verify_installer(installer: &[u8], signature: &str) -> Result<(), String> {
    verify_with_key(RELEASE_PUBLIC_KEY, installer, signature)
}

/// `false` refuses legacy (non-prehashed) signatures; minisign 0.10+ never makes them.
fn verify_with_key(public_key: &str, installer: &[u8], signature: &str) -> Result<(), String> {
    let key = PublicKey::from_base64(public_key).map_err(|e| format!("the release key is unreadable: {e}"))?;
    let signature = Signature::decode(signature).map_err(|e| format!("the update's signature is unreadable: {e}"))?;
    key.verify(installer, &signature, false)
        .map_err(|_| "the update is not signed by fixit's release key, so it was not installed".to_string())
}

/// The newest release when it is newer than this fixit, `None` when this one is the latest.
#[cfg(windows)]
pub fn newer_release() -> Result<Option<Release>, String> {
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let reply = curl(&["-H", "User-Agent: fixit", "-H", "Accept: application/vnd.github+json", &url])
        .map_err(|_| "GitHub could not be reached. Check the internet connection and try again.".to_string())?;
    let release = parse_latest(&reply).ok_or("GitHub's reply names no signed fixit installer.")?;
    Ok(is_newer(&release.version, env!("CARGO_PKG_VERSION")).then_some(release))
}

/// Downloads, verifies and starts the installer. It closes this fixit, then starts the new one.
#[cfg(windows)]
pub fn install(release: &Release) -> Result<(), String> {
    let installer_path = std::env::temp_dir().join(format!("fixit-setup-{}.exe", release.version));
    let signature_path = installer_path.with_extension("exe.minisig");
    let download = |url: &str, path: &std::path::Path| {
        curl(&["-o", &path.to_string_lossy(), url]).map(|_| ()).map_err(|_| "the download failed. Try again later.".to_string())
    };
    download(&release.installer, &installer_path)?;
    download(&release.signature, &signature_path)?;

    let installer = std::fs::read(&installer_path).map_err(|e| e.to_string())?;
    let signature = std::fs::read_to_string(&signature_path).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&signature_path);
    if let Err(e) = verify_installer(&installer, &signature) {
        let _ = std::fs::remove_file(&installer_path);
        return Err(e);
    }

    std::process::Command::new(&installer_path)
        .args(["/SILENT", "/SUPPRESSMSGBOXES", "/NORESTART"])
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("the installer did not start: {e}"))
}

/// stdout on success. Fails on HTTP errors too (`-f`).
#[cfg(windows)]
fn curl(args: &[&str]) -> Result<String, ()> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    // A bare `curl.exe` would run whatever copy comes first on PATH.
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let output = std::process::Command::new(format!(r"{root}\System32\curl.exe"))
        .args(["-sfL", "--max-time", "120"])
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|_| ())?;
    if output.status.success() { Ok(String::from_utf8_lossy(&output.stdout).into_owned()) } else { Err(()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REPLY: &str = r#"{"url":"x","tag_name": "v0.3.0","name":"fixit v0.3.0","assets":[
        {"name":"SHA256SUMS.txt","browser_download_url":"https://github.com/ttncode/fixit/releases/download/v0.3.0/SHA256SUMS.txt"},
        {"name":"fixit-setup-0.3.0.exe","browser_download_url":"https://github.com/ttncode/fixit/releases/download/v0.3.0/fixit-setup-0.3.0.exe"},
        {"name":"fixit-setup-0.3.0.exe.minisig","browser_download_url":"https://github.com/ttncode/fixit/releases/download/v0.3.0/fixit-setup-0.3.0.exe.minisig"}]}"#;

    #[test]
    fn feature_update_only_on_minor_or_major() {
        assert!(is_feature_update("0.1.1", "0.2.0"));
        assert!(is_feature_update("0.9.3", "1.0.0"));
        assert!(!is_feature_update("0.1.1", "0.1.2"));
        assert!(!is_feature_update("0.2.0", "0.1.5"));
        assert!(!is_feature_update("garbage", "0.2.0"));
    }

    #[test]
    fn reads_version_installer_and_signature() {
        let base = "https://github.com/ttncode/fixit/releases/download/v0.3.0/fixit-setup-0.3.0.exe";
        assert_eq!(
            parse_latest(REPLY),
            Some(Release { version: "0.3.0".into(), installer: base.into(), signature: format!("{base}.minisig") })
        );
    }

    #[test]
    fn rejects_installer_from_anywhere_but_this_repo() {
        let evil = REPLY.replace("github.com/ttncode/fixit/releases/download/v0.3.0/fixit-setup-0.3.0.exe\"", "evil.example/fixit-setup-0.3.0.exe\"");
        assert_eq!(parse_latest(&evil), None);
    }

    #[test]
    fn rejects_release_without_signature() {
        let unsigned = REPLY.replace(".exe.minisig", ".exe.sig");
        assert_eq!(parse_latest(&unsigned), None);
    }

    #[test]
    fn no_installer_or_garbage_is_none() {
        assert_eq!(parse_latest(r#"{"tag_name":"v0.3.0","assets":[]}"#), None);
        assert_eq!(parse_latest(r#"{"message":"Not Found"}"#), None);
        assert_eq!(parse_latest(r#"{"tag_name":"v0.3.0-beta.1","assets":[]}"#), None);
        assert_eq!(parse_latest(""), None);
    }

    #[test]
    fn compares_versions_numerically() {
        assert!(is_newer("0.3.0", "0.2.1"));
        assert!(is_newer("0.10.0", "0.9.9"));
        assert!(is_newer("1.0.0", "0.99.0"));
        assert!(!is_newer("0.2.1", "0.2.1"));
        assert!(!is_newer("0.2.0", "0.2.1"));
        assert!(!is_newer("garbage", "0.2.1"));
        assert!(!is_newer("1.0", "0.2.1"));
    }

    // Key and prehashed signature of b"test", from minisign-verify's own tests.
    const TEST_KEY: &str = "RWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO3";
    const TEST_SIGNATURE: &str = "untrusted comment: signature from minisign secret key
RUQf6LRCGA9i559r3g7V1qNyJDApGip8MfqcadIgT9CuhV3EMhHoN1mGTkUidF/z7SrlQgXdy8ofjb7bNJJylDOocrCo8KLzZwo=
trusted comment: timestamp:1556193335\tfile:test
y/rUw2y8/hOUYjZU71eHp/Wo1KZ40fGy2VJEDl34XMJM+TX48Ss/17u3IvIfbVR1FkZZSNCisQbuQY+bHwhEBg==";

    #[test]
    fn accepts_an_installer_signed_by_the_key() {
        assert_eq!(verify_with_key(TEST_KEY, b"test", TEST_SIGNATURE), Ok(()));
    }

    #[test]
    fn rejects_a_changed_installer() {
        assert!(verify_with_key(TEST_KEY, b"tampered", TEST_SIGNATURE).is_err());
    }

    #[test]
    fn rejects_an_unsigned_installer() {
        assert!(verify_with_key(TEST_KEY, b"test", "not a signature").is_err());
    }

    #[test]
    fn release_key_is_set_and_readable() {
        assert!(PublicKey::from_base64(RELEASE_PUBLIC_KEY).is_ok(), "set RELEASE_PUBLIC_KEY to the second line of minisign.pub");
    }
}
