use std::path::PathBuf;
use std::process::Command;

#[derive(Debug, Clone)]
pub struct DiscoveredLv2Plugin {
    pub name: String,
    pub uri: String,
    pub bundle_path: String,
    pub gst_element: Option<String>,
}

/// Discover real installed LV2 plugins on the host (`lv2ls` + standard LV2 directories)
/// and check whether GStreamer's `lv2` bridge is available for live processing.
pub fn discover_lv2_plugins() -> Vec<DiscoveredLv2Plugin> {
    let mut out = Vec::new();

    if let Ok(res) = Command::new("lv2ls").output() {
        if res.status.success() {
            let text = String::from_utf8_lossy(&res.stdout);
            for uri in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
                let name = uri
                    .rsplit(['/', '#'])
                    .next()
                    .unwrap_or(uri)
                    .replace(['-', '_'], " ");
                out.push(DiscoveredLv2Plugin {
                    name,
                    uri: uri.to_string(),
                    bundle_path: "system (lv2ls)".into(),
                    gst_element: uri_to_gst_lv2_name(uri),
                });
            }
        }
    }

    if out.is_empty() {
        let mut dirs = vec![
            PathBuf::from("/usr/lib64/lv2"),
            PathBuf::from("/usr/lib/lv2"),
            PathBuf::from("/usr/local/lib/lv2"),
            PathBuf::from("/Library/Audio/Plug-Ins/LV2"),
        ];
        if let Ok(home) = std::env::var("HOME") {
            dirs.push(PathBuf::from(&home).join(".lv2"));
        }
        for dir in dirs {
            if let Ok(entries) = std::fs::read_dir(&dir) {
                for e in entries.flatten() {
                    let p = e.path();
                    if p.extension().and_then(|s| s.to_str()) == Some("lv2") {
                        let name = p
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or("LV2 Plugin")
                            .to_string();
                        out.push(DiscoveredLv2Plugin {
                            name: name.clone(),
                            uri: format!("urn:lv2:{name}"),
                            bundle_path: p.to_string_lossy().to_string(),
                            gst_element: None,
                        });
                    }
                }
            }
        }
    }

    out.truncate(128);
    out
}

/// Check if GStreamer `lv2` plugin host is available on this machine.
pub fn is_gst_lv2_host_available() -> bool {
    Command::new("gst-inspect-1.0")
        .arg("lv2")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn uri_to_gst_lv2_name(uri: &str) -> Option<String> {
    if uri.is_empty() {
        return None;
    }
    let clean: String = uri
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' })
        .collect();
    Some(format!("lv2-{clean}"))
}
