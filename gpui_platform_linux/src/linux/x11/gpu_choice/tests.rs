use gpui::{DevicePixels, Scene, Size};
use x11rb::{
    connection::Connection as _,
    protocol::xproto::{self, ConnectionExt as _},
    xcb_ffi::XCBConnection,
};

use super::*;

const SIDE: u16 = 64;
/// The window's own background, seen until a frame covers it.
const UNDRAWN: u32 = 0xffff00ff;

fn adapter(
    backend: wgpu::Backend,
    device_type: wgpu::DeviceType,
    driver_info: &str,
) -> wgpu::AdapterInfo {
    wgpu::AdapterInfo {
        driver_info: driver_info.into(),
        ..wgpu::AdapterInfo::new(device_type, backend)
    }
}

#[test]
fn only_an_old_mesa_s_software_vulkan_gives_way() {
    use wgpu::{Backend, DeviceType};
    let old = "Mesa 23.2.1-1ubuntu3.1~22.04.4 (LLVM 15.0.7)";
    let software = adapter(Backend::Vulkan, DeviceType::Cpu, old);
    assert!(leaves_blank(&software, 32));
    assert!(!leaves_blank(&software, 24), "a 24-bit window is drawn");
    for (backend, device_type, driver_info) in [
        (Backend::Vulkan, DeviceType::IntegratedGpu, old),
        (Backend::Gl, DeviceType::Cpu, old),
        (
            Backend::Vulkan,
            DeviceType::Cpu,
            "Mesa 24.0.0 (LLVM 17.0.6)",
        ),
        (Backend::Vulkan, DeviceType::Cpu, "Mesa 25.2.8"),
        (Backend::Vulkan, DeviceType::Cpu, "5.0.0 (Swiftshader)"),
        (Backend::Vulkan, DeviceType::Cpu, "Mesa 23"),
        (Backend::Vulkan, DeviceType::Cpu, ""),
    ] {
        let kept = adapter(backend, device_type, driver_info);
        assert!(!leaves_blank(&kept, 32), "{kept:?}");
    }
}

/// A mapped 32-bit window on the X server of `DISPLAY`.
fn window(xcb: &XCBConnection, screen: usize) -> (xproto::Window, RawWindow) {
    let root = &xcb.setup().roots[screen];
    let visual = root
        .allowed_depths
        .iter()
        .find(|depth| depth.depth == 32)
        .expect("32-bit visuals")
        .visuals[0]
        .visual_id;
    let (id, colormap) = (
        xcb.generate_id().expect("an id"),
        xcb.generate_id().expect("an id"),
    );
    xcb.create_colormap(xproto::ColormapAlloc::NONE, colormap, root.root, visual)
        .expect("a colormap");
    let looks = xproto::CreateWindowAux::new()
        .background_pixel(UNDRAWN)
        .border_pixel(0)
        .colormap(colormap);
    let class = xproto::WindowClass::INPUT_OUTPUT;
    xcb.create_window(
        32, id, root.root, 0, 0, SIDE, SIDE, 0, class, visual, &looks,
    )
    .expect("a request")
    .check()
    .expect("a window");
    xcb.map_window(id)
        .expect("a request")
        .check()
        .expect("mapped");
    let raw = RawWindow {
        connection: as_raw_xcb_connection::AsRawXcbConnection::as_raw_xcb_connection(xcb) as *mut _,
        screen_id: screen,
        window_id: id,
        visual_id: visual,
    };
    (id, raw)
}

/// The window's pixels once a frame had time to arrive.
fn pixel(xcb: &XCBConnection, id: xproto::Window) -> u32 {
    std::thread::sleep(std::time::Duration::from_millis(500));
    let image = xcb
        .get_image(xproto::ImageFormat::Z_PIXMAP, id, 8, 8, 1, 1, !0)
        .expect("a request")
        .reply()
        .expect("the window's pixels");
    u32::from_ne_bytes(image.data[..4].try_into().expect("four bytes"))
}

fn config() -> WgpuSurfaceConfig {
    let side = DevicePixels(SIDE.into());
    WgpuSurfaceConfig {
        size: Size {
            width: side,
            height: side,
        },
        transparent: false,
        preferred_present_mode: None,
    }
}

/// Draws an empty frame until the window shows one.
fn shows(renderer: &mut WgpuRenderer, xcb: &XCBConnection, id: xproto::Window) -> bool {
    (0..4).any(|_| {
        renderer.draw(&Scene::default());
        pixel(xcb, id) != UNDRAWN
    })
}

/// An X server's connection with a context and a choice of its own, as each client has.
struct Client {
    /// Before the connection its objects use: fields drop in this order.
    contexts: GpuContext,
    choice: GpuChoice,
    screen: usize,
    xcb: XCBConnection,
}

impl Client {
    fn new() -> Self {
        let (xcb, screen) = XCBConnection::connect(None).expect("an X server");
        Self {
            xcb,
            screen,
            contexts: GpuContext::default(),
            choice: GpuChoice::default(),
        }
    }

    fn open(&self) -> (xproto::Window, RawWindow, WgpuRenderer) {
        let (id, raw) = window(&self.xcb, self.screen);
        let renderer = self
            .choice
            .renderer(self.contexts.clone(), &raw, config(), None, 32)
            .expect("a renderer");
        (id, raw, renderer)
    }

    fn adapter(&self) -> wgpu::AdapterInfo {
        let contexts = self.contexts.borrow();
        contexts.as_ref().expect("a context").adapter.get_info()
    }

    /// Ends the device and the shared context: no driver can be asked to lose its own.
    fn lose(&self) {
        let ended = self.contexts.borrow_mut().take().expect("a context");
        ended.device.destroy();
    }
}

#[test]
#[ignore = "needs an X server and a driver; each Mesa's container runs it"]
fn a_frame_reaches_a_32_bit_window_and_does_again_after_a_lost_device() {
    let client = Client::new();
    let mut windows = [client.open(), client.open()];
    let adapter = client.adapter();
    println!(
        "{:?} {:?} {}",
        adapter.backend, adapter.device_type, adapter.driver_info
    );
    for (id, _, renderer) in &mut windows {
        assert!(shows(renderer, &client.xcb, *id), "a window stays blank");
    }
    if !client.choice.opengl_instead.get() {
        return;
    }
    client.lose();
    // Each still holds its surface, as it does when a device is lost.
    for (id, raw, renderer) in &mut windows {
        let clear = client.xcb.clear_area(false, *id, 0, 0, SIDE, SIDE);
        clear.expect("a request").check().expect("cleared");
        client
            .choice
            .recover(renderer, &client.contexts, raw, || Ok(config()))
            .expect("the device comes back");
        assert!(
            shows(renderer, &client.xcb, *id),
            "blank after a lost device"
        );
    }
    let remade = client.adapter();
    assert_eq!(
        (remade.backend, remade.driver_info),
        (adapter.backend, adapter.driver_info)
    );
}

#[test]
#[ignore = "needs an X server and a driver; each Mesa's container runs it"]
fn one_client_s_choice_is_not_another_s() {
    let chosen = Client::new();
    let _window = chosen.open();
    let other = Client::new();
    assert!(!other.choice.opengl_instead.get());
    // With nothing chosen, recovery is the renderer's own: it asks for no config.
    let (_, raw) = window(&other.xcb, other.screen);
    let mut plain = WgpuRenderer::new(other.contexts.clone(), &raw, config(), None).expect("one");
    other.lose();
    // Whether a device comes back is the driver's to say.
    let _ = other.choice.recover(&mut plain, &other.contexts, &raw, || {
        unreachable!("not asked")
    });
}

#[test]
#[ignore = "needs an X server and a driver; each Mesa's container runs it"]
fn a_renderer_opengl_cannot_give_leaves_the_first_context() {
    let client = Client::new();
    let (_, raw) = window(&client.xcb, client.screen);
    drop(WgpuRenderer::new(client.contexts.clone(), &raw, config(), None).expect("one"));
    let before = client.adapter();
    let asked = Cell::new(false);
    let refused = || {
        asked.set(true);
        anyhow::bail!("the last surface failed")
    };
    let built = client
        .choice
        .on_opengl(&client.contexts, &raw, &config(), refused);
    assert!(asked.get(), "OpenGL's own trial failed first");
    assert!(built.is_err() && !client.choice.opengl_instead.get());
    assert_eq!(client.adapter().backend, before.backend);
    WgpuRenderer::new(client.contexts, &raw, config(), None).expect("the first serves on");
}
