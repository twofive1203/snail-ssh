//! Zmodem (`rz` / `sz`) 协议检测与异步传输状态机。
//!
//! 关键约束：
//! - 必须在 `ssh.rs` 输出泵的原始字节层（UTF-8 解码之前）拦截 Zmodem 帧，
//!   避免二进制帧经 UTF-8 解码损坏；
//! - 传输期间暂停向 xterm 和会话日志转发原始帧；
//! - 超时 / 取消 / Ctrl+C / 协议异常时立即发送标准中止序列（5×CAN + 5×BS）
//!   并恢复普通 PTY 转发，防止远端 Shell 卡死。

use crate::conn::ShellChannel;
use crate::sftp::TransferProgressPayload;
use russh::ChannelMsg;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use tokio::sync::mpsc as tokio_mpsc;

pub const ZPAD: u8 = b'*'; // 0x2A
pub const ZDLE: u8 = 0x18; // CAN
pub const ZBIN: u8 = b'A'; // 0x41 (16-bit CRC binary header)
pub const ZHEX: u8 = b'B'; // 0x42 (16-bit CRC hex header)
pub const ZBIN32: u8 = b'C'; // 0x43 (32-bit CRC binary header)

pub const ZRQINIT: u8 = 0;
pub const ZRINIT: u8 = 1;
pub const ZSINIT: u8 = 2;
pub const ZACK: u8 = 3;
pub const ZFILE: u8 = 4;
pub const ZSKIP: u8 = 5;
pub const ZABORT: u8 = 7;
pub const ZFIN: u8 = 8;
pub const ZRPOS: u8 = 9;
pub const ZDATA: u8 = 10;
pub const ZEOF: u8 = 11;
pub const ZFERR: u8 = 12;
pub const ZCAN: u8 = 16;

pub const ZCRCE: u8 = 0x68; // CRC next, frame ends, header follows
pub const ZCRCG: u8 = 0x69; // CRC next, frame continues nonstop
pub const ZCRCQ: u8 = 0x6A; // CRC next, frame continuous, ZACK expected
pub const ZCRCW: u8 = 0x6B; // CRC next, ZACK expected, end of frame
pub const ZRUB0: u8 = 0x6C; // translate to 0x7F
pub const ZRUB1: u8 = 0x6D; // translate to 0xFF

/// ZRINIT 能力位：全双工 + 可叠加 + 32 位 CRC
const CANFDX: u8 = 0x01;
const CANOVIO: u8 = 0x02;
const CANFC32: u8 = 0x20;

/// 标准 Zmodem 中止序列：5×CAN + 5×BS
pub const ABORT_SEQ: [u8; 10] = [
    0x18, 0x18, 0x18, 0x18, 0x18, 0x08, 0x08, 0x08, 0x08, 0x08,
];

const ZMODEM_IO_TIMEOUT: Duration = Duration::from_secs(30);
const ZMODEM_OFFER_TIMEOUT: Duration = Duration::from_secs(120);
const PROGRESS_INTERVAL: Duration = Duration::from_millis(150);
const UPLOAD_SUBPACKET_SIZE: usize = 2048;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ZmodemDirection {
    Upload,
    Download,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ZmodemOfferPayload {
    pub session_id: String,
    pub direction: ZmodemDirection,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ZmodemDonePayload {
    pub session_id: String,
    pub task_id: String,
    pub direction: ZmodemDirection,
    pub ok: bool,
    pub cancelled: bool,
    pub message: String,
}

/// 供 `ssh.rs` 输出泵与前端命令通信的 Zmodem 控制指令
#[derive(Debug, Clone)]
pub enum ZmodemDecision {
    AcceptUpload { paths: Vec<String>, task_id: String },
    AcceptDownload { target_dir: String, task_id: String },
    Cancel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZHeader {
    pub frame_type: u8,
    pub flags: [u8; 4],
    pub is_crc32: bool,
}

impl ZHeader {
    pub fn pos(&self) -> u32 {
        u32::from_le_bytes(self.flags)
    }
}

/// XMODEM CRC-16 (poly 0x1021, init 0x0000)
pub fn crc16_update(mut crc: u16, byte: u8) -> u16 {
    crc ^= (byte as u16) << 8;
    for _ in 0..8 {
        if (crc & 0x8000) != 0 {
            crc = (crc << 1) ^ 0x1021;
        } else {
            crc <<= 1;
        }
    }
    crc
}

pub fn crc16(data: &[u8]) -> u16 {
    data.iter().fold(0u16, |acc, &b| crc16_update(acc, b))
}

/// IEEE CRC-32 (reflected poly 0xEDB88320, init 0xFFFFFFFF, xorout 0xFFFFFFFF)
pub fn crc32_update(mut crc: u32, byte: u8) -> u32 {
    crc ^= byte as u32;
    for _ in 0..8 {
        if (crc & 1) != 0 {
            crc = (crc >> 1) ^ 0xEDB8_8320;
        } else {
            crc >>= 1;
        }
    }
    crc
}

pub fn crc32(data: &[u8]) -> u32 {
    !data.iter().fold(0xFFFF_FFFFu32, |acc, &b| crc32_update(acc, b))
}

/// 编码 ZHEX 帧（用于握手与控制帧，兼容所有 lrzsz 实现）
pub fn encode_hex_header(frame_type: u8, flags: [u8; 4]) -> Vec<u8> {
    let payload = [frame_type, flags[0], flags[1], flags[2], flags[3]];
    let c = crc16(&payload);
    let bytes = [
        payload[0],
        payload[1],
        payload[2],
        payload[3],
        payload[4],
        (c >> 8) as u8,
        (c & 0xFF) as u8,
    ];
    let mut out = Vec::with_capacity(24);
    out.push(ZPAD);
    out.push(ZPAD);
    out.push(ZDLE);
    out.push(ZHEX);
    for b in bytes {
        out.push(hex_nibble(b >> 4));
        out.push(hex_nibble(b & 0x0F));
    }
    out.push(b'\r');
    out.push(0x8A); // LF | 0x80 per Zmodem spec
    if frame_type != ZFIN && frame_type != ZACK {
        out.push(0x11); // XON
    }
    out
}

/// 编码 ZBIN 帧（16 位 CRC 二进制头）
pub fn encode_bin_header(frame_type: u8, flags: [u8; 4]) -> Vec<u8> {
    let payload = [frame_type, flags[0], flags[1], flags[2], flags[3]];
    let c = crc16(&payload);
    let mut out = Vec::with_capacity(18);
    out.push(ZPAD);
    out.push(ZDLE);
    out.push(ZBIN);
    for b in payload {
        push_zdle_escaped(&mut out, b);
    }
    push_zdle_escaped(&mut out, (c >> 8) as u8);
    push_zdle_escaped(&mut out, (c & 0xFF) as u8);
    out
}

/// 编码带 ZDLE 转义与 CRC-16 的数据子包
pub fn encode_subpacket_crc16(data: &[u8], frame_end: u8) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() + 16);
    let mut crc = 0u16;
    for &b in data {
        crc = crc16_update(crc, b);
        push_zdle_escaped(&mut out, b);
    }
    crc = crc16_update(crc, frame_end);
    out.push(ZDLE);
    out.push(frame_end);
    push_zdle_escaped(&mut out, (crc >> 8) as u8);
    push_zdle_escaped(&mut out, (crc & 0xFF) as u8);
    out
}

fn push_zdle_escaped(out: &mut Vec<u8>, b: u8) {
    match b {
        // ZDLE、XON/XOFF、DLE、带高位变体与 CR/@ 均做转义确保通道透明
        ZDLE | 0x10 | 0x11 | 0x13 | 0x90 | 0x91 | 0x93 | 0x0D | 0x8D => {
            out.push(ZDLE);
            out.push(b ^ 0x40);
        }
        0x7F => {
            out.push(ZDLE);
            out.push(ZRUB0);
        }
        0xFF => {
            out.push(ZDLE);
            out.push(ZRUB1);
        }
        _ => out.push(b),
    }
}

fn hex_nibble(v: u8) -> u8 {
    match v & 0x0F {
        0..=9 => b'0' + (v & 0x0F),
        n => b'a' + (n - 10),
    }
}

fn from_hex_digit(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// 轻量 Zmodem 起始序列跨分片检测器。
/// 扫描原始字节流中的 `**\x18B00` (ZRQINIT -> 远端 `sz`) 与 `**\x18B01` (ZRINIT -> 远端 `rz`)。
pub struct ZmodemDetector {
    tail: Vec<u8>,
}

impl Default for ZmodemDetector {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectHit {
    pub direction: ZmodemDirection,
    /// 在本次输入之前可安全转发给终端的普通前缀字节
    pub prefix: Vec<u8>,
    /// 包含 Zmodem 起始帧在内的剩余字节（交由 Zmodem 接收缓冲消费）
    pub zmodem_bytes: Vec<u8>,
}

impl ZmodemDetector {
    const PATTERN_SZ: [u8; 6] = [b'*', b'*', 0x18, b'B', b'0', b'0'];
    const PATTERN_RZ: [u8; 6] = [b'*', b'*', 0x18, b'B', b'0', b'1'];
    const TAIL_KEEP: usize = 5;

    pub fn new() -> Self {
        Self { tail: Vec::new() }
    }

    pub fn reset(&mut self) {
        self.tail.clear();
    }

    /// 喂入一段原始字节：命中时返回 `Some(DetectHit)`，未命中返回 `None`。
    pub fn scan(&mut self, incoming: &[u8]) -> Option<DetectHit> {
        if incoming.is_empty() {
            return None;
        }
        let mut combined = Vec::with_capacity(self.tail.len() + incoming.len());
        combined.extend_from_slice(&self.tail);
        combined.extend_from_slice(incoming);

        let hit_pos = find_pattern(&combined, &Self::PATTERN_RZ)
            .map(|p| (p, ZmodemDirection::Upload))
            .into_iter()
            .chain(find_pattern(&combined, &Self::PATTERN_SZ).map(|p| (p, ZmodemDirection::Download)))
            .min_by_key(|(p, _)| *p);

        if let Some((pos, direction)) = hit_pos {
            let tail_len = self.tail.len();
            self.tail.clear();
            let prefix = if pos > tail_len {
                incoming[..pos - tail_len].to_vec()
            } else {
                Vec::new()
            };
            let zmodem_bytes = combined[pos..].to_vec();
            return Some(DetectHit {
                direction,
                prefix,
                zmodem_bytes,
            });
        }

        // 未命中：保留末尾 5 字节以便识别跨分片的 6 字节特征头
        let keep = combined.len().min(Self::TAIL_KEEP);
        self.tail.clear();
        self.tail.extend_from_slice(&combined[combined.len() - keep..]);
        None
    }
}

fn find_pattern(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// 封装通道字节流读取器：支持从已预读的缓冲继续读取、超时控制与 Ctrl+C/取消信号监听。
struct ChannelReader<'a> {
    channel: &'a mut ShellChannel,
    cancel_rx: &'a mut tokio_mpsc::Receiver<ZmodemCancelSignal>,
    buf: VecDeque<u8>,
    cancelled: bool,
    can_count: usize,
}

#[derive(Debug, Clone, Copy)]
pub enum ZmodemCancelSignal {
    Cancel,
}

#[derive(Debug)]
enum ZError {
    Cancelled,
    RemoteAbort,
    Timeout,
    ChannelClosed,
    Protocol(String),
    Io(String),
}

impl std::fmt::Display for ZError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ZError::Cancelled => write!(f, "用户已取消 Zmodem 传输"),
            ZError::RemoteAbort => write!(f, "远端中止了 Zmodem 传输"),
            ZError::Timeout => write!(f, "Zmodem 传输超时"),
            ZError::ChannelClosed => write!(f, "SSH 通道已关闭"),
            ZError::Protocol(s) => write!(f, "Zmodem 协议错误: {}", s),
            ZError::Io(s) => write!(f, "本地文件读写错误: {}", s),
        }
    }
}

impl<'a> ChannelReader<'a> {
    fn new(
        channel: &'a mut ShellChannel,
        cancel_rx: &'a mut tokio_mpsc::Receiver<ZmodemCancelSignal>,
        initial: Vec<u8>,
    ) -> Self {
        Self {
            channel,
            cancel_rx,
            buf: VecDeque::from(initial),
            cancelled: false,
            can_count: 0,
        }
    }

    fn check_cancel_nonblocking(&mut self) -> Result<(), ZError> {
        if self.cancelled {
            return Err(ZError::Cancelled);
        }
        if self.cancel_rx.try_recv().is_ok() {
            self.cancelled = true;
            return Err(ZError::Cancelled);
        }
        Ok(())
    }

    async fn send_bytes(&mut self, bytes: Vec<u8>) -> Result<(), ZError> {
        self.check_cancel_nonblocking()?;
        self.channel
            .data_bytes(bytes)
            .await
            .map_err(|_| ZError::ChannelClosed)
    }

    async fn read_byte(&mut self, timeout: Duration) -> Result<u8, ZError> {
        self.check_cancel_nonblocking()?;
        if let Some(b) = self.buf.pop_front() {
            return Ok(b);
        }
        let deadline = Instant::now() + timeout;
        loop {
            let remain = deadline.saturating_duration_since(Instant::now());
            if remain.is_zero() {
                return Err(ZError::Timeout);
            }
            tokio::select! {
                sig = self.cancel_rx.recv() => {
                    if sig.is_some() {
                        self.cancelled = true;
                        return Err(ZError::Cancelled);
                    }
                }
                msg = tokio::time::timeout(remain, self.channel.wait()) => {
                    match msg {
                        Err(_) => return Err(ZError::Timeout),
                        Ok(None) | Ok(Some(ChannelMsg::Eof)) | Ok(Some(ChannelMsg::Close)) => {
                            return Err(ZError::ChannelClosed);
                        }
                        Ok(Some(ChannelMsg::Data { data })) | Ok(Some(ChannelMsg::ExtendedData { data, .. })) => {
                            if !data.is_empty() {
                                self.buf.extend(data.iter().copied());
                                if let Some(b) = self.buf.pop_front() {
                                    return Ok(b);
                                }
                            }
                        }
                        Ok(Some(_)) => {}
                    }
                }
            }
        }
    }

    async fn read_zdle_byte(&mut self, timeout: Duration) -> Result<u8, ZError> {
        loop {
            let b = self.read_byte(timeout).await?;
            if b == 0x11 || b == 0x13 || b == 0x91 || b == 0x93 {
                // 忽略流控字符 XON / XOFF
                continue;
            }
            if b != ZDLE {
                self.can_count = 0;
                return Ok(b);
            }
            self.can_count += 1;
            if self.can_count >= 5 {
                return Err(ZError::RemoteAbort);
            }
            let next = self.read_byte(timeout).await?;
            if next == ZDLE {
                self.can_count += 1;
                if self.can_count >= 5 {
                    return Err(ZError::RemoteAbort);
                }
                continue;
            }
            self.can_count = 0;
            return match next {
                ZRUB0 => Ok(0x7F),
                ZRUB1 => Ok(0xFF),
                other => Ok(other ^ 0x40),
            };
        }
    }

    async fn read_hex_byte(&mut self, timeout: Duration) -> Result<u8, ZError> {
        let hi = self.read_byte(timeout).await?;
        let lo = self.read_byte(timeout).await?;
        let h = from_hex_digit(hi).ok_or_else(|| ZError::Protocol("无效 HEX 高半字节".into()))?;
        let l = from_hex_digit(lo).ok_or_else(|| ZError::Protocol("无效 HEX 低半字节".into()))?;
        Ok((h << 4) | l)
    }

    /// 读取下一帧 Zmodem 帧头（支持 ZHEX / ZBIN / ZBIN32）。
    async fn read_header(&mut self, timeout: Duration) -> Result<ZHeader, ZError> {
        let mut can_seq = 0usize;
        loop {
            let b = self.read_byte(timeout).await?;
            if b == ZDLE {
                can_seq += 1;
                if can_seq >= 5 {
                    return Err(ZError::RemoteAbort);
                }
                continue;
            }
            if b == ZPAD {
                can_seq = 0;
                // 跳过后续 ZPAD，直到 ZDLE
                let mut c = self.read_byte(timeout).await?;
                while c == ZPAD {
                    c = self.read_byte(timeout).await?;
                }
                if c != ZDLE {
                    continue;
                }
                let kind = self.read_byte(timeout).await?;
                match kind {
                    ZHEX => {
                        let mut raw = [0u8; 7];
                        for slot in &mut raw {
                            *slot = self.read_hex_byte(timeout).await?;
                        }
                        let expected = crc16(&raw[..5]);
                        let got = u16::from_be_bytes([raw[5], raw[6]]);
                        if expected != got {
                            return Err(ZError::Protocol("ZHEX 帧头 CRC16 校验失败".into()));
                        }
                        // 消费尾随 CR/LF/XON（容忍非严格实现）
                        for _ in 0..3 {
                            if let Some(&peek) = self.buf.front() {
                                if peek == b'\r' || peek == b'\n' || peek == 0x8A || peek == 0x11 {
                                    self.buf.pop_front();
                                } else {
                                    break;
                                }
                            } else {
                                break;
                            }
                        }
                        return Ok(ZHeader {
                            frame_type: raw[0],
                            flags: [raw[1], raw[2], raw[3], raw[4]],
                            is_crc32: false,
                        });
                    }
                    ZBIN => {
                        let mut raw = [0u8; 7];
                        for slot in &mut raw {
                            *slot = self.read_zdle_byte(timeout).await?;
                        }
                        let expected = crc16(&raw[..5]);
                        let got = u16::from_be_bytes([raw[5], raw[6]]);
                        if expected != got {
                            return Err(ZError::Protocol("ZBIN 帧头 CRC16 校验失败".into()));
                        }
                        return Ok(ZHeader {
                            frame_type: raw[0],
                            flags: [raw[1], raw[2], raw[3], raw[4]],
                            is_crc32: false,
                        });
                    }
                    ZBIN32 => {
                        let mut raw = [0u8; 9];
                        for slot in &mut raw {
                            *slot = self.read_zdle_byte(timeout).await?;
                        }
                        let expected = crc32(&raw[..5]);
                        let got = u32::from_le_bytes([raw[5], raw[6], raw[7], raw[8]]);
                        if expected != got {
                            return Err(ZError::Protocol("ZBIN32 帧头 CRC32 校验失败".into()));
                        }
                        return Ok(ZHeader {
                            frame_type: raw[0],
                            flags: [raw[1], raw[2], raw[3], raw[4]],
                            is_crc32: true,
                        });
                    }
                    _ => continue,
                }
            } else {
                can_seq = 0;
            }
        }
    }

    /// 读取一个数据子包，返回 `(有效载荷, 帧尾类型 ZCRCE/ZCRCG/ZCRCQ/ZCRCW)`。
    async fn read_subpacket(
        &mut self,
        is_crc32: bool,
        timeout: Duration,
    ) -> Result<(Vec<u8>, u8), ZError> {
        let mut data = Vec::with_capacity(4096);
        let mut c16 = 0u16;
        let mut c32 = 0xFFFF_FFFFu32;
        let mut can_seq = 0usize;

        loop {
            let b = self.read_byte(timeout).await?;
            if b == 0x11 || b == 0x13 || b == 0x91 || b == 0x93 {
                continue;
            }
            if b != ZDLE {
                can_seq = 0;
                data.push(b);
                if is_crc32 {
                    c32 = crc32_update(c32, b);
                } else {
                    c16 = crc16_update(c16, b);
                }
                continue;
            }

            can_seq += 1;
            if can_seq >= 5 {
                return Err(ZError::RemoteAbort);
            }
            let next = self.read_byte(timeout).await?;
            if next == ZDLE {
                can_seq += 1;
                if can_seq >= 5 {
                    return Err(ZError::RemoteAbort);
                }
                continue;
            }
            can_seq = 0;

            match next {
                ZCRCE | ZCRCG | ZCRCQ | ZCRCW => {
                    if is_crc32 {
                        c32 = !crc32_update(c32, next);
                        let b0 = self.read_zdle_byte(timeout).await?;
                        let b1 = self.read_zdle_byte(timeout).await?;
                        let b2 = self.read_zdle_byte(timeout).await?;
                        let b3 = self.read_zdle_byte(timeout).await?;
                        let got = u32::from_le_bytes([b0, b1, b2, b3]);
                        if c32 != got {
                            return Err(ZError::Protocol("数据子包 CRC32 校验失败".into()));
                        }
                    } else {
                        c16 = crc16_update(c16, next);
                        let hi = self.read_zdle_byte(timeout).await?;
                        let lo = self.read_zdle_byte(timeout).await?;
                        let got = u16::from_be_bytes([hi, lo]);
                        if c16 != got {
                            return Err(ZError::Protocol("数据子包 CRC16 校验失败".into()));
                        }
                    }
                    return Ok((data, next));
                }
                ZRUB0 => {
                    data.push(0x7F);
                    if is_crc32 {
                        c32 = crc32_update(c32, 0x7F);
                    } else {
                        c16 = crc16_update(c16, 0x7F);
                    }
                }
                ZRUB1 => {
                    data.push(0xFF);
                    if is_crc32 {
                        c32 = crc32_update(c32, 0xFF);
                    } else {
                        c16 = crc16_update(c16, 0xFF);
                    }
                }
                other => {
                    let decoded = other ^ 0x40;
                    data.push(decoded);
                    if is_crc32 {
                        c32 = crc32_update(c32, decoded);
                    } else {
                        c16 = crc16_update(c16, decoded);
                    }
                }
            }
        }
    }
}

fn emit_progress(
    app: &AppHandle,
    task_id: &str,
    transferred: u64,
    total: u64,
    window_bytes: u64,
    elapsed: Duration,
    status: &str,
) {
    let secs = elapsed.as_secs_f64().max(0.001);
    let bps = window_bytes as f64 / secs;
    let speed = if bps < 1024.0 {
        format!("{:.0} B/s", bps)
    } else if bps < 1024.0 * 1024.0 {
        format!("{:.1} KB/s", bps / 1024.0)
    } else {
        format!("{:.2} MB/s", bps / 1024.0 / 1024.0)
    };
    let progress = if total == 0 {
        if status == "completed" { 100 } else { 0 }
    } else {
        ((transferred as f64 / total as f64) * 100.0).min(100.0) as u32
    };
    let _ = app.emit(
        &format!("sftp-progress-{}", task_id),
        TransferProgressPayload {
            task_id: task_id.to_string(),
            progress,
            speed,
            status: status.to_string(),
            transferred,
            total,
        },
    );
}

/// 解析 ZFILE 数据负载：`<filename>\0<size> <mtime> <mode> ...`
pub fn parse_zfile_payload(payload: &[u8]) -> Result<(String, u64), String> {
    let nul = payload
        .iter()
        .position(|&b| b == 0)
        .unwrap_or(payload.len());
    let raw_name = String::from_utf8_lossy(&payload[..nul]).to_string();
    // 防路径穿越：只取纯文件名，不允许子路径或 ..
    let clean_name = Path::new(&raw_name)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .filter(|n| !n.is_empty() && n != "." && n != "..")
        .ok_or_else(|| format!("非法的远端文件名: {}", raw_name))?;

    let mut size: u64 = 0;
    if nul + 1 < payload.len() {
        let meta = String::from_utf8_lossy(&payload[nul + 1..]);
        if let Some(first) = meta.split_whitespace().next() {
            size = first.trim_end_matches('\0').parse::<u64>().unwrap_or(0);
        }
    }
    Ok((clean_name, size))
}

/// 同名文件安全重命名（`foo.txt` -> `foo (1).txt`），避免下载覆盖用户已有文件
pub fn resolve_non_conflicting_path(dir: &Path, file_name: &str) -> PathBuf {
    let first = dir.join(file_name);
    if !first.exists() {
        return first;
    }
    let stem = Path::new(file_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(file_name);
    let ext = Path::new(file_name).extension().and_then(|s| s.to_str());
    for i in 1..10_000 {
        let candidate = match ext {
            Some(e) => dir.join(format!("{} ({}).{}", stem, i, e)),
            None => dir.join(format!("{} ({})", stem, i)),
        };
        if !candidate.exists() {
            return candidate;
        }
    }
    dir.join(format!("{}-{}", uuid::Uuid::new_v4(), file_name))
}

/// 等待前端用户决定接受或取消 Zmodem（同时排空远端重发帧并监听 Ctrl+C）。
pub async fn wait_for_decision(
    channel: &mut ShellChannel,
    decision_rx: &mut tokio_mpsc::Receiver<ZmodemDecision>,
    cancel_rx: &mut tokio_mpsc::Receiver<ZmodemCancelSignal>,
    buffered: &mut Vec<u8>,
) -> Option<ZmodemDecision> {
    let deadline = Instant::now() + ZMODEM_OFFER_TIMEOUT;
    loop {
        let remain = deadline.saturating_duration_since(Instant::now());
        if remain.is_zero() {
            return None;
        }
        tokio::select! {
            dec = decision_rx.recv() => {
                return dec;
            }
            sig = cancel_rx.recv() => {
                if sig.is_some() {
                    return Some(ZmodemDecision::Cancel);
                }
            }
            msg = tokio::time::timeout(remain, channel.wait()) => {
                match msg {
                    Ok(Some(ChannelMsg::Data { data })) | Ok(Some(ChannelMsg::ExtendedData { data, .. })) => {
                        if buffered.len() < 8192 {
                            buffered.extend_from_slice(&data);
                        }
                    }
                    Ok(None) | Ok(Some(ChannelMsg::Eof)) | Ok(Some(ChannelMsg::Close)) => {
                        return None;
                    }
                    _ => {}
                }
            }
        }
    }
}

/// 执行完整的 Zmodem 上传（本地文件 -> 远端 `rz`）
pub async fn run_upload(
    channel: &mut ShellChannel,
    cancel_rx: &mut tokio_mpsc::Receiver<ZmodemCancelSignal>,
    initial_bytes: Vec<u8>,
    local_paths: Vec<String>,
    task_id: &str,
    app: &AppHandle,
) -> Result<String, (bool, String)> {
    let mut reader = ChannelReader::new(channel, cancel_rx, initial_bytes);

    let mut files: Vec<(PathBuf, String, u64)> = Vec::new();
    let mut total_bytes: u64 = 0;
    for p in local_paths {
        let pb = PathBuf::from(&p);
        let meta = fs::metadata(&pb).map_err(|e| (false, format!("读取本地文件 {} 失败: {}", p, e)))?;
        if !meta.is_file() {
            return Err((false, format!("Zmodem 仅支持普通文件，跳过目录: {}", p)));
        }
        let name = pb
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .ok_or_else(|| (false, format!("无效文件名: {}", p)))?;
        total_bytes = total_bytes.saturating_add(meta.len());
        files.push((pb, name, meta.len()));
    }

    if files.is_empty() {
        let _ = reader.send_bytes(ABORT_SEQ.to_vec()).await;
        return Err((true, "未选择上传文件".into()));
    }

    let result: Result<Vec<String>, ZError> = async {
        // 先消费远端可能已在缓冲中的 ZRINIT
        let mut sent_names = Vec::new();
        let mut total_transferred: u64 = 0;
        let mut window_started = Instant::now();
        let mut window_bytes: u64 = 0;

        for (path, name, size) in files {
            // 发送 ZFILE 头 + `<name>\0<size>`
            reader
                .send_bytes(encode_bin_header(ZFILE, [0, 0, 0, 0]))
                .await?;
            let meta_payload = format!("{}\0{} 0 100644 0 1 {}", name, size, size);
            reader
                .send_bytes(encode_subpacket_crc16(meta_payload.as_bytes(), ZCRCW))
                .await?;

            // 等待远端返回 ZRPOS 或 ZSKIP（忽略重复的 ZRINIT）
            let start_pos: u64;
            loop {
                let hdr = reader.read_header(ZMODEM_IO_TIMEOUT).await?;
                match hdr.frame_type {
                    ZRINIT => continue,
                    ZSKIP => {
                        start_pos = u64::MAX;
                        break;
                    }
                    ZRPOS => {
                        start_pos = hdr.pos() as u64;
                        break;
                    }
                    ZABORT | ZCAN | ZFERR => return Err(ZError::RemoteAbort),
                    _ => continue,
                }
            }
            if start_pos == u64::MAX {
                continue;
            }

            let mut file = File::open(&path).map_err(|e| ZError::Io(e.to_string()))?;
            if start_pos > 0 {
                use std::io::Seek;
                file.seek(std::io::SeekFrom::Start(start_pos))
                    .map_err(|e| ZError::Io(e.to_string()))?;
            }

            let mut offset = start_pos;
            reader
                .send_bytes(encode_bin_header(ZDATA, (offset as u32).to_le_bytes()))
                .await?;

            let mut chunk_buf = vec![0u8; UPLOAD_SUBPACKET_SIZE];
            loop {
                reader.check_cancel_nonblocking()?;
                let n = file.read(&mut chunk_buf).map_err(|e| ZError::Io(e.to_string()))?;
                if n == 0 {
                    break;
                }
                let is_last = offset + n as u64 >= size;
                let frame_end = if is_last { ZCRCE } else { ZCRCG };
                reader
                    .send_bytes(encode_subpacket_crc16(&chunk_buf[..n], frame_end))
                    .await?;
                offset += n as u64;
                total_transferred = total_transferred.saturating_add(n as u64);
                window_bytes = window_bytes.saturating_add(n as u64);

                if window_started.elapsed() >= PROGRESS_INTERVAL {
                    emit_progress(
                        app,
                        task_id,
                        total_transferred,
                        total_bytes,
                        window_bytes,
                        window_started.elapsed(),
                        "running",
                    );
                    window_started = Instant::now();
                    window_bytes = 0;
                }
            }

            // 通知该文件发送完毕
            reader
                .send_bytes(encode_hex_header(ZEOF, (offset as u32).to_le_bytes()))
                .await?;
            loop {
                let hdr = reader.read_header(ZMODEM_IO_TIMEOUT).await?;
                match hdr.frame_type {
                    ZRINIT | ZACK => break,
                    ZABORT | ZCAN | ZFERR => return Err(ZError::RemoteAbort),
                    _ => continue,
                }
            }
            sent_names.push(name);
        }

        // 结束会话：发 ZFIN，等远端回 ZFIN，再发 "OO"
        reader
            .send_bytes(encode_hex_header(ZFIN, [0, 0, 0, 0]))
            .await?;
        let _ = reader.read_header(Duration::from_secs(5)).await;
        let _ = reader.send_bytes(b"OO".to_vec()).await;

        emit_progress(
            app,
            task_id,
            total_transferred,
            total_bytes,
            window_bytes,
            window_started.elapsed(),
            "completed",
        );
        Ok(sent_names)
    }
    .await;

    match result {
        Ok(names) => Ok(format!("已通过 Zmodem 上传 {}", names.join(", "))),
        Err(err) => {
            let _ = reader.channel.data_bytes(ABORT_SEQ.to_vec()).await;
            let cancelled = matches!(err, ZError::Cancelled);
            Err((cancelled, err.to_string()))
        }
    }
}

/// 执行完整的 Zmodem 下载（远端 `sz` -> 本地目录）
pub async fn run_download(
    channel: &mut ShellChannel,
    cancel_rx: &mut tokio_mpsc::Receiver<ZmodemCancelSignal>,
    initial_bytes: Vec<u8>,
    target_dir: String,
    task_id: &str,
    app: &AppHandle,
) -> Result<String, (bool, String)> {
    let dir = PathBuf::from(&target_dir);
    if !dir.is_dir() {
        let _ = channel.data_bytes(ABORT_SEQ.to_vec()).await;
        return Err((false, format!("保存目录不存在: {}", target_dir)));
    }

    let mut reader = ChannelReader::new(channel, cancel_rx, initial_bytes);

    let result: Result<Vec<String>, ZError> = async {
        // 发送 ZRINIT 宣告支持全双工 + CRC32
        let zrinit = encode_hex_header(ZRINIT, [0, 0, 0, CANFDX | CANOVIO | CANFC32]);
        reader.send_bytes(zrinit.clone()).await?;

        let mut received_files: Vec<String> = Vec::new();
        let mut window_started = Instant::now();
        let mut window_bytes: u64 = 0;

        loop {
            let hdr = reader.read_header(ZMODEM_IO_TIMEOUT).await?;
            match hdr.frame_type {
                ZRQINIT => {
                    reader.send_bytes(zrinit.clone()).await?;
                }
                ZSINIT => {
                    let _ = reader.read_subpacket(hdr.is_crc32, ZMODEM_IO_TIMEOUT).await?;
                    reader
                        .send_bytes(encode_hex_header(ZACK, [0, 0, 0, 0]))
                        .await?;
                }
                ZFILE => {
                    let (meta_bytes, _) = reader
                        .read_subpacket(hdr.is_crc32, ZMODEM_IO_TIMEOUT)
                        .await?;
                    let (file_name, expected_size) =
                        parse_zfile_payload(&meta_bytes).map_err(ZError::Protocol)?;
                    let save_path = resolve_non_conflicting_path(&dir, &file_name);
                    let mut out_file =
                        File::create(&save_path).map_err(|e| ZError::Io(e.to_string()))?;

                    let mut offset: u64 = 0;
                    reader
                        .send_bytes(encode_hex_header(ZRPOS, [0, 0, 0, 0]))
                        .await?;

                    // 接收 ZDATA -> ZEOF
                    loop {
                        let dhdr = reader.read_header(ZMODEM_IO_TIMEOUT).await?;
                        match dhdr.frame_type {
                            ZDATA => {
                                loop {
                                    let (chunk, frame_end) = reader
                                        .read_subpacket(dhdr.is_crc32, ZMODEM_IO_TIMEOUT)
                                        .await?;
                                    out_file
                                        .write_all(&chunk)
                                        .map_err(|e| ZError::Io(e.to_string()))?;
                                    offset += chunk.len() as u64;
                                    window_bytes = window_bytes.saturating_add(chunk.len() as u64);

                                    if window_started.elapsed() >= PROGRESS_INTERVAL {
                                        emit_progress(
                                            app,
                                            task_id,
                                            offset,
                                            expected_size.max(offset),
                                            window_bytes,
                                            window_started.elapsed(),
                                            "running",
                                        );
                                        window_started = Instant::now();
                                        window_bytes = 0;
                                    }

                                    match frame_end {
                                        ZCRCG => continue,
                                        ZCRCQ => {
                                            reader
                                                .send_bytes(encode_hex_header(
                                                    ZACK,
                                                    (offset as u32).to_le_bytes(),
                                                ))
                                                .await?;
                                            continue;
                                        }
                                        ZCRCW => {
                                            reader
                                                .send_bytes(encode_hex_header(
                                                    ZACK,
                                                    (offset as u32).to_le_bytes(),
                                                ))
                                                .await?;
                                            break;
                                        }
                                        ZCRCE | _ => break,
                                    }
                                }
                            }
                            ZEOF => {
                                out_file.flush().map_err(|e| ZError::Io(e.to_string()))?;
                                drop(out_file);
                                emit_progress(
                                    app,
                                    task_id,
                                    offset,
                                    expected_size.max(offset),
                                    window_bytes,
                                    window_started.elapsed(),
                                    "completed",
                                );
                                window_started = Instant::now();
                                window_bytes = 0;
                                received_files.push(
                                    save_path
                                        .file_name()
                                        .map(|n| n.to_string_lossy().to_string())
                                        .unwrap_or(file_name),
                                );
                                // 准备接收下一个文件（若无则对端发 ZFIN）
                                reader.send_bytes(zrinit.clone()).await?;
                                break;
                            }
                            ZABORT | ZCAN | ZFERR => return Err(ZError::RemoteAbort),
                            _ => {}
                        }
                    }
                }
                ZFIN => {
                    reader
                        .send_bytes(encode_hex_header(ZFIN, [0, 0, 0, 0]))
                        .await?;
                    break;
                }
                ZABORT | ZCAN | ZFERR => return Err(ZError::RemoteAbort),
                _ => {}
            }
        }

        Ok(received_files)
    }
    .await;

    match result {
        Ok(names) => Ok(format!(
            "已通过 Zmodem 下载 {} 到 {}",
            if names.is_empty() {
                "文件".to_string()
            } else {
                names.join(", ")
            },
            target_dir
        )),
        Err(err) => {
            let _ = reader.channel.data_bytes(ABORT_SEQ.to_vec()).await;
            let cancelled = matches!(err, ZError::Cancelled);
            Err((cancelled, err.to_string()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc16_and_crc32_known_vectors() {
        assert_eq!(crc16(b"123456789"), 0x31C3);
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn detector_handles_split_chunks_for_rz_and_sz() {
        let mut det = ZmodemDetector::new();
        assert!(det.scan(b"normal output **").is_none());
        let hit = det.scan(b"\x18B0100000023be50\r\n").expect("should detect rz");
        assert_eq!(hit.direction, ZmodemDirection::Upload);
        assert!(hit.zmodem_bytes.starts_with(b"**\x18B01"));

        det.reset();
        let hit2 = det
            .scan(b"hello **\x18B00000000000000\r\n")
            .expect("should detect sz");
        assert_eq!(hit2.direction, ZmodemDirection::Download);
        assert_eq!(hit2.prefix, b"hello ");
    }

    #[test]
    fn parse_zfile_payload_blocks_path_traversal() {
        let (name, size) = parse_zfile_payload(b"../../etc/passwd\01234 0 100644").unwrap();
        assert_eq!(name, "passwd");
        assert_eq!(size, 1234);

        let (name2, size2) = parse_zfile_payload(b"report.tar.gz\04096").unwrap();
        assert_eq!(name2, "report.tar.gz");
        assert_eq!(size2, 4096);
    }

    #[test]
    fn hex_header_encodes_expected_prefix() {
        let hdr = encode_hex_header(ZRQINIT, [0, 0, 0, 0]);
        assert!(hdr.starts_with(b"**\x18B0000000000"));
    }
}
