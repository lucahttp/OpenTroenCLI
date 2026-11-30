use crate::error::ProtoError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameType {
    Single,
    First,
    Consecutive,
    FlowControl,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlowControl {
    pub fs: u8,
    pub bs: u8,
    pub stmin: u8,
}

impl FlowControl {
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < 3 || (bytes[0] & 0xF0) != 0x30 {
            return None;
        }
        Some(FlowControl {
            fs: bytes[0] & 0x0F,
            bs: bytes[1],
            stmin: bytes[2],
        })
    }

    pub fn to_bytes(&self) -> [u8; 3] {
        [0x30 | self.fs, self.bs, self.stmin]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IsoTpError {
    InvalidFrame,
    BufferOverflow,
    UnexpectedFrameType,
    InvalidSequenceNumber,
    FlowControlTimeout,
    InvalidFlowControl,
    TransmissionTimeout,
}

impl std::fmt::Display for IsoTpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self)
    }
}

impl std::error::Error for IsoTpError {}

pub const MAX_PAYLOAD: usize = 4095;
pub const SINGLE_FRAME_MAX: usize = 7;

pub fn encode_single_frame(data: &[u8]) -> Result<Vec<u8>, ProtoError> {
    if data.len() > SINGLE_FRAME_MAX {
        return Err(ProtoError::IsoTp("single frame data too long".into()));
    }
    let mut frame = Vec::with_capacity(data.len() + 1);
    frame.push((data.len() as u8) & 0x0F);
    frame.extend_from_slice(data);
    while frame.len() < 8 {
        frame.push(0x00);
    }
    Ok(frame)
}

pub fn encode_first_frame(data: &[u8]) -> Result<Vec<u8>, ProtoError> {
    if data.len() <= SINGLE_FRAME_MAX || data.len() > MAX_PAYLOAD {
        return Err(ProtoError::IsoTp("invalid first frame data length".into()));
    }
    let len = data.len();
    let mut frame = Vec::with_capacity(8);
    frame.push(0x10 | ((len >> 8) & 0x0F) as u8);
    frame.push((len & 0xFF) as u8);
    frame.extend_from_slice(&data[..6]);
    while frame.len() < 8 {
        frame.push(0x00);
    }
    Ok(frame)
}

pub fn encode_consecutive_frame(data: &[u8], seq: u8) -> Result<Vec<u8>, ProtoError> {
    if data.len() > 7 {
        return Err(ProtoError::IsoTp("consecutive frame data too long".into()));
    }
    let mut frame = Vec::with_capacity(8);
    frame.push(0x20 | (seq & 0x0F));
    frame.extend_from_slice(data);
    while frame.len() < 8 {
        frame.push(0x00);
    }
    Ok(frame)
}

pub fn encode_flow_control(fc: FlowControl) -> [u8; 8] {
    let mut frame = [0x00; 8];
    frame[0] = 0x30 | fc.fs;
    frame[1] = fc.bs;
    frame[2] = fc.stmin;
    frame
}

pub fn decode_frame(frame: &[u8]) -> Result<(FrameType, &[u8]), ProtoError> {
    if frame.is_empty() {
        return Err(ProtoError::IsoTp("empty frame".into()));
    }
    let pci = frame[0];
    let frame_type = (pci >> 4) & 0x0F;
    match frame_type {
        0x0 => {
            let len = (pci & 0x0F) as usize;
            if frame.len() < 1 + len {
                return Err(ProtoError::IsoTp("single frame truncated".into()));
            }
            Ok((FrameType::Single, &frame[1..1 + len]))
        }
        0x1 => {
            if frame.len() < 2 {
                return Err(ProtoError::IsoTp("first frame too short".into()));
            }
            let _len = ((pci as usize & 0x0F) << 8) | (frame[1] as usize);
            Ok((FrameType::First, &frame[2..]))
        }
        0x2 => Ok((FrameType::Consecutive, &frame[1..])),
        0x3 => Ok((FrameType::FlowControl, &frame[1..])),
        _ => Err(ProtoError::IsoTp("unknown frame type".into())),
    }
}

#[derive(Debug, Clone)]
pub struct Reassembler {
    buffer: Vec<u8>,
    expected_len: usize,
    next_seq: u8,
    state: ReassemblerState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ReassemblerState {
    Idle,
    ReceivingConsecutive,
    Complete,
    Error,
}

impl Reassembler {
    pub fn new() -> Self {
        Self {
            buffer: Vec::new(),
            expected_len: 0,
            next_seq: 0,
            state: ReassemblerState::Idle,
        }
    }

    pub fn feed(&mut self, frame: &[u8]) -> Result<Option<Vec<u8>>, ProtoError> {
        let (frame_type, data) = decode_frame(frame)?;

        match (self.state.clone(), frame_type) {
            (ReassemblerState::Idle, FrameType::Single) => {
                self.state = ReassemblerState::Complete;
                Ok(Some(data.to_vec()))
            }
            (ReassemblerState::Idle, FrameType::First) => {
                if data.len() > 6 {
                    return Err(ProtoError::IsoTp("first frame payload too large".into()));
                }
                self.expected_len = ((frame[0] & 0x0F) as usize) << 8 | frame[1] as usize;
                self.buffer.extend_from_slice(&data[..std::cmp::min(data.len(), 6)]);
                self.next_seq = 1;
                self.state = ReassemblerState::ReceivingConsecutive;
                Ok(None)
            }
            (ReassemblerState::ReceivingConsecutive, FrameType::Consecutive) => {
                let seq = frame[0] & 0x0F;
                if seq != self.next_seq {
                    self.state = ReassemblerState::Error;
                    return Err(ProtoError::IsoTp(format!("invalid sequence number: expected {}, got {}", self.next_seq, seq)));
                }
                let remaining = self.expected_len - self.buffer.len();
                let to_take = std::cmp::min(data.len(), remaining);
                self.buffer.extend_from_slice(&data[..to_take]);
                self.next_seq = self.next_seq.wrapping_add(1);
                if self.buffer.len() >= self.expected_len {
                    self.state = ReassemblerState::Complete;
                    Ok(Some(self.buffer.clone()))
                } else {
                    Ok(None)
                }
            }
            _ => {
                self.state = ReassemblerState::Error;
                Err(ProtoError::IsoTp(format!("unexpected frame type {:?} in state {:?}", frame_type, self.state)))
            }
        }
    }

    pub fn take_result(&mut self) -> Option<Vec<u8>> {
        if self.state == ReassemblerState::Complete {
            self.state = ReassemblerState::Idle;
            Some(std::mem::take(&mut self.buffer))
        } else {
            None
        }
    }

    pub fn is_complete(&self) -> bool {
        self.state == ReassemblerState::Complete
    }

    pub fn reset(&mut self) {
        self.buffer.clear();
        self.expected_len = 0;
        self.next_seq = 0;
        self.state = ReassemblerState::Idle;
    }
}

impl Default for Reassembler {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_single_frame_encode_decode() {
        let data = vec![0x10, 0x20, 0x30];
        let encoded = encode_single_frame(&data).unwrap();
        assert_eq!(encoded.len(), 8);
        assert_eq!(encoded[0], 0x03);
        assert_eq!(&encoded[1..4], &data[..]);
        assert_eq!(&encoded[4..], &[0x00, 0x00, 0x00, 0x00]);

        let (ft, payload) = decode_frame(&encoded).unwrap();
        assert_eq!(ft, FrameType::Single);
        assert_eq!(payload, &data[..]);
    }

    #[test]
    fn test_first_frame_encode_decode() {
        let data = vec![0x10; 20];
        let encoded = encode_first_frame(&data).unwrap();
        assert_eq!(encoded.len(), 8);
        assert_eq!(encoded[0], 0x10 | (20 >> 8) as u8);
        assert_eq!(encoded[1], 20 as u8);
        assert_eq!(&encoded[2..8], &data[..6]);

        let (ft, _) = decode_frame(&encoded).unwrap();
        assert_eq!(ft, FrameType::First);
    }

    #[test]
    fn test_reassembler_single() {
        let mut reassembler = Reassembler::new();
        let frame = encode_single_frame(&[0x10, 0x20, 0x30]).unwrap();
        let result = reassembler.feed(&frame).unwrap();
        assert!(result.is_some());
        assert_eq!(result.unwrap(), vec![0x10, 0x20, 0x30]);
    }

    #[test]
    fn test_reassembler_multi() {
        let mut reassembler = Reassembler::new();
        let data = vec![0xAA; 20];
        let first = encode_first_frame(&data).unwrap();
        reassembler.feed(&first).unwrap();
        let cf1 = encode_consecutive_frame(&data[6..13], 1).unwrap();
        reassembler.feed(&cf1).unwrap();
        let cf2 = encode_consecutive_frame(&data[13..20], 2).unwrap();
        let result = reassembler.feed(&cf2).unwrap();
        assert!(result.is_some());
        assert_eq!(result.unwrap(), data);
    }

    #[test]
    fn test_flow_control() {
        let fc = FlowControl { fs: 0, bs: 0, stmin: 0 };
        let encoded = fc.to_bytes();
        assert_eq!(encoded[0], 0x30);
        let decoded = FlowControl::from_bytes(&encoded).unwrap();
        assert_eq!(decoded.fs, 0);
    }

    #[test]
    fn test_padding() {
        let data = vec![0x01];
        let encoded = encode_single_frame(&data).unwrap();
        assert_eq!(encoded.len(), 8);
        for i in 2..8 {
            assert_eq!(encoded[i], 0x00);
        }
    }
}