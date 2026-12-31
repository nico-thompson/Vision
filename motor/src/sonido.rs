//! Volumen general de Windows, de 0 a 100.
use crate::win::{self, Com};
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use windows_sys::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

type P = *mut c_void;
struct Obj(P);
impl Obj {
    /// # Safety
    /// `i` y `F` tienen que ser los de la interfaz de Windows que hay adentro.
    unsafe fn f<F: Copy>(&self, i: usize) -> F {
        let tabla = *(self.0 as *const *const P);
        std::mem::transmute_copy(&*tabla.add(i))
    }
}
impl Drop for Obj {
    fn drop(&mut self) {
        unsafe { self.f::<unsafe extern "system" fn(P) -> u32>(2)(self.0) };
    }
}
fn con<T>(hacer: impl FnOnce(&Obj) -> Option<T>) -> Option<T> {
    let _com = Com::nuevo();
    let g = |s| win::guid(s).unwrap();
    unsafe {
        let mut p: P = null_mut();
        if CoCreateInstance(&g("bcde0395-e52f-467c-8e3d-c4579291692e"), null_mut(), CLSCTX_ALL, &g("a95664d2-9614-4f35-a746-de8db63617e6"), &mut p) < 0 {
            return None;
        }
        let e = Obj(p);
        let mut p: P = null_mut();
        // IMMDeviceEnumerator::GetDefaultAudioEndpoint(eRender, eMultimedia)
        if e.f::<unsafe extern "system" fn(P, i32, i32, *mut P) -> i32>(4)(e.0, 0, 1, &mut p) < 0 {
            return None;
        }
        let d = Obj(p);
        let mut p: P = null_mut();
        let iid = g("5cdf2c82-841e-4546-9722-0cf74078229a");
        // IMMDevice::Activate(IAudioEndpointVolume)
        if d.f::<unsafe extern "system" fn(P, *const c_void, u32, *const c_void, *mut P) -> i32>(3)(d.0, &iid as *const _ as *const c_void, CLSCTX_ALL, null(), &mut p) < 0 {
            return None;
        }
        hacer(&Obj(p))
    }
}
pub fn volumen() -> Option<u32> {
    con(|v| unsafe {
        let mut x = 0f32;
        (v.f::<unsafe extern "system" fn(P, *mut f32) -> i32>(9)(v.0, &mut x) >= 0).then(|| (x * 100.0).round() as u32)
    })
}
pub fn poner_volumen(n: u32) -> bool {
    con(|v| unsafe {
        (v.f::<unsafe extern "system" fn(P, f32, *const c_void) -> i32>(7)(v.0, n.min(100) as f32 / 100.0, null()) >= 0).then_some(())
    }).is_some()
}
