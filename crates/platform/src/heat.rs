//! How warm the processor is and how fast it runs.
//!
//! Its temperature can only be read by a driver. HWiNFO has one, and writes what is chosen under
//! “HWiNFO Gadget” in its sensor settings to the registry, where anybody may read it.
use crate::util::{now, reg_u32, text};
use smooth_core::sensors::{self, Reading};
use windows::core::*;
use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::Performance::*;
use windows::Win32::System::Registry::*;

const PLACE: PCWSTR = w!("Software\\HWiNFO64\\VSB");
const CORE: &str = r"HARDWARE\DESCRIPTION\System\CentralProcessor\0";
/// HWiNFO leaves its last numbers behind when Windows shuts down.
const STALE: i64 = 30;
/// More readings than anybody selects.
const MOST: usize = 400;

#[derive(Default)]
pub struct Heat {
    place: Option<usize>,
    /// Looks to skip until all the readings are searched again.
    wait: u32,
}

struct Key(HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        let _ = unsafe { RegCloseKey(self.0) };
    }
}
impl Key {
    fn open() -> Option<Key> {
        let mut k = HKEY::default();
        unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, PLACE, None, KEY_READ, &mut k) }.ok().ok()?;
        Some(Key(k))
    }
    fn fresh(&self) -> bool {
        const EPOCH: i64 = 11_644_473_600;
        let mut t = FILETIME::default();
        let ok = unsafe { RegQueryInfoKeyW(self.0, None, None, None, None, None, None, None, None, None, None, Some(&mut t)) }.is_ok();
        let at = ((t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64) as i64 / 10_000_000 - EPOCH;
        ok && (now() - at).abs() < STALE
    }
    fn string(&self, name: &str) -> Option<String> {
        let mut b = [0u16; 128];
        let mut n = size_of_val(&b) as u32;
        unsafe { RegGetValueW(self.0, None, &HSTRING::from(name), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)) }.is_ok().then(|| text(&b))
    }
    fn reading(&self, i: usize) -> Option<Reading> {
        Some((self.string(&format!("Label{i}"))?, self.string(&format!("Value{i}"))?))
    }
}

impl Heat {
    pub fn cpu(&mut self) -> Option<f32> {
        let key = Key::open().filter(Key::fresh)?;
        // The numbers move when something else is selected in HWiNFO.
        if let Some(r) = self.place.and_then(|i| key.reading(i)) {
            if sensors::cpu(std::slice::from_ref(&r)).is_some() {
                return sensors::degrees(&r.1);
            }
        }
        self.place = None;
        if self.wait > 0 {
            self.wait -= 1;
            return None;
        }
        self.wait = 5;
        let all: Vec<Reading> = (0..MOST).map(|i| key.reading(i).unwrap_or_default()).collect();
        self.place = sensors::cpu(&all);
        self.place.and_then(|i| sensors::degrees(&all[i].1))
    }
}

pub fn processor() -> String {
    sensors::processor(&crate::util::reg_text(HKEY_LOCAL_MACHINE, CORE, "ProcessorNameString").unwrap_or_default())
}

/// The clock of the processor, all cores together, as Task Manager has it.
pub struct Clock {
    query: PDH_HQUERY,
    counter: PDH_HCOUNTER,
    base: f32,
}
impl Drop for Clock {
    fn drop(&mut self) {
        unsafe { PdhCloseQuery(self.query) };
    }
}
impl Clock {
    pub fn new() -> Option<Clock> {
        let base = reg_u32(HKEY_LOCAL_MACHINE, CORE, "~MHz")? as f32;
        let mut c = Clock { query: Default::default(), counter: Default::default(), base };
        unsafe {
            if PdhOpenQueryW(None, 0, &mut c.query) != 0 {
                return None;
            }
            (PdhAddEnglishCounterW(c.query, w!("\\Processor Information(_Total)\\% Processor Performance"), 0, &mut c.counter) == 0).then_some(())?;
            PdhCollectQueryData(c.query);
        }
        Some(c)
    }
    /// MHz since the last look.
    pub fn sample(&mut self) -> Option<f32> {
        // Above the base clock it is more than 100%, which PDH would cut off (PDH_FMT_NOCAP100).
        const FORMAT: PDH_FMT = PDH_FMT(PDH_FMT_DOUBLE.0 | 0x8000);
        let mut v = PDH_FMT_COUNTERVALUE::default();
        unsafe {
            if PdhCollectQueryData(self.query) != 0 || PdhGetFormattedCounterValue(self.counter, FORMAT, None, &mut v) != 0 {
                return None;
            }
            Some(self.base * v.Anonymous.doubleValue as f32 / 100.0).filter(|m| *m > 0.0)
        }
    }
}
