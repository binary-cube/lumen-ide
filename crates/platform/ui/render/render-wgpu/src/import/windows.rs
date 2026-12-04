#![allow(unsafe_code)]

use render_api::NativeFrame;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Graphics::Direct3D12::{
    D3D12_RESOURCE_DESC, D3D12_RESOURCE_DIMENSION_TEXTURE2D, D3D12_TEXTURE_LAYOUT_UNKNOWN,
    ID3D12Resource,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

use super::{FORMAT, Refused, Source, frame_descriptor};
use crate::GpuContext;

/// Nothing held: the resource opened from the handle lives with the wgpu texture (the
/// handle itself is the caller's, closed once the frame is copied). Not kept for the
/// next frames: a handle is the caller's for one frame (its value given again to
/// another object once closed), so it can't name a texture across frames.
pub(super) type Keep = ();

/// The adapter wgpu's DX12 device is on: a shared texture opens only on the adapter it
/// was made on, so the engine is asked to draw there.
pub(super) fn adapter(device: &wgpu::Device) -> Option<render_api::GpuAdapter> {
    // SAFETY: wgpu's DX12 device, asked only its adapter's LUID.
    let luid = unsafe { device.as_hal::<wgpu::wgc::api::Dx12>()?.raw_device().GetAdapterLuid() };
    Some(render_api::GpuAdapter { high: luid.HighPart, low: luid.LowPart })
}

/// Whether a resource described by `desc` is a frame of `size` in BGRA: what the engine
/// said, and what wgpu's texture is described as (one sample, the driver's own layout).
pub(super) fn matches(desc: &D3D12_RESOURCE_DESC, size: wgpu::Extent3d) -> bool {
    desc.Dimension == D3D12_RESOURCE_DIMENSION_TEXTURE2D
        && desc.Width == u64::from(size.width)
        && desc.Height == size.height
        && desc.DepthOrArraySize == 1
        && desc.MipLevels == 1
        && desc.Format == DXGI_FORMAT_B8G8R8A8_UNORM
        && desc.SampleDesc.Count == 1
        && desc.Layout == D3D12_TEXTURE_LAYOUT_UNKNOWN
}

/// The frame's D3D11 shared texture (its NT handle, in this process) opened on wgpu's
/// DX12 device (DX12 only); refused if it isn't a BGRA texture of `size`.
pub(super) fn open(
    ctx: &GpuContext,
    _image: u64,
    (native, size): (NativeFrame, wgpu::Extent3d),
) -> Result<Source, Refused> {
    let NativeFrame::WindowsHandle(handle) = native else { return Err(Refused::NoSurface) };
    let device = &ctx.device;
    // SAFETY: wgpu's DX12 device; the handle is a shared texture's, valid while the
    // caller holds it (this call); the resource opened is ours (released with the
    // texture made from it, or here if it isn't the frame told).
    let hal = unsafe {
        let device_guard = device.as_hal::<wgpu::wgc::api::Dx12>().ok_or(Refused::NoTexture)?;
        let mut resource: Option<ID3D12Resource> = None;
        let shared = HANDLE(handle as usize as *mut std::ffi::c_void);
        device_guard
            .raw_device()
            .OpenSharedHandle(shared, &raw mut resource)
            .map_err(|_| Refused::NoSurface)?;
        let resource = resource.ok_or(Refused::NoSurface)?;
        if !matches(&resource.GetDesc(), size) {
            return Err(Refused::NotAsTold);
        }
        <wgpu::wgc::api::Dx12 as wgpu::hal::Api>::Device::texture_from_raw(
            resource,
            FORMAT,
            wgpu::TextureDimension::D2,
            size,
            1,
            1,
        )
    };
    // SAFETY: the hal texture is the DX12 device's, described as made. A shared
    // texture opened is in the common state, which D3D12 promotes to a copy's source by
    // itself: said already a copy's source, wgpu adds no barrier.
    let texture = unsafe {
        device.create_texture_from_hal::<wgpu::wgc::api::Dx12>(
            hal,
            &frame_descriptor(size),
            wgpu::TextureUses::COPY_SRC,
        )
    };
    Ok(Source { texture, _keep: () })
}
