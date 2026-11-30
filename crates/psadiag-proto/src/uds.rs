use crate::crc::crc16_x25;
use crate::error::ProtoError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionType {
    Default = 0x01,
    Programming = 0x02,
    Extended = 0x03,
    Safety = 0x04,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UdsService {
    DiagnosticSessionControl = 0x10,
    ECUReset = 0x11,
    SecurityAccess = 0x27,
    CommunicationControl = 0x28,
    TesterPresent = 0x3E,
    AccessTimingParameter = 0x83,
    SecuredDataTransmission = 0x84,
    ControlDTCSetting = 0x85,
    ResponseOnEvent = 0x86,
    LinkControl = 0x87,
    ReadDataByIdentifier = 0x22,
    ReadMemoryByAddress = 0x23,
    ReadScalingDataByIdentifier = 0x24,
    ReadDataByPeriodicIdentifier = 0x2A,
    DynamicallyDefineDataIdentifier = 0x2C,
    WriteDataByIdentifier = 0x2E,
    WriteMemoryByAddress = 0x3D,
    ClearDiagnosticInformation = 0x14,
    ReadDTCInformation = 0x19,
    InputOutputControlByIdentifier = 0x2F,
    RoutineControl = 0x31,
    RequestDownload = 0x34,
    RequestUpload = 0x35,
    TransferData = 0x36,
    RequestTransferExit = 0x37,
    RequestFileTransfer = 0x38,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KwpService {
    StartDiagnosticSession = 0x10,
    ECUReset = 0x11,
    ReadFreezeFrameData = 0x12,
    ReadDTCs = 0x13,
    ClearDiagnosticInformation = 0x14,
    ReadStatusOfDTCs = 0x17,
    ReadDTCsByStatus = 0x18,
    ReadDTCInformation = 0x19,
    ReadDataByLocalIdentifier = 0x21,
    ReadDataByCommonIdentifier = 0x22,
    ReadMemoryByAddress = 0x23,
    ReadScalingDataByIdentifier = 0x24,
    StopRepeatedDataTransmission = 0x25,
    SetDataRates = 0x26,
    SecurityAccess = 0x27,
    DisableNormalCommunication = 0x28,
    ReadDataByPeriodicIdentifier = 0x2A,
    DynamicallyDefineLocalIdentifier = 0x2C,
    WriteDataByLocalIdentifier = 0x3B,
    WriteDataByCommonIdentifier = 0x3C,
    WriteMemoryByAddress = 0x3D,
    TesterPresent = 0x3E,
    ControlDTCSetting = 0x85,
    ResponseOnEvent = 0x86,
    LinkControl = 0x87,
}

pub fn build_uds_request(service: UdsService, data: &[u8]) -> Vec<u8> {
    let mut req = Vec::with_capacity(1 + data.len());
    req.push(service as u8);
    req.extend_from_slice(data);
    req
}

pub fn build_kwp_request(service: KwpService, data: &[u8]) -> Vec<u8> {
    let mut req = Vec::with_capacity(1 + data.len());
    req.push(service as u8);
    req.extend_from_slice(data);
    req
}

pub fn build_read_data_by_identifier(dids: &[u16]) -> Vec<u8> {
    let mut req = vec![UdsService::ReadDataByIdentifier as u8];
    for did in dids {
        req.extend_from_slice(&did.to_be_bytes());
    }
    req
}

pub fn build_read_memory_by_address(address: u32, size: u16, address_format: u8, size_format: u8) -> Vec<u8> {
    let mut req = vec![UdsService::ReadMemoryByAddress as u8, (address_format << 4) | size_format];
    req.extend_from_slice(&address.to_be_bytes()[1..]);
    req.extend_from_slice(&size.to_be_bytes());
    req
}

pub fn build_write_data_by_identifier(did: u16, data: &[u8]) -> Vec<u8> {
    let mut req = vec![UdsService::WriteDataByIdentifier as u8];
    req.extend_from_slice(&did.to_be_bytes());
    req.extend_from_slice(data);
    req
}

pub fn build_security_access_request_seed(level: u8) -> Vec<u8> {
    vec![UdsService::SecurityAccess as u8, level]
}

pub fn build_security_access_send_key(level: u8, key: &[u8]) -> Vec<u8> {
    let mut req = vec![UdsService::SecurityAccess as u8, level];
    req.extend_from_slice(key);
    req
}

pub fn build_tester_present(suppress_response: bool) -> Vec<u8> {
    vec![UdsService::TesterPresent as u8, if suppress_response { 0x00 } else { 0x01 }]
}

pub fn build_diagnostic_session_control(session: SessionType) -> Vec<u8> {
    vec![UdsService::DiagnosticSessionControl as u8, session as u8]
}

pub fn build_ecu_reset(reset_type: u8) -> Vec<u8> {
    vec![UdsService::ECUReset as u8, reset_type]
}

pub fn build_communication_control(control_type: u8, comm_type: u8) -> Vec<u8> {
    vec![UdsService::CommunicationControl as u8, control_type, comm_type]
}

pub fn build_read_dtc_information(report_type: u8, data: &[u8]) -> Vec<u8> {
    let mut req = vec![UdsService::ReadDTCInformation as u8, report_type];
    req.extend_from_slice(data);
    req
}

pub fn build_request_download(parameter: &[u8]) -> Vec<u8> {
    let mut req = vec![UdsService::RequestDownload as u8];
    req.extend_from_slice(parameter);
    req
}

pub fn build_transfer_data(block_seq: u8, data: &[u8]) -> Vec<u8> {
    let mut req = vec![UdsService::TransferData as u8, block_seq];
    req.extend_from_slice(data);
    req
}

pub fn build_request_transfer_exit() -> Vec<u8> {
    vec![UdsService::RequestTransferExit as u8]
}

pub fn build_zone_read_request(zone: u8, offset: u16, length: u16) -> Vec<u8> {
    let mut req = vec![UdsService::ReadDataByIdentifier as u8];
    req.extend_from_slice(&0x34A0u16.to_be_bytes());
    req.push(zone);
    req.extend_from_slice(&offset.to_be_bytes());
    req.extend_from_slice(&length.to_be_bytes());
    let mut with_crc = req.clone();
    let crc = crc16_x25(&req);
    with_crc.extend_from_slice(&crc);
    with_crc
}

pub fn build_zone_write_request(zone: u8, offset: u16, data: &[u8]) -> Vec<u8> {
    let mut req = vec![UdsService::WriteDataByIdentifier as u8];
    req.extend_from_slice(&0x34A0u16.to_be_bytes());
    req.push(zone);
    req.extend_from_slice(&offset.to_be_bytes());
    req.extend_from_slice(data);
    let mut with_crc = req.clone();
    let crc = crc16_x25(&req);
    with_crc.extend_from_slice(&crc);
    with_crc
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResponseCode {
    Positive,
    Negative(u8, Nrc),
    Pending,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Nrc {
    pub code: u8,
}

impl Nrc {
    pub fn description(&self) -> &'static str {
        match self.code {
            0x11 => "Service Not Supported",
            0x12 => "Sub-Function Not Supported",
            0x13 => "Incorrect Message Length Or Invalid Format",
            0x14 => "Answer Too Long",
            0x21 => "Busy - Repeat Request",
            0x22 => "Conditions Not Correct",
            0x24 => "Request Sequence Error",
            0x25 => "No Response From The ECU",
            0x26 => "Failure To Execute Request",
            0x31 => "Request Out Of Range",
            0x33 => "Security Access Denied",
            0x35 => "Invalid Key",
            0x36 => "Number Of Attempts Exceeded",
            0x37 => "Required Time Delay Not Expired",
            0x70 => "Upload/Download Not Accepted",
            0x71 => "Transfer Data Suspended",
            0x72 => "General Programming Failure",
            0x73 => "Wrong Block Sequence Counter",
            0x78 => "Request Correctly Received (Response Pending)",
            0x7E => "Sub-Function Not Supported In Active Session",
            0x7F => "Service Not Supported In Active Session",
            _ => "Unknown NRC",
        }
    }

    pub fn code(&self) -> u8 {
        self.code
    }
}

pub fn parse_response(response: &[u8]) -> Result<(ResponseCode, &[u8]), ProtoError> {
    if response.is_empty() {
        return Err(ProtoError::Uds("empty response".into()));
    }

    let first = response[0];
    if first == 0x7F {
        if response.len() < 3 {
            return Err(ProtoError::Uds("negative response too short".into()));
        }
        let service = response[1];
        let nrc_code = response[2];
        let nrc = Nrc { code: nrc_code };
        if nrc_code == 0x78 {
            return Ok((ResponseCode::Pending, &response[3..]));
        }
        return Ok((ResponseCode::Negative(service, nrc), &response[3..]));
    }

    if first == 0x3E && response.len() >= 3 && response[1] == 0x7F && response[2] == 0x03 {
        return Ok((ResponseCode::Negative(0x3E, Nrc { code: 0x03 }), &response[3..]));
    }

    Ok((ResponseCode::Positive, response))
}

pub fn strip_negative_response(response: &[u8]) -> &[u8] {
    if response.len() >= 3 && response[0] == 0x7F {
        &response[3..]
    } else if response.len() >= 4 && response[0] == 0x3E && response[1] == 0x7F && response[2] == 0x03 {
        &response[3..]
    } else {
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_read_data_by_identifier() {
        let req = build_read_data_by_identifier(&[0xF190, 0xF191]);
        assert_eq!(req[0], 0x22);
        assert_eq!(&req[1..3], &[0xF1, 0x90]);
        assert_eq!(&req[3..5], &[0xF1, 0x91]);
    }

    #[test]
    fn test_build_zone_read() {
        let req = build_zone_read_request(0x01, 0x0000, 0x0010);
        assert_eq!(req[0], 0x22);
        assert_eq!(&req[1..3], &[0x34, 0xA0]);
        assert_eq!(req[3], 0x01);
        assert_eq!(&req[4..6], &[0x00, 0x00]);
        assert_eq!(&req[6..8], &[0x00, 0x10]);
        assert_eq!(req.len(), 10);
    }

    #[test]
    fn test_parse_positive_response() {
        let resp = vec![0x62, 0xF1, 0x90, 0x12, 0x34];
        let (code, data) = parse_response(&resp).unwrap();
        assert_eq!(code, ResponseCode::Positive);
        assert_eq!(data, &resp[..]);
    }

    #[test]
    fn test_parse_negative_response() {
        let resp = vec![0x7F, 0x22, 0x31];
        let (code, _) = parse_response(&resp).unwrap();
        assert!(matches!(code, ResponseCode::Negative(0x22, nrc) if nrc.code == 0x31));
    }

    #[test]
    fn test_parse_pending_response() {
        let resp = vec![0x7F, 0x27, 0x78];
        let (code, _) = parse_response(&resp).unwrap();
        assert_eq!(code, ResponseCode::Pending);
    }

    #[test]
    fn test_parse_3e_03_stripping() {
        let resp = vec![0x3E, 0x7F, 0x03];
        let (code, _) = parse_response(&resp).unwrap();
        assert!(matches!(code, ResponseCode::Negative(0x3E, nrc) if nrc.code == 0x03));
    }

    #[test]
    fn test_nrc_descriptions() {
        assert_eq!(Nrc { code: 0x11 }.description(), "Service Not Supported");
        assert_eq!(Nrc { code: 0x78 }.description(), "Request Correctly Received (Response Pending)");
        assert_eq!(Nrc { code: 0xFF }.description(), "Unknown NRC");
    }

    #[test]
    fn test_security_access() {
        let req = build_security_access_request_seed(0x01);
        assert_eq!(req, vec![0x27, 0x01]);

        let req = build_security_access_send_key(0x02, &[0x12, 0x34, 0x56, 0x78]);
        assert_eq!(req, vec![0x27, 0x02, 0x12, 0x34, 0x56, 0x78]);
    }
}