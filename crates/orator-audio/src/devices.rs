use cpal::traits::{DeviceTrait, HostTrait};

#[cfg(target_os = "linux")]
fn parse_pactl_devices(kind: &str, skip_monitors: bool) -> Vec<(String, String)> {
    let Ok(output) = std::process::Command::new("pactl")
        .args(["list", kind])
        .output()
    else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }

    let text = String::from_utf8_lossy(&output.stdout);
    let mut devices = Vec::new();
    let mut current_name: Option<String> = None;

    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(name) = trimmed.strip_prefix("Name: ") {
            current_name = Some(name.trim().to_string());
        } else if let Some(desc) = trimmed.strip_prefix("Description: ")
            && let Some(name) = current_name.take()
        {
            if skip_monitors && name.contains(".monitor") {
                continue;
            }
            devices.push((name, desc.trim().to_string()));
        }
    }
    devices
}

pub fn list_input_devices() -> Vec<String> {
    #[cfg(target_os = "linux")]
    {
        let pw = parse_pactl_devices("sources", true);
        if !pw.is_empty() {
            return pw.into_iter().map(|(_, desc)| desc).collect();
        }
    }

    let host = cpal::default_host();
    let mut names = Vec::new();
    if let Ok(devices) = host.input_devices() {
        for dev in devices {
            if let Ok(name) = dev.name() {
                names.push(name);
            }
        }
    }
    if names.is_empty() {
        names.push("No microphone detected".to_string());
    }
    names
}

pub fn list_output_devices() -> Vec<String> {
    #[cfg(target_os = "linux")]
    {
        let pw = parse_pactl_devices("sinks", false);
        if !pw.is_empty() {
            return pw.into_iter().map(|(_, desc)| desc).collect();
        }
    }

    let host = cpal::default_host();
    let mut names = Vec::new();
    if let Ok(devices) = host.output_devices() {
        for dev in devices {
            if let Ok(name) = dev.name() {
                names.push(name);
            }
        }
    }
    if names.is_empty() {
        names.push("No audio output detected".to_string());
    }
    names
}

pub fn set_active_input_device(description: &str) {
    #[cfg(target_os = "linux")]
    {
        for (name, desc) in parse_pactl_devices("sources", true) {
            if desc == description {
                let _ = std::process::Command::new("pactl")
                    .args(["set-default-source", &name])
                    .status();
                break;
            }
        }
    }
    #[cfg(not(target_os = "linux"))]
    let _ = description;
}

pub fn set_active_output_device(description: &str) {
    #[cfg(target_os = "linux")]
    {
        for (name, desc) in parse_pactl_devices("sinks", false) {
            if desc == description {
                let _ = std::process::Command::new("pactl")
                    .args(["set-default-sink", &name])
                    .status();
                break;
            }
        }
    }
    #[cfg(not(target_os = "linux"))]
    let _ = description;
}
