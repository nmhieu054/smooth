//! Processor, memory, disks, network traffic. Read only while something shows them.
use std::time::Instant;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::ProcessStatus::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::*;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Disk {
    pub letter: char,
    pub label: String,
    pub free: u64,
    pub total: u64,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Stats {
    /// 0–1.
    pub cpu: f32,
    pub cpu_name: String,
    /// MHz, and degrees Celsius if a program that knows them tells.
    pub clock: Option<f32>,
    pub celsius: Option<f32>,
    pub gpu: Option<crate::gpu::Gpu>,
    pub mem_used: u64,
    pub mem_total: u64,
    /// All that programs asked for, and how much there can be with the page file.
    pub committed: u64,
    pub commit_limit: u64,
    /// Files kept in memory that nobody needs at the moment.
    pub cached: u64,
    pub disks: Vec<Disk>,
    pub drives: Vec<crate::drives::Drive>,
    /// Bytes per second.
    pub down: f64,
    pub up: f64,
    /// Bytes since the connection came up, mostly since Windows started.
    pub received: u64,
    pub sent: u64,
    /// Bits per second the connection could do.
    pub link: u64,
}
impl Stats {
    pub fn busiest(&self) -> Option<&crate::drives::Drive> {
        self.drives.iter().max_by(|a, b| a.load.total_cmp(&b.load))
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Process {
    pub exe: String,
    pub cpu: f32,
    pub memory: u64,
}

#[derive(Default)]
pub struct Sampler {
    cpu: (u64, u64),
    net: Option<(u64, u64, Instant)>,
    per_process: std::collections::HashMap<u32, u64>,
    process_total: u64,
    cpu_name: Option<String>,
    clock: Option<crate::heat::Clock>,
    heat: crate::heat::Heat,
    card: Option<crate::gpu::Card>,
    drives: crate::drives::Drives,
    /// Looks to skip until a card is searched again.
    no_card: u32,
}

fn ft(t: FILETIME) -> u64 {
    (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64
}
fn cpu_times() -> (u64, u64) {
    let (mut i, mut k, mut u) = Default::default();
    unsafe {
        let _ = GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u));
    }
    // Kernel time includes idle time.
    (ft(i), ft(k) + ft(u))
}

impl Sampler {
    pub fn sample(&mut self) -> Stats {
        let (idle, total) = cpu_times();
        let (di, dt) = (idle.saturating_sub(self.cpu.0), total.saturating_sub(self.cpu.1));
        let first = self.cpu.1 == 0;
        self.cpu = (idle, total);
        let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        unsafe {
            let _ = GlobalMemoryStatusEx(&mut m);
        }
        let mut p = PERFORMANCE_INFORMATION { cb: size_of::<PERFORMANCE_INFORMATION>() as u32, ..Default::default() };
        unsafe {
            let _ = GetPerformanceInfo(&mut p, p.cb);
        }
        let pages = |n: usize| (n * p.PageSize) as u64;
        let disks = disks();
        let letters: Vec<char> = disks.iter().map(|d| d.letter).collect();
        let (rx, tx, link) = traffic();
        let now = Instant::now();
        let (mut down, mut up) = (0.0, 0.0);
        if let Some((r0, t0, at)) = self.net {
            let s = (now - at).as_secs_f64().max(0.001);
            (down, up) = (rx.saturating_sub(r0) as f64 / s, tx.saturating_sub(t0) as f64 / s);
        }
        self.net = Some((rx, tx, now));
        let clock = match &mut self.clock {
            Some(c) => c.sample(),
            // It needs two looks, so nothing comes of the first.
            none => {
                *none = crate::heat::Clock::new();
                None
            }
        };
        Stats {
            cpu: if first || dt == 0 { 0.0 } else { 1.0 - di as f32 / dt as f32 },
            cpu_name: self.cpu_name.get_or_insert_with(crate::heat::processor).clone(),
            clock,
            celsius: self.heat.cpu(),
            gpu: self.gpu(),
            mem_used: m.ullTotalPhys - m.ullAvailPhys,
            mem_total: m.ullTotalPhys,
            committed: pages(p.CommitTotal),
            commit_limit: pages(p.CommitLimit),
            cached: pages(p.SystemCache),
            disks,
            drives: self.drives.sample(&letters),
            down,
            up,
            received: rx,
            sent: tx,
            link,
        }
    }

    fn gpu(&mut self) -> Option<crate::gpu::Gpu> {
        if self.card.is_none() {
            if self.no_card > 0 {
                self.no_card -= 1;
                return None;
            }
            self.card = crate::gpu::Card::find();
            self.no_card = 15;
        }
        let now = self.card.as_mut()?.sample();
        if now.is_none() {
            self.card = None;
        }
        now
    }

    /// The hungriest programs, processes of one program added together.
    pub fn top(&mut self, n: usize, by_memory: bool) -> Vec<Process> {
        let mut out: Vec<Process> = vec![];
        let mut seen = std::collections::HashMap::new();
        let (_, total) = cpu_times();
        let dt = total.saturating_sub(self.process_total).max(1);
        unsafe {
            let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
            let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
            let mut more = Process32FirstW(s, &mut e).is_ok();
            while more {
                let pid = e.th32ProcessID;
                if let Some(p) = (pid > 4).then(|| OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()).flatten() {
                    let mut c = PROCESS_MEMORY_COUNTERS_EX::default();
                    let _ = GetProcessMemoryInfo(p, &mut c as *mut _ as _, size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32);
                    let (mut a, mut b, mut k, mut u) = Default::default();
                    let _ = GetProcessTimes(p, &mut a, &mut b, &mut k, &mut u);
                    let (mut buf, mut len) = ([0u16; 1024], 1024u32);
                    let exe = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).map(|_| String::from_utf16_lossy(&buf[..len as usize])).unwrap_or_default();
                    let _ = CloseHandle(p);
                    let used = ft(k) + ft(u);
                    let cpu = self.per_process.get(&pid).map_or(0.0, |old| used.saturating_sub(*old) as f32 / dt as f32);
                    seen.insert(pid, used);
                    if !exe.is_empty() {
                        match out.iter_mut().find(|o| o.exe == exe) {
                            Some(o) => {
                                o.cpu += cpu;
                                o.memory += c.PrivateUsage as u64;
                            }
                            None => out.push(Process { exe, cpu, memory: c.PrivateUsage as u64 }),
                        }
                    }
                }
                more = Process32NextW(s, &mut e).is_ok();
            }
            let _ = CloseHandle(s);
        }
        self.per_process = seen;
        self.process_total = total;
        if by_memory {
            out.sort_by_key(|p| std::cmp::Reverse(p.memory));
        } else {
            out.sort_by(|a, b| b.cpu.total_cmp(&a.cpu).then(b.memory.cmp(&a.memory)));
        }
        out.truncate(n);
        out
    }
}

fn traffic() -> (u64, u64, u64) {
    unsafe {
        // Only the interface that leads to the internet; virtual ones would count twice.
        let mut i = 0u32;
        if GetBestInterface(u32::from_le_bytes([1, 1, 1, 1]), &mut i) != 0 {
            return (0, 0, 0);
        }
        let mut row = MIB_IF_ROW2 { InterfaceIndex: i, ..Default::default() };
        if GetIfEntry2(&mut row).is_err() {
            return (0, 0, 0);
        }
        (row.InOctets, row.OutOctets, row.ReceiveLinkSpeed)
    }
}

pub fn disks() -> Vec<Disk> {
    const FIXED: u32 = 3;
    let mask = unsafe { GetLogicalDrives() };
    (0..26u32)
        .filter(|i| mask & (1 << i) != 0)
        .filter_map(|i| unsafe {
            let letter = (b'A' + i as u8) as char;
            let root = HSTRING::from(format!("{letter}:\\"));
            if GetDriveTypeW(&root) != FIXED {
                return None;
            }
            let (mut free, mut total) = (0u64, 0u64);
            GetDiskFreeSpaceExW(&root, Some(&mut free), Some(&mut total), None).ok()?;
            let mut b = [0u16; 64];
            let _ = GetVolumeInformationW(&root, Some(&mut b), None, None, None, None);
            (total > 0).then(|| Disk { letter, label: crate::util::text(&b), free, total })
        })
        .collect()
}
