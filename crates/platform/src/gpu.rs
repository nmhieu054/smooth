//! The graphics card, asked the way Task Manager asks. Only reads; no driver of a maker is called.
use std::time::Instant;
use windows::Wdk::Graphics::Direct3D::*;
use windows::Win32::Foundation::LUID;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Gpu {
    pub name: String,
    /// 0–1: of the part that works the hardest.
    pub load: f32,
    /// Which part that is.
    pub busy: Engine,
    pub celsius: f32,
    /// MHz.
    pub clock: f32,
    pub clock_max: f32,
    pub memory_clock: f32,
    pub fan: u32,
    /// 0–1 of what the card may take.
    pub power: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Engine {
    Drawing,
    Video,
    Copy,
    #[default]
    Other,
}

pub struct Card {
    handle: u32,
    luid: LUID,
    name: String,
    nodes: Vec<Engine>,
    ran: Vec<i64>,
    at: Option<Instant>,
}

impl Drop for Card {
    fn drop(&mut self) {
        close(self.handle);
    }
}

fn close(handle: u32) {
    let _ = unsafe { D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: handle }) };
}
fn ask<T: Default>(handle: u32, what: KMTQUERYADAPTERINFOTYPE) -> Option<T> {
    let mut out = T::default();
    let mut q = D3DKMT_QUERYADAPTERINFO { hAdapter: handle, Type: what, pPrivateDriverData: &mut out as *mut T as _, PrivateDriverDataSize: size_of::<T>() as u32 };
    unsafe { D3DKMTQueryAdapterInfo(&mut q) }.is_ok().then_some(out)
}

fn engine(handle: u32, node: u32) -> Engine {
    let mut m = D3DKMT_NODEMETADATA { NodeOrdinalAndAdapterIndex: node, ..Default::default() };
    let mut q = D3DKMT_QUERYADAPTERINFO { hAdapter: handle, Type: KMTQAITYPE_NODEMETADATA, pPrivateDriverData: &raw mut m as _, PrivateDriverDataSize: size_of_val(&m) as u32 };
    if unsafe { D3DKMTQueryAdapterInfo(&mut q) }.is_err() {
        return Engine::Other;
    }
    // Some makers call an engine only by a name, such as “High Priority 3D” or “Video Codec 0”.
    let name = m.NodeData.FriendlyName;
    let name = crate::util::text(&name).to_lowercase();
    match m.NodeData.EngineType {
        DXGK_ENGINE_TYPE_3D => Engine::Drawing,
        DXGK_ENGINE_TYPE_VIDEO_DECODE | DXGK_ENGINE_TYPE_VIDEO_ENCODE | DXGK_ENGINE_TYPE_VIDEO_PROCESSING => Engine::Video,
        DXGK_ENGINE_TYPE_COPY => Engine::Copy,
        _ if name.contains("3d") => Engine::Drawing,
        _ if name.contains("video") => Engine::Video,
        _ => Engine::Other,
    }
}

impl Card {
    /// The first card that knows its temperature.
    pub fn find() -> Option<Card> {
        let mut list = [D3DKMT_ADAPTERINFO::default(); 16];
        let mut e = D3DKMT_ENUMADAPTERS2 { NumAdapters: list.len() as u32, pAdapters: list.as_mut_ptr() };
        unsafe { D3DKMTEnumAdapters2(&mut e) }.ok().ok()?;
        let mut found = None;
        for a in &list[..e.NumAdapters as usize] {
            let warm = found.is_none() && ask::<D3DKMT_ADAPTER_PERFDATA>(a.hAdapter, KMTQAITYPE_ADAPTERPERFDATA).is_some_and(|p| p.Temperature > 0);
            if !warm {
                close(a.hAdapter);
                continue;
            }
            let name = ask::<D3DKMT_ADAPTERREGISTRYINFO>(a.hAdapter, KMTQAITYPE_ADAPTERREGISTRYINFO).map(|r| crate::util::text(&r.AdapterString)).unwrap_or_default();
            let mut q = D3DKMT_QUERYSTATISTICS { Type: D3DKMT_QUERYSTATISTICS_ADAPTER, AdapterLuid: a.AdapterLuid, ..Default::default() };
            let nodes = if unsafe { D3DKMTQueryStatistics(&raw mut q) }.is_ok() { unsafe { q.QueryResult.AdapterInformation.NodeCount } } else { 0 };
            found = Some(Card { handle: a.hAdapter, luid: a.AdapterLuid, name, nodes: (0..nodes.min(64)).map(|i| engine(a.hAdapter, i)).collect(), ran: vec![], at: None });
        }
        found
    }

    /// `None` once the card is gone, as after its driver was started again.
    pub fn sample(&mut self) -> Option<Gpu> {
        let p = ask::<D3DKMT_ADAPTER_PERFDATA>(self.handle, KMTQAITYPE_ADAPTERPERFDATA)?;
        let n = ask::<D3DKMT_NODE_PERFDATA>(self.handle, KMTQAITYPE_NODEPERFDATA).unwrap_or_default();
        const MHZ: f32 = 1e6;
        let (load, busy) = self.load();
        Some(Gpu {
            name: self.name.clone(),
            load,
            busy,
            celsius: p.Temperature as f32 / 10.0,
            clock: n.Frequency as f32 / MHZ,
            clock_max: n.MaxFrequency as f32 / MHZ,
            memory_clock: p.MemoryFrequency as f32 / MHZ,
            fan: p.FanRPM,
            power: p.Power as f32 / 1000.0,
        })
    }

    /// How long each engine ran since the last look.
    fn load(&mut self) -> (f32, Engine) {
        let ran: Vec<i64> = (0..self.nodes.len() as u32)
            .map(|i| {
                let mut q = D3DKMT_QUERYSTATISTICS { Type: D3DKMT_QUERYSTATISTICS_NODE, AdapterLuid: self.luid, ..Default::default() };
                q.Anonymous.QueryNode = D3DKMT_QUERYSTATISTICS_QUERY_NODE { NodeId: i };
                if unsafe { D3DKMTQueryStatistics(&raw mut q) }.is_ok() {
                    unsafe { q.QueryResult.NodeInformation.GlobalInformation.RunningTime }
                } else {
                    0
                }
            })
            .collect();
        let now = Instant::now();
        // In units of 100 ns.
        let (most, busy) = ran.iter().zip(&self.ran).zip(&self.nodes).map(|((a, b), e)| ((a - b).max(0), *e)).max_by_key(|m| m.0).unwrap_or_default();
        let load = self.at.map_or(0.0, |t| most as f64 / 1e7 / (now - t).as_secs_f64().max(0.001));
        (self.ran, self.at) = (ran, Some(now));
        (load.clamp(0.0, 1.0) as f32, busy)
    }
}
