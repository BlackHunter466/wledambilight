// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026

//! WLED Audio Sync V2 packet format and UDP sender.
//!
//! Reference: https://github.com/atuline/WLED/wiki/UDP-Sound-Sync
//! Packet is 44 bytes, little-endian, packed, header `"00002"`.
//! Default destination: multicast 239.0.0.1 port 11988.

use std::net::{SocketAddr, ToSocketAddrs, UdpSocket};

pub const UDP_SYNC_HEADER_V2: &[u8; 6] = b"00002\0";

#[repr(C, packed)]
#[derive(Clone, Copy, Debug)]
pub struct AudioSyncPacket {
    pub header: [u8; 6],
    pub sample_raw: f32,
    pub sample_smth: f32,
    pub sample_peak: f32,
    pub fft_magnitude: [f32; 16],
    #[allow(non_snake_case)]
    pub FFT_MajorPeak: f32,
}

impl AudioSyncPacket {
    pub fn silence() -> Self {
        Self {
            header: *UDP_SYNC_HEADER_V2,
            sample_raw: 0.0,
            sample_smth: 0.0,
            sample_peak: 0.0,
            fft_magnitude: [0.0; 16],
            FFT_MajorPeak: 0.0,
        }
    }

    pub fn to_bytes(&self) -> [u8; 44] {
        let mut buf = [0u8; 44];
        buf[0..6].copy_from_slice(&self.header);
        buf[6..10].copy_from_slice(&self.sample_raw.to_le_bytes());
        buf[10..14].copy_from_slice(&self.sample_smth.to_le_bytes());
        buf[14..18].copy_from_slice(&self.sample_peak.to_le_bytes());
        for (i, band) in self.fft_magnitude.iter().enumerate() {
            let off = 18 + i * 4;
            buf[off..off + 4].copy_from_slice(&band.to_le_bytes());
        }
        buf[40..44].copy_from_slice(&self.FFT_MajorPeak.to_le_bytes());
        buf
    }
}

pub struct SoundSyncSender {
    sock: UdpSocket,
    dest: SocketAddr,
}

impl SoundSyncSender {
    pub fn connect(target: &str) -> std::io::Result<Self> {
        let dest = resolve(target)?;
        let bind: SocketAddr = if dest.is_ipv4() {
            "0.0.0.0:0".parse().unwrap()
        } else {
            "[::]:0".parse().unwrap()
        };
        let sock = UdpSocket::bind(bind)?;
        if dest.ip().is_multicast() {
            sock.set_multicast_ttl_v4(1)?;
        }
        sock.set_nonblocking(true)?;
        Ok(Self { sock, dest })
    }

    pub fn send(&mut self, packet: &AudioSyncPacket) -> std::io::Result<()> {
        let bytes = packet.to_bytes();
        match self.sock.send_to(&bytes, self.dest) {
            Ok(_) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => Ok(()),
            Err(e) => Err(e),
        }
    }

    pub fn destination(&self) -> SocketAddr {
        self.dest
    }
}

fn resolve(target: &str) -> std::io::Result<SocketAddr> {
    let target = target.trim();
    if let Ok(addr) = target.parse::<SocketAddr>() {
        return Ok(addr);
    }
    if let Ok(ip) = target.parse::<std::net::IpAddr>() {
        return Ok(SocketAddr::new(ip, 11988));
    }
    let with_port = if target.contains(':') {
        target.to_string()
    } else {
        format!("{target}:11988")
    };
    with_port
        .to_socket_addrs()?
        .next()
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "no address"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_packet_is_44_bytes_with_v2_header() {
        let p = AudioSyncPacket::silence();
        let b = p.to_bytes();
        assert_eq!(b.len(), 44);
        assert_eq!(&b[0..5], b"00002");
        assert!(b[6..].iter().all(|&x| x == 0));
    }

    #[test]
    fn floats_are_little_endian() {
        let mut p = AudioSyncPacket::silence();
        p.sample_raw = 1.0;
        p.FFT_MajorPeak = 440.0;
        let b = p.to_bytes();
        assert_eq!(&b[6..10], &1.0f32.to_le_bytes());
        assert_eq!(&b[40..44], &440.0f32.to_le_bytes());
    }

    #[test]
    fn sender_accepts_multicast_address() {
        let s = SoundSyncSender::connect("239.0.0.1:11988").expect("bind");
        assert!(s.destination().ip().is_multicast());
    }
}
