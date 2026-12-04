#![allow(unsafe_code)]

use objc2_core_foundation::CFRetained;
use objc2_io_surface::IOSurfaceRef;
use objc2_metal::{
    MTLDevice, MTLPixelFormat, MTLStorageMode, MTLTextureDescriptor, MTLTextureType,
    MTLTextureUsage,
};
use render_api::NativeFrame;

use super::{BYTES_PER_PIXEL, FORMAT, Refused, Source, frame_descriptor};
use crate::GpuContext;

/// The four characters an `IOSurface` of BGRA pixels names its format with
/// (`kCVPixelFormatType_32BGRA`).
pub(super) const BGRA: u32 = u32::from_be_bytes(*b"BGRA");

#[link(name = "IOSurface", kind = "framework")]
unsafe extern "C" {
    /// The surface a send right names (+1: the caller releases it), or null.
    fn IOSurfaceLookupFromMachPort(port: u32) -> *mut IOSurfaceRef;
}

/// The surface, held while its texture is read.
#[derive(Clone)]
pub(super) struct Keep(#[expect(dead_code, reason = "held for its drop")] CFRetained<IOSurfaceRef>);

// SAFETY: an `IOSurface` is made to be shared across threads and processes (its
// retain count is atomic); it's only held here, its properties read, never written.
unsafe impl Send for Keep {}
// SAFETY: as above: nothing of it changes through a shared reference.
unsafe impl Sync for Keep {}

/// Any GPU: an `IOSurface` is shared across a Mac's GPUs by the system.
pub(super) fn adapter(_device: &wgpu::Device) -> Option<render_api::GpuAdapter> {
    None
}

/// Whether `surface` holds a frame of `size` in BGRA, one plane: what the engine said.
pub(super) fn matches(surface: &IOSurfaceRef, size: wgpu::Extent3d) -> bool {
    surface.width() == size.width as usize
        && surface.height() == size.height as usize
        && surface.pixel_format() == BGRA
        && surface.bytes_per_element() == BYTES_PER_PIXEL as usize
        && surface.plane_count() == 0
}

/// The frame's `IOSurface` as a wgpu texture (Metal only), opened once per surface and
/// kept for `image`'s next frames; refused if it isn't a BGRA surface of `size`.
pub(super) fn open(
    ctx: &GpuContext,
    image: u64,
    (native, size): (NativeFrame, wgpu::Extent3d),
) -> Result<Source, Refused> {
    let NativeFrame::MacSurfacePort(port) = native else { return Err(Refused::NoSurface) };
    // SAFETY: a send right we hold for the call; the surface comes retained (+1).
    let surface = std::ptr::NonNull::new(unsafe { IOSurfaceLookupFromMachPort(port) })
        .ok_or(Refused::NoSurface)?;
    // SAFETY: the +1 reference is taken over (released with `surface`).
    let surface = unsafe { CFRetained::from_raw(surface) };
    if !matches(&surface, size) {
        return Err(Refused::NotAsTold);
    }
    let id = u64::from(surface.id());
    if let Some(kept) = ctx.state().sources.get(image, id, size) {
        return Ok(kept);
    }
    let source = texture(&ctx.device, surface, size).ok_or(Refused::NoTexture)?;
    ctx.state().sources.put((image, id), (size, source.clone()));
    Ok(source)
}

/// `surface` (checked: BGRA, `size`) as a wgpu texture to copy from.
fn texture(
    device: &wgpu::Device,
    surface: CFRetained<IOSurfaceRef>,
    size: wgpu::Extent3d,
) -> Option<Source> {
    let descriptor = MTLTextureDescriptor::new();
    // SAFETY: a plain 2D texture's description, the surface's size and format.
    unsafe {
        descriptor.setWidth(size.width as usize);
        descriptor.setHeight(size.height as usize);
        descriptor.setTextureType(MTLTextureType::Type2D);
        descriptor.setPixelFormat(MTLPixelFormat::BGRA8Unorm);
        descriptor.setUsage(MTLTextureUsage::ShaderRead);
        descriptor.setStorageMode(MTLStorageMode::Managed);
    }
    // SAFETY: the device is wgpu's Metal device; the texture made from the surface is
    // read only while `surface` is held (kept with it).
    let hal = unsafe {
        let device_guard = device.as_hal::<wgpu::wgc::api::Metal>()?;
        let raw = device_guard.raw_device().newTextureWithDescriptor_iosurface_plane(
            &descriptor,
            &surface,
            0,
        )?;
        <wgpu::wgc::api::Metal as wgpu::hal::Api>::Device::texture_from_raw(
            raw,
            FORMAT,
            MTLTextureType::Type2D,
            1,
            1,
            wgpu::hal::CopyExtent { width: size.width, height: size.height, depth: 1 },
            None,
        )
    };
    // SAFETY: the hal texture is the Metal device's, described as made.
    let texture = unsafe {
        device.create_texture_from_hal::<wgpu::wgc::api::Metal>(
            hal,
            &frame_descriptor(size),
            wgpu::TextureUses::RESOURCE,
        )
    };
    Some(Source { texture, _keep: Keep(surface) })
}
