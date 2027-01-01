//! The picture behind the glass without a trip through memory: the captured region is copied into a texture the
//! renderer's own device opens (`Picture`), and a small compute pass answers the two questions the processor used to
//! read every pixel for: did anything change, and how bright is it where (`FrameBuffer::cells`).
//!
//! No lock is shared with the renderer. A picture is announced once the graphics card has finished writing it
//! (`GpuCopy::wait`), and written again only when nobody holds it any more (its `Arc`): the renderer keeps its own until
//! its card has read it.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, GENERIC_ALL, HANDLE, RECT};
use windows::Win32::Graphics::Direct3D::{D3D_FEATURE_LEVEL_11_0, ID3DBlob, ID3DInclude};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R32_TYPELESS, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::IDXGIResource1;
use windows::core::{Interface, PCSTR, s, w};

use parking_lot::Mutex;

use super::{CELL, FrameBuffer};

/// A captured region on the graphics card, for a renderer on the same card.
pub struct Picture {
    /// Never used twice: the renderer remembers what it opened by it.
    pub id: u64,
    /// NT handle, good while this lives (`ID3D12Device::OpenSharedHandle`).
    pub handle: isize,
    pub width: u32,
    pub height: u32,
    texture: ID3D11Texture2D,
}

// A free-threaded device's texture; only the capture thread draws to it.
unsafe impl Send for Picture {}
unsafe impl Sync for Picture {}

impl Drop for Picture {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(HANDLE(self.handle as *mut _)) };
    }
}

/// Pictures alive at once: the one shown, one or two the renderer's card still reads, the next one.
const MAX_PICTURES: usize = 6;
/// The card is this late (a game takes all of it): the picture is given up, the next one tries again.
/// The tests draw in software, on a machine that other tests keep busy: they wait longer.
const WAIT: Duration = Duration::from_secs(if cfg!(test) { 30 } else { 1 });

/// One 8 x 8 group per cell: its mean brightness (gamma, WCAG linear) as two 16-bit fractions, from every 4th pixel each
/// way as `pill_luminance` does (the glass is tinted by it: both ways must look the same), and whether any pixel
/// differs from the last published picture.
const SHADER: &str = r"
Texture2D<float4> now : register(t0);
Texture2D<float4> before : register(t1);
RWByteAddressBuffer result : register(u0);
cbuffer C : register(b0) { uint2 size; uint cols; uint compare; };
groupshared uint g_gamma; groupshared uint g_linear; groupshared uint g_count; groupshared uint g_changed;
static const float3 REC709 = float3(0.2126, 0.7152, 0.0722);
[numthreads(8, 8, 1)]
void main(uint3 group : SV_GroupID, uint3 at : SV_DispatchThreadID, uint i : SV_GroupIndex) {
    if (i == 0) { g_gamma = 0; g_linear = 0; g_count = 0; g_changed = 0; }
    GroupMemoryBarrierWithGroupSync();
    if (all(at.xy < size)) {
        float3 c = now.Load(int3(at.xy, 0)).rgb;
        if (all((at.xy & 3) == 0)) {
            float3 l = c <= 0.04045 ? c / 12.92 : pow((abs(c) + 0.055) / 1.055, 2.4);
            InterlockedAdd(g_gamma, (uint)(saturate(dot(c, REC709)) * 65535.0 + 0.5));
            InterlockedAdd(g_linear, (uint)(saturate(dot(l, REC709)) * 65535.0 + 0.5));
            InterlockedAdd(g_count, 1);
        }
        if (compare != 0 && any(c != before.Load(int3(at.xy, 0)).rgb)) InterlockedOr(g_changed, 1);
    }
    GroupMemoryBarrierWithGroupSync();
    if (i == 0) {
        uint n = max(g_count, 1);
        result.Store(4 + 4 * (group.y * cols + group.x), min(g_gamma / n, 65535) | (min(g_linear / n, 65535) << 16));
        if (g_changed != 0) result.InterlockedOr(0, 1);
    }
}
";

/// D3DCompile, from System32 only (as the renderer does: another program's copy on PATH once crashed Lucent).
fn compile() -> Result<ID3DBlob, String> {
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
    type Compile = unsafe extern "system" fn(*const core::ffi::c_void, usize, PCSTR, *const core::ffi::c_void, Option<ID3DInclude>, PCSTR, PCSTR, u32, u32, *mut Option<ID3DBlob>, *mut Option<ID3DBlob>) -> windows::core::HRESULT;
    unsafe {
        let dll = LoadLibraryExW(w!("d3dcompiler_47.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).map_err(|e| format!("d3dcompiler_47: {e}"))?;
        let f = GetProcAddress(dll, s!("D3DCompile")).ok_or("no D3DCompile")?;
        let compile = std::mem::transmute::<unsafe extern "system" fn() -> isize, Compile>(f);
        let (mut code, mut errors) = (None, None);
        // D3DCOMPILE_OPTIMIZATION_LEVEL3
        let r = compile(SHADER.as_ptr().cast(), SHADER.len(), PCSTR::null(), std::ptr::null(), None, s!("main"), s!("cs_5_0"), 1 << 15, 0, &mut code, &mut errors);
        code.filter(|_| r.is_ok()).ok_or_else(|| {
            let text = errors.map(|b| String::from_utf8_lossy(std::slice::from_raw_parts(b.GetBufferPointer().cast::<u8>(), b.GetBufferSize())).into_owned());
            format!("compute shader: {}", text.unwrap_or_else(|| format!("{r:?}")))
        })
    }
}

/// Everything sized like the region.
struct Sized {
    width: u32,
    height: u32,
    /// The region as just captured, and as last published (`compare` once there is one).
    now: (ID3D11Texture2D, ID3D11ShaderResourceView),
    before: (ID3D11Texture2D, ID3D11ShaderResourceView),
    published: bool,
    constants: ID3D11Buffer,
    result: ID3D11Buffer,
    result_view: ID3D11UnorderedAccessView,
    readback: ID3D11Buffer,
    pictures: Vec<Arc<Picture>>,
}

/// What a copy came to.
enum Copied {
    /// The pixels of the last published picture.
    Same,
    /// A new picture and its `cells`.
    New(Arc<Picture>),
    /// The card is too busy, or every picture is still being read: try again later.
    Busy,
}

pub struct GpuCopy {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    shader: ID3D11ComputeShader,
    done: ID3D11Query,
    sized: Option<Sized>,
    cells: Vec<u32>,
}

fn made<T>(what: &str, r: windows::core::Result<()>, v: Option<T>) -> Result<T, String> {
    r.map_err(|e| format!("{what}: {e}"))?;
    v.ok_or_else(|| format!("{what}: nothing"))
}

fn cells(size: u32) -> u32 {
    size.div_ceil(CELL)
}

impl GpuCopy {
    pub fn new(device: &ID3D11Device, context: &ID3D11DeviceContext) -> Result<GpuCopy, String> {
        unsafe {
            if device.GetFeatureLevel().0 < D3D_FEATURE_LEVEL_11_0.0 {
                return Err("no compute shader 5.0".into());
            }
            let code = compile()?;
            let code = std::slice::from_raw_parts(code.GetBufferPointer().cast::<u8>(), code.GetBufferSize());
            let mut shader = None;
            let r = device.CreateComputeShader(code, None, Some(&mut shader));
            let shader = made("CreateComputeShader", r, shader)?;
            let mut done = None;
            let r = device.CreateQuery(&D3D11_QUERY_DESC { Query: D3D11_QUERY_EVENT, MiscFlags: 0 }, Some(&mut done));
            let done = made("CreateQuery", r, done)?;
            Ok(GpuCopy { device: device.clone(), context: context.clone(), shader, done, sized: None, cells: Vec::new() })
        }
    }

    fn texture(&self, width: u32, height: u32, misc: D3D11_RESOURCE_MISC_FLAG) -> Result<ID3D11Texture2D, String> {
        let desc = D3D11_TEXTURE2D_DESC {
            Width: width,
            Height: height,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_DEFAULT,
            // Both: what a texture shared between devices is asked to have.
            BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32,
            CPUAccessFlags: 0,
            MiscFlags: misc.0 as u32,
        };
        let mut tex = None;
        let r = unsafe { self.device.CreateTexture2D(&desc, None, Some(&mut tex)) };
        made("CreateTexture2D", r, tex)
    }

    fn sized(&self, width: u32, height: u32) -> Result<Sized, String> {
        let viewed = || -> Result<_, String> {
            let tex = self.texture(width, height, D3D11_RESOURCE_MISC_FLAG(0))?;
            let mut view = None;
            let r = unsafe { self.device.CreateShaderResourceView(&tex, None, Some(&mut view)) };
            Ok((tex, made("CreateShaderResourceView", r, view)?))
        };
        let buffer = |desc: D3D11_BUFFER_DESC, data: Option<&[u32]>| -> Result<ID3D11Buffer, String> {
            let init = data.map(|d| D3D11_SUBRESOURCE_DATA { pSysMem: d.as_ptr().cast(), ..Default::default() });
            let mut b = None;
            let r = unsafe { self.device.CreateBuffer(&desc, init.as_ref().map(|i| i as *const _), Some(&mut b)) };
            made("CreateBuffer", r, b)
        };
        let words = 1 + cells(width) * cells(height);
        let constants = |compare: u32| [width, height, cells(width), compare];
        let result = buffer(
            D3D11_BUFFER_DESC {
                ByteWidth: words * 4,
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_UNORDERED_ACCESS.0 as u32,
                MiscFlags: D3D11_RESOURCE_MISC_BUFFER_ALLOW_RAW_VIEWS.0 as u32,
                ..Default::default()
            },
            None,
        )?;
        let view = D3D11_UNORDERED_ACCESS_VIEW_DESC {
            Format: DXGI_FORMAT_R32_TYPELESS,
            ViewDimension: D3D11_UAV_DIMENSION_BUFFER,
            Anonymous: D3D11_UNORDERED_ACCESS_VIEW_DESC_0 { Buffer: D3D11_BUFFER_UAV { FirstElement: 0, NumElements: words, Flags: D3D11_BUFFER_UAV_FLAG_RAW.0 as u32 } },
        };
        let mut result_view = None;
        let r = unsafe { self.device.CreateUnorderedAccessView(&result, Some(&view), Some(&mut result_view)) };
        Ok(Sized {
            width,
            height,
            now: viewed()?,
            before: viewed()?,
            published: false,
            constants: buffer(D3D11_BUFFER_DESC { ByteWidth: 16, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() }, Some(&constants(0)))?,
            result_view: made("CreateUnorderedAccessView", r, result_view)?,
            readback: buffer(D3D11_BUFFER_DESC { ByteWidth: words * 4, Usage: D3D11_USAGE_STAGING, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, ..Default::default() }, None)?,
            result,
            pictures: Vec::new(),
        })
    }

    fn picture(&self, width: u32, height: u32) -> Result<Arc<Picture>, String> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        // Both flags: Windows 10 opens such a texture on a Direct3D 12 device, with no keyed mutex to hold.
        let texture = self.texture(width, height, D3D11_RESOURCE_MISC_SHARED | D3D11_RESOURCE_MISC_SHARED_NTHANDLE)?;
        let resource: IDXGIResource1 = texture.cast().map_err(|e| format!("IDXGIResource1: {e}"))?;
        let handle = unsafe { resource.CreateSharedHandle(None, GENERIC_ALL.0, None) }.map_err(|e| format!("CreateSharedHandle: {e}"))?;
        Ok(Arc::new(Picture { id: NEXT.fetch_add(1, Ordering::Relaxed), handle: handle.0 as isize, width, height, texture }))
    }

    /// `copy` published to `target`: its new sequence number (from `seq`), or None inside when it is the frame already
    /// there. None: the card is too busy, or every picture is still being read.
    pub fn publish(&mut self, from: &ID3D11Texture2D, local: &RECT, inner: [u32; 4], origin: [i32; 2], seq: &AtomicU64, target: &Mutex<FrameBuffer>) -> Result<Option<Option<u64>>, String> {
        let again = target.lock().picture.is_none();
        let copied = self.copy(from, local, again)?;
        let mut frame = target.lock();
        match copied {
            Copied::Busy => return Ok(None),
            Copied::Same if (frame.inner, frame.origin) == (inner, origin) && frame.seq != 0 => return Ok(Some(None)),
            // The same pixels around a dock that moved or grew.
            Copied::Same => {}
            Copied::New(picture) => {
                (frame.width, frame.height) = (picture.width, picture.height);
                frame.picture = Some(picture);
                std::mem::swap(&mut frame.cells, &mut self.cells);
                frame.bgra = Vec::new();
            }
        }
        (frame.inner, frame.origin) = (inner, origin);
        frame.seq = seq.fetch_add(1, Ordering::SeqCst) + 1;
        Ok(Some(Some(frame.seq)))
    }

    /// Copy `local` of the desktop image `from`. `again`: a new picture even if it is the last one.
    /// `cells` receives those of a new picture.
    fn copy(&mut self, from: &ID3D11Texture2D, local: &RECT, again: bool) -> Result<Copied, String> {
        let (width, height) = ((local.right - local.left) as u32, (local.bottom - local.top) as u32);
        if self.sized.as_ref().is_none_or(|s| (s.width, s.height) != (width, height)) {
            self.sized = Some(self.sized(width, height)?);
        }
        let mut sized = self.sized.take().expect("sized");
        let mut cells = std::mem::take(&mut self.cells);
        let copied = self.copy_sized(&mut sized, from, local, again, &mut cells);
        (self.sized, self.cells) = (Some(sized), cells);
        copied
    }

    fn copy_sized(&self, s: &mut Sized, from: &ID3D11Texture2D, local: &RECT, again: bool, out: &mut Vec<u32>) -> Result<Copied, String> {
        // Held by nobody but this list: neither shown nor being read.
        let free = match s.pictures.iter().find(|p| Arc::strong_count(p) == 1) {
            Some(p) => p.clone(),
            None if s.pictures.len() < MAX_PICTURES => {
                let p = self.picture(s.width, s.height)?;
                s.pictures.push(p.clone());
                p
            }
            None => return Ok(Copied::Busy),
        };
        let region = D3D11_BOX { left: local.left as u32, top: local.top as u32, front: 0, right: local.right as u32, bottom: local.bottom as u32, back: 1 };
        let words = (1 + cells(s.width) * cells(s.height)) as usize;
        let c = &self.context;
        unsafe {
            c.CopySubresourceRegion(&s.now.0, 0, 0, 0, 0, from, 0, Some(&region));
            c.CopyResource(&free.texture, &s.now.0);
            let constants = [s.width, s.height, cells(s.width), u32::from(s.published)];
            c.UpdateSubresource(&s.constants, 0, None, constants.as_ptr().cast(), 0, 0);
            c.ClearUnorderedAccessViewUint(&s.result_view, &[0; 4]);
            c.CSSetShader(&self.shader, None);
            c.CSSetConstantBuffers(0, Some(&[Some(s.constants.clone())]));
            c.CSSetShaderResources(0, Some(&[Some(s.now.1.clone()), Some(s.before.1.clone())]));
            c.CSSetUnorderedAccessViews(0, 1, Some(&Some(s.result_view.clone())), None);
            c.Dispatch(cells(s.width), cells(s.height), 1);
            // Unbound: both textures are copied to next time.
            c.CSSetUnorderedAccessViews(0, 1, Some(&None), None);
            c.CSSetShaderResources(0, Some(&[None, None]));
            c.CopyResource(&s.readback, &s.result);
            c.End(&self.done);
            c.Flush();
            if !self.wait() {
                return Ok(Copied::Busy);
            }
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            c.Map(&s.readback, 0, D3D11_MAP_READ, 0, Some(&mut mapped)).map_err(|e| format!("Map: {e}"))?;
            let read = std::slice::from_raw_parts(mapped.pData.cast::<u32>(), words);
            let same = s.published && !again && read[0] == 0;
            if !same {
                out.clear();
                out.extend_from_slice(&read[1..]);
            }
            c.Unmap(&s.readback, 0);
            if same {
                return Ok(Copied::Same);
            }
        }
        std::mem::swap(&mut s.now, &mut s.before);
        s.published = true;
        Ok(Copied::New(free))
    }

    /// Asleep until the card has done everything asked so far. False: not within `WAIT`.
    fn wait(&self) -> bool {
        let asked = Instant::now();
        loop {
            let mut done = windows::core::BOOL(0);
            // S_FALSE (not yet) is no error either: only the value tells.
            let r = unsafe { self.context.GetData(&self.done, Some((&raw mut done).cast()), std::mem::size_of_val(&done) as u32, 0) };
            if r.is_ok() && done.as_bool() {
                return true;
            }
            if r.is_err() || asked.elapsed() > WAIT {
                return false;
            }
            std::thread::sleep(Duration::from_micros(500));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Foundation::HMODULE;
    use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_WARP;

    /// Windows' software Direct3D: the same calls on a machine without a graphics card.
    fn software() -> (ID3D11Device, ID3D11DeviceContext) {
        let (mut device, mut context) = (None, None);
        unsafe { D3D11CreateDevice(None, D3D_DRIVER_TYPE_WARP, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context)) }.expect("WARP");
        (device.unwrap(), context.unwrap())
    }

    fn image(device: &ID3D11Device, w: u32, h: u32, px: &[u8]) -> ID3D11Texture2D {
        let desc = D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, ..Default::default() };
        let mut tex = None;
        unsafe { device.CreateTexture2D(&desc, Some(&D3D11_SUBRESOURCE_DATA { pSysMem: px.as_ptr().cast(), SysMemPitch: w * 4, SysMemSlicePitch: 0 }), Some(&mut tex)) }.unwrap();
        tex.unwrap()
    }

    #[test]
    fn a_changed_pixel_makes_a_new_picture_and_the_same_image_does_not() {
        let (device, context) = software();
        let (w, h) = (100u32, 60u32);
        // Dark on the left half, bright on the right one.
        let mut px: Vec<u8> = (0..w * h).flat_map(|i| if i % w < 50 { [20, 20, 20, 255] } else { [220, 220, 220, 255] }).collect();
        let mut gpu = GpuCopy::new(&device, &context).unwrap();
        let local = RECT { left: 10, top: 4, right: 90, bottom: 56 };
        let first = match gpu.copy(&image(&device, w, h, &px), &local, false).unwrap() {
            Copied::New(p) => p,
            _ => panic!("the first picture"),
        };
        assert_eq!((first.width, first.height, gpu.cells.len()), (80, 52, 10 * 7));
        let (dark, bright) = (super::super::cells_luminance(&gpu.cells, 80, 52, [0, 0, 40, 52]), super::super::cells_luminance(&gpu.cells, 80, 52, [40, 0, 40, 52]));
        assert!((dark.0 - 20.0 / 255.0).abs() < 0.002 && (bright.0 - 220.0 / 255.0).abs() < 0.002, "{dark:?} {bright:?}");
        assert!(dark.1 < 0.01 && (bright.1 - 0.716).abs() < 0.01, "{dark:?} {bright:?}");
        assert!(matches!(gpu.copy(&image(&device, w, h, &px), &local, false).unwrap(), Copied::Same));
        // One pixel, by one step, and outside the region first.
        px[0] += 1;
        assert!(matches!(gpu.copy(&image(&device, w, h, &px), &local, false).unwrap(), Copied::Same));
        px[((30 * w + 60) * 4) as usize] -= 1;
        let second = match gpu.copy(&image(&device, w, h, &px), &local, false).unwrap() {
            Copied::New(p) => p,
            _ => panic!("a changed pixel"),
        };
        assert_ne!(first.id, second.id, "the picture still held is not written over");
        assert!(matches!(gpu.copy(&image(&device, w, h, &px), &local, true).unwrap(), Copied::New(_)), "asked for again");
        // Released, it is used again.
        let id = first.id;
        drop(first);
        px[((20 * w + 30) * 4) as usize] += 9;
        assert!(matches!(gpu.copy(&image(&device, w, h, &px), &local, false).unwrap(), Copied::New(p) if p.id == id || p.id > second.id));
    }

    #[test]
    fn pictures_all_still_read_are_never_written_over() {
        let (device, context) = software();
        let mut gpu = GpuCopy::new(&device, &context).unwrap();
        let local = RECT { left: 0, top: 0, right: 16, bottom: 16 };
        let mut held = Vec::new();
        for n in 0..MAX_PICTURES as u8 {
            match gpu.copy(&image(&device, 16, 16, &[n; 16 * 16 * 4]), &local, false).unwrap() {
                Copied::New(p) => held.push(p),
                _ => panic!("picture {n}"),
            }
        }
        assert!(matches!(gpu.copy(&image(&device, 16, 16, &[99; 16 * 16 * 4]), &local, false).unwrap(), Copied::Busy));
        held.remove(2);
        assert!(matches!(gpu.copy(&image(&device, 16, 16, &[99; 16 * 16 * 4]), &local, false).unwrap(), Copied::New(_)));
    }
}
