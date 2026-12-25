//! How long the way to the internet takes, and through which router it goes.
use std::net::{Ipv4Addr, UdpSocket};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::NetworkManagement::IpHelper::*;

/// Cloudflare's name server, near to most of the world and made to be asked.
const FAR: Ipv4Addr = Ipv4Addr::new(1, 1, 1, 1);
/// Milliseconds until an answer counts as lost.
pub const LOST: u32 = 900;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Echo {
    /// Milliseconds; `None`: no answer.
    pub internet: Option<u32>,
    pub router: Option<u32>,
    /// Of the Wi-Fi, 0–100.
    pub signal: Option<u32>,
    pub address: Option<Ipv4Addr>,
    pub gateway: Option<Ipv4Addr>,
}

struct Icmp(HANDLE);
impl Drop for Icmp {
    fn drop(&mut self) {
        let _ = unsafe { IcmpCloseHandle(self.0) };
    }
}
impl Icmp {
    fn ask(&self, to: Ipv4Addr, wait: u32) -> Option<u32> {
        const TEXT: [u8; 32] = [b'.'; 32];
        // One answer, what was sent, and room for an error message, as Windows wants it.
        #[repr(C, align(8))]
        struct Room([u8; size_of::<ICMP_ECHO_REPLY>() + 32 + 8 + 16]);
        let mut b = Room([0; _]);
        let n = unsafe { IcmpSendEcho(self.0, u32::from_ne_bytes(to.octets()), TEXT.as_ptr() as _, 32, None, b.0.as_mut_ptr() as _, size_of::<Room>() as u32, wait) };
        let r = unsafe { &*(b.0.as_ptr() as *const ICMP_ECHO_REPLY) };
        (n > 0 && r.Status == 0).then_some(r.RoundTripTime)
    }
}

/// The way out: nothing is sent to find it.
fn way() -> (Option<Ipv4Addr>, Option<Ipv4Addr>) {
    let own = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).and_then(|s| s.connect((FAR, 53)).and_then(|_| s.local_addr())).ok();
    let address = own.and_then(|a| if let std::net::IpAddr::V4(a) = a.ip() { Some(a) } else { None });
    let mut row = MIB_IPFORWARDROW::default();
    let found = unsafe { GetBestRoute(u32::from_ne_bytes(FAR.octets()), None, &mut row) } == 0;
    (address, found.then(|| Ipv4Addr::from(row.dwForwardNextHop.to_ne_bytes())).filter(|a| !a.is_unspecified()))
}

/// Takes up to a second and a bit when nobody answers.
pub fn echo() -> Echo {
    let (address, gateway) = way();
    let signal = crate::net::signal();
    let Some(icmp) = unsafe { IcmpCreateFile() }.ok().map(Icmp) else { return Echo { signal, address, gateway, ..Default::default() } };
    Echo { internet: icmp.ask(FAR, LOST), router: gateway.and_then(|g| icmp.ask(g, 300)), signal, address, gateway }
}
