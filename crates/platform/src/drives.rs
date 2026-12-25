//! The drives behind the letters: what they are called and how busy they are, as Task Manager has it.
use std::ffi::c_void;
use std::time::Instant;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Ioctl::*;
use windows::Win32::System::IO::DeviceIoControl;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Drive {
    pub name: String,
    /// The letters on it, in order.
    pub letters: Vec<char>,
    /// 0–1, the part of the time it had something to do.
    pub load: f32,
    /// Bytes per second.
    pub read: f64,
    pub write: f64,
}

struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}
impl Handle {
    /// Without any rights to what is on it, so nobody has to be an administrator.
    fn open(path: &str) -> Option<Handle> {
        unsafe { CreateFileW(&HSTRING::from(path), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, Default::default(), None) }.ok().map(Handle)
    }
    fn ask<I, O: Default>(&self, code: u32, input: Option<&I>) -> Option<O> {
        let (mut out, mut n) = (O::default(), 0);
        let (p, len) = input.map_or((None, 0), |i| (Some(i as *const I as *const c_void), size_of::<I>() as u32));
        unsafe { DeviceIoControl(self.0, code, p, len, Some(&raw mut out as _), size_of::<O>() as u32, Some(&mut n), None) }.ok().map(|_| out)
    }
    fn name(&self) -> String {
        let q = STORAGE_PROPERTY_QUERY { PropertyId: StorageDeviceProperty, QueryType: PropertyStandardQuery, ..Default::default() };
        let (mut b, mut n) = ([0u8; 1024], 0);
        if unsafe { DeviceIoControl(self.0, IOCTL_STORAGE_QUERY_PROPERTY, Some(&raw const q as _), size_of_val(&q) as u32, Some(b.as_mut_ptr() as _), b.len() as u32, Some(&mut n), None) }.is_err() {
            return String::new();
        }
        // Two places in the answer, each a text that ends with a zero.
        let text = |at: usize| {
            let at = u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as usize;
            let s = b.get(at..).filter(|_| at > 0).unwrap_or_default();
            String::from_utf8_lossy(&s[..s.iter().position(|c| *c == 0).unwrap_or(s.len())]).trim().to_string()
        };
        let (maker, model) = (text(std::mem::offset_of!(STORAGE_DEVICE_DESCRIPTOR, VendorIdOffset)), text(std::mem::offset_of!(STORAGE_DEVICE_DESCRIPTOR, ProductIdOffset)));
        format!("{maker} {model}").trim().to_string()
    }
}

#[derive(Default)]
struct Known {
    number: u32,
    name: String,
    before: Option<(DISK_PERFORMANCE, Instant)>,
}
#[derive(Default)]
pub struct Drives {
    letters: Vec<char>,
    /// Which drive each letter is on.
    on: Vec<(char, u32)>,
    known: Vec<Known>,
}
impl Drives {
    pub fn sample(&mut self, letters: &[char]) -> Vec<Drive> {
        if self.letters != letters {
            self.letters = letters.to_vec();
            self.on = letters.iter().filter_map(|l| Some((*l, Handle::open(&format!(r"\\.\{l}:"))?.ask::<(), STORAGE_DEVICE_NUMBER>(IOCTL_STORAGE_GET_DEVICE_NUMBER, None)?.DeviceNumber))).collect();
            self.known.clear();
            for (_, number) in &self.on {
                if !self.known.iter().any(|k| k.number == *number) {
                    let name = Handle::open(&format!(r"\\.\PhysicalDrive{number}")).map_or(String::new(), |h| h.name());
                    self.known.push(Known { number: *number, name, before: None });
                }
            }
        }
        let on = &self.on;
        self.known
            .iter_mut()
            .map(|k| {
                let now = Handle::open(&format!(r"\\.\PhysicalDrive{}", k.number)).and_then(|h| h.ask::<(), DISK_PERFORMANCE>(IOCTL_DISK_PERFORMANCE, None)).map(|p| (p, Instant::now()));
                let mut d = Drive { name: k.name.clone(), letters: on.iter().filter(|o| o.1 == k.number).map(|o| o.0).collect(), ..Default::default() };
                if let (Some((a, t0)), Some((b, t1))) = (&k.before, &now) {
                    let s = (*t1 - *t0).as_secs_f64().max(0.001);
                    let time = (b.QueryTime - a.QueryTime).max(1) as f32;
                    d.load = (1.0 - (b.IdleTime - a.IdleTime) as f32 / time).clamp(0.0, 1.0);
                    (d.read, d.write) = ((b.BytesRead - a.BytesRead).max(0) as f64 / s, (b.BytesWritten - a.BytesWritten).max(0) as f64 / s);
                }
                k.before = now;
                d
            })
            .collect()
    }
}
