use super::types::{PackFile, TRUSTED_DOWNLOAD_HOSTS};

/// Host part of an `https://` URL, lowercased. Returns None for garbage.
pub(crate) fn host_of(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://")?;
    let end = rest
        .find(|c| ['/', '?', '#', ':'].contains(&c))
        .unwrap_or(rest.len());
    let host = rest[..end].to_ascii_lowercase();
    if host.is_empty() {
        None
    } else {
        Some(host)
    }
}

pub(crate) fn host_is_trusted(host: &str) -> bool {
    TRUSTED_DOWNLOAD_HOSTS
        .iter()
        .any(|trusted| host == *trusted || host.ends_with(&format!(".{trusted}")))
}

/// One warning per distinct untrusted mirror host in the file list.
pub(crate) fn untrusted_host_warnings(files: &[PackFile]) -> Vec<String> {
    let mut hosts: Vec<String> = Vec::new();
    for file in files {
        for url in &file.downloads {
            if let Some(host) = host_of(url) {
                if !host_is_trusted(&host) && !hosts.contains(&host) {
                    hosts.push(host);
                }
            }
        }
    }
    hosts
        .into_iter()
        .map(|host| {
            format!("untrusted download host {host}, files still install after hash verification")
        })
        .collect()
}
