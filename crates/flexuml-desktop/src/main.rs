// Prevents an additional console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    disable_webkit_dmabuf_on_nvidia();
    prefer_nvidia_egl_in_snap();
    flexuml_desktop_lib::run();
}

/// WebKitGTK's DMABUF renderer shows blank windows or crashes on the NVIDIA
/// proprietary driver under X11. On those hosts fall back to the non-DMABUF
/// path. On Wayland the NVIDIA DMABUF path works and is needed for hardware
/// acceleration: disabling it forces software rendering (about 12 fps instead
/// of 60 fps while scrolling). Elsewhere this is a no-op. Runs before any
/// thread is spawned, so set_var is sound.
#[cfg(target_os = "linux")]
fn disable_webkit_dmabuf_on_nvidia() {
    if !std::path::Path::new("/proc/driver/nvidia/version").exists()
        || std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_some()
        || uses_wayland()
    {
        return;
    }
    std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
}

/// True when GDK will pick Wayland for this session.
#[cfg(target_os = "linux")]
fn uses_wayland() -> bool {
    let has_wayland_display =
        std::env::var_os("WAYLAND_DISPLAY").is_some_and(|value| !value.is_empty());
    if !has_wayland_display {
        return false;
    }
    match std::env::var("GDK_BACKEND") {
        Ok(backends) if !backends.trim().is_empty() => backends
            .split(',')
            .next()
            .is_some_and(|first| first.trim().eq_ignore_ascii_case("wayland")),
        _ => true,
    }
}

#[cfg(not(target_os = "linux"))]
fn disable_webkit_dmabuf_on_nvidia() {}

/// Inside the snap, glvnd lists both the host NVIDIA vendor and the Mesa
/// vendor of the GNOME platform. When NVIDIA is the only GPU, Mesa probes it
/// anyway and prints "failed to create dri2 screen" warnings. Point glvnd and
/// GBM at the NVIDIA driver alone. Hybrid machines (an Intel or AMD GPU next
/// to NVIDIA) are left alone, since the display may run on the other GPU.
#[cfg(target_os = "linux")]
fn prefer_nvidia_egl_in_snap() {
    use std::{env, fs, path::Path};
    if env::var_os("SNAP").is_none() || env::var_os("__EGL_VENDOR_LIBRARY_FILENAMES").is_some() {
        return;
    }
    let vendor_json = Path::new("/var/lib/snapd/lib/glvnd/egl_vendor.d/10_nvidia.json");
    if !vendor_json.exists() || !only_nvidia_gpus() {
        return;
    }
    env::set_var("__EGL_VENDOR_LIBRARY_FILENAMES", vendor_json);
    let gbm = Path::new("/var/lib/snapd/lib/gl/gbm");
    if gbm.is_dir() {
        let joined = match env::var_os("GBM_BACKENDS_PATH") {
            Some(rest) if !rest.is_empty() => {
                let mut value = gbm.as_os_str().to_owned();
                value.push(":");
                value.push(rest);
                value
            }
            _ => gbm.as_os_str().to_owned(),
        };
        env::set_var("GBM_BACKENDS_PATH", joined);
    }

    fn only_nvidia_gpus() -> bool {
        let Ok(entries) = fs::read_dir("/sys/class/drm") else {
            return false;
        };
        let mut vendors = entries
            .flatten()
            .filter(|entry| {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                name.starts_with("card") && !name.contains('-')
            })
            .filter_map(|entry| fs::read_to_string(entry.path().join("device/vendor")).ok())
            .map(|vendor| vendor.trim().to_ascii_lowercase())
            .peekable();
        vendors.peek().is_some() && vendors.all(|vendor| vendor == "0x10de")
    }
}

#[cfg(not(target_os = "linux"))]
fn prefer_nvidia_egl_in_snap() {}
