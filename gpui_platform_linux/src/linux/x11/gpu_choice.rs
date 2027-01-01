//! The renderer's own choice of GPU, but for one driver that leaves X11 windows blank.

use std::{cell::Cell, rc::Rc};

use gpui_renderer_wgpu::{
    CompositorGpuHint, GpuContext, WgpuContext, WgpuRenderer, WgpuSurfaceConfig, wgpu,
};
use raw_window_handle::HasWindowHandle as _;

use super::window::RawWindow;

/// What one X11 client's windows share of the choice; it holds nothing of the GPU.
#[derive(Clone, Default)]
pub(crate) struct GpuChoice {
    /// OpenGL took the place of a software Vulkan, as it must again after a lost device.
    opengl_instead: Rc<Cell<bool>>,
}

impl GpuChoice {
    /// What [`WgpuRenderer::new`] gives, on OpenGL where its Vulkan would draw nothing.
    pub(super) fn renderer(
        &self,
        gpu_context: GpuContext,
        window: &RawWindow,
        config: WgpuSurfaceConfig,
        compositor_gpu: Option<CompositorGpuHint>,
        depth: u8,
    ) -> anyhow::Result<WgpuRenderer> {
        let is_first = gpu_context.borrow().is_none();
        let again = copy(&config);
        let renderer = WgpuRenderer::new(gpu_context.clone(), window, config, compositor_gpu)?;
        let leaves_blank = is_first
            && gpu_context
                .borrow()
                .as_ref()
                .is_some_and(|context| leaves_blank(&context.adapter.get_info(), depth));
        if !leaves_blank {
            return Ok(renderer);
        }
        // One window holds one surface: Vulkan's goes before OpenGL's comes.
        drop(renderer);
        let build = || WgpuRenderer::new(gpu_context.clone(), window, copy(&again), compositor_gpu);
        match self.on_opengl(&gpu_context, window, &again, build) {
            Ok(renderer) => {
                log::info!("x11: this Mesa's software Vulkan leaves windows blank; OpenGL draws");
                Ok(renderer)
            }
            Err(error) => {
                log::warn!(
                    "x11: this Mesa's software Vulkan leaves windows blank, and OpenGL does not serve: {error:#}"
                );
                build()
            }
        }
    }

    /// `build`'s renderer on a context of OpenGL alone; a failure puts the context back.
    fn on_opengl(
        &self,
        gpu_context: &GpuContext,
        window: &RawWindow,
        config: &WgpuSurfaceConfig,
        build: impl FnOnce() -> anyhow::Result<WgpuRenderer>,
    ) -> anyhow::Result<WgpuRenderer> {
        let before = gpu_context.borrow_mut().take();
        let built = opengl(window, config).and_then(|context| {
            *gpu_context.borrow_mut() = Some(context);
            build()
        });
        match &built {
            Ok(_) => self.opengl_instead.set(true),
            Err(_) => *gpu_context.borrow_mut() = before,
        }
        built
    }

    /// [`WgpuRenderer::recover`], which takes no software device; where OpenGL was chosen here, its
    /// context is remade first, with what `config` tells.
    pub(super) fn recover(
        &self,
        renderer: &mut WgpuRenderer,
        gpu_context: &GpuContext,
        window: &RawWindow,
        config: impl FnOnce() -> anyhow::Result<WgpuSurfaceConfig>,
    ) -> anyhow::Result<()> {
        let is_lost = |context: &WgpuContext| context.device_lost();
        if self.opengl_instead.get() && gpu_context.borrow().as_ref().is_none_or(is_lost) {
            let config = config()?;
            // EGL gives a window one surface, and the lost one still holds it.
            renderer.unconfigure_surface();
            *gpu_context.borrow_mut() = None;
            *gpu_context.borrow_mut() = Some(opengl(window, &config)?);
        }
        renderer.recover(window)
    }
}

fn copy(config: &WgpuSurfaceConfig) -> WgpuSurfaceConfig {
    WgpuSurfaceConfig {
        size: config.size,
        transparent: config.transparent,
        preferred_present_mode: config.preferred_present_mode,
    }
}

/// A context on OpenGL alone, tried on `window`.
fn opengl(window: &RawWindow, config: &WgpuSurfaceConfig) -> anyhow::Result<WgpuContext> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::GL,
        flags: wgpu::InstanceFlags::default(),
        backend_options: wgpu::BackendOptions::default(),
        memory_budget_thresholds: wgpu::MemoryBudgetThresholds::default(),
        display: Some(Box::new(*window)),
    });
    let target = wgpu::SurfaceTargetUnsafe::RawHandle {
        raw_display_handle: None,
        raw_window_handle: window.window_handle()?.as_raw(),
    };
    // Safety: the surface ends with this function, and the caller's window outlives it.
    let surface = unsafe { instance.create_surface_unsafe(target)? };
    WgpuContext::new(instance, &surface, config, None)
}

/// Before 24.0 Mesa's software Vulkan hands X11 each frame as 24 bits deep, and X11 refuses it for a 32-bit window.
fn leaves_blank(adapter: &wgpu::AdapterInfo, depth: u8) -> bool {
    depth == 32
        && adapter.backend == wgpu::Backend::Vulkan
        && adapter.device_type == wgpu::DeviceType::Cpu
        && mesa_major(&adapter.driver_info).is_some_and(|major| major < 24)
}

/// 22 of `Mesa 22.3.6 (LLVM 15.0.6)`; none for another driver.
fn mesa_major(driver_info: &str) -> Option<u32> {
    let version = driver_info.strip_prefix("Mesa ")?;
    version.split_once('.')?.0.parse().ok()
}

#[cfg(test)]
mod tests;
