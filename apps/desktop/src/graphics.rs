//! Platform graphics initialization, before any driver is loaded.

use eframe::egui_wgpu::WgpuConfiguration;
#[cfg(target_os = "windows")]
use eframe::egui_wgpu::{WgpuSetup, WgpuSetupCreateNew};
#[cfg(target_os = "windows")]
use eframe::wgpu::Backends;

#[cfg(target_os = "windows")]
pub(crate) fn configuration(requested: Option<Backends>) -> WgpuConfiguration {
    let mut setup = WgpuSetupCreateNew::without_display_handle();
    // Some Intel Vulkan drivers crash with an access violation during
    // initialization, before wgpu can return an error or try another adapter.
    // Exclude Vulkan at instance creation, not just during adapter selection.
    // OpenGL stays for GPUs wgpu doesn't drive through DirectX 12, such as
    // Intel Haswell; where both work, wgpu picks DirectX 12.
    // Keep WGPU_BACKEND available as an explicit diagnostic override.
    setup.instance_descriptor.backends = requested.unwrap_or(Backends::DX12 | Backends::GL);
    WgpuConfiguration {
        wgpu_setup: WgpuSetup::CreateNew(setup),
        ..WgpuConfiguration::default().with_surface_config(eframe::SurfaceConfig::LOW_LATENCY)
    }
}

#[cfg(target_os = "macos")]
pub(crate) fn wgpu_options() -> WgpuConfiguration {
    // Quartz Compositor always composites windows on macOS, so disabling
    // displaySync prevents Metal's `nextDrawable()` from stalling the AppKit
    // main thread during rapid Cmd+Tab occlusion transitions without tearing.
    WgpuConfiguration::default().with_surface_config(eframe::SurfaceConfig {
        present_mode: eframe::wgpu::PresentMode::Immediate,
        desired_maximum_frame_latency: Some(1),
    })
}

#[cfg(all(test, target_os = "windows"))]
mod tests {
    use super::*;

    #[test]
    fn default_instance_excludes_the_crashing_vulkan_driver() {
        let WgpuSetup::CreateNew(setup) = configuration(None).wgpu_setup else {
            panic!("startup must configure a new instance");
        };
        assert_eq!(
            setup.instance_descriptor.backends,
            Backends::DX12 | Backends::GL
        );
        assert!(
            !setup
                .instance_descriptor
                .backends
                .contains(Backends::VULKAN)
        );
    }

    #[test]
    fn explicit_backend_override_is_preserved() {
        let requested = Backends::VULKAN | Backends::GL;
        let WgpuSetup::CreateNew(setup) = configuration(Some(requested)).wgpu_setup else {
            panic!("startup must configure a new instance");
        };
        assert_eq!(setup.instance_descriptor.backends, requested);
    }
}
