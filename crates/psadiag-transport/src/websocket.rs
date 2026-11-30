use crate::error::{Result, TransportError};
use crate::traits::{AdapterInfo, EcuTarget, Transport, TransportKind};
use psadiag_proto::hexutil::bytes_to_hex;
use std::net::TcpStream;
use std::time::Duration;
use tungstenite::{connect, stream::MaybeTlsStream, Message, WebSocket};

pub struct WebSocketTransport {
    url: String,
    timeout_ms: u64,
    socket: Option<WebSocket<MaybeTlsStream<TcpStream>>>,
    configured: bool,
}

impl WebSocketTransport {
    pub fn new(url: String, timeout_ms: u64) -> Self {
        let normalized_url = if url.starts_with("ws://") || url.starts_with("wss://") {
            url
        } else {
            format!("ws://{url}/ws")
        };
        Self {
            url: normalized_url,
            timeout_ms,
            socket: None,
            configured: false,
        }
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    fn set_timeouts(stream: &mut TcpStream, timeout_ms: u64) -> Result<()> {
        let dur = Duration::from_millis(timeout_ms);
        stream
            .set_read_timeout(Some(dur))
            .map_err(|e| TransportError::Io(e.to_string()))?;
        stream
            .set_write_timeout(Some(dur))
            .map_err(|e| TransportError::Io(e.to_string()))?;
        Ok(())
    }
}

impl Transport for WebSocketTransport {
    fn open(&mut self) -> Result<()> {
        let (mut ws_stream, _) =
            connect(&self.url).map_err(|e| TransportError::WebSocket(e.to_string()))?;

        if let MaybeTlsStream::Plain(tcp_stream) = ws_stream.get_mut() {
            Self::set_timeouts(tcp_stream, self.timeout_ms)?;
        }

        self.socket = Some(ws_stream);
        Ok(())
    }

    fn close(&mut self) -> Result<()> {
        if let Some(mut socket) = self.socket.take() {
            let _ = socket.close(None);
        }
        self.configured = false;
        Ok(())
    }

    fn is_open(&self) -> bool {
        self.socket.is_some()
    }

    fn uses_select_line(&self) -> bool {
        true
    }

    fn configure(&mut self, target: &EcuTarget) -> Result<()> {
        let socket = self.socket.as_mut().ok_or(TransportError::NotOpen)?;
        let cmd = format!(">{}:{}", target.tx_id, target.rx_id);
        socket
            .send(Message::Text(cmd.into()))
            .map_err(|e| TransportError::WebSocket(e.to_string()))?;

        let msg = socket
            .read()
            .map_err(|e| TransportError::WebSocket(e.to_string()))?;
        match msg {
            Message::Text(text) if text.trim().starts_with("OK") => {
                self.configured = true;
                Ok(())
            }
            Message::Text(text) => Err(TransportError::InvalidConfig(format!(
                "WebSocket bridge rejected the configuration: {text}"
            ))),
            _ => Err(TransportError::Protocol(
                "Unexpected response to the WebSocket configuration".into(),
            )),
        }
    }

    fn send_receive(&mut self, cmd_hex: &str, timeout_ms: u64) -> Result<String> {
        let socket = self.socket.as_mut().ok_or(TransportError::NotOpen)?;

        socket
            .send(Message::Text(cmd_hex.into()))
            .map_err(|e| TransportError::WebSocket(e.to_string()))?;

        let original_timeout = self.timeout_ms;
        if timeout_ms != original_timeout {
            if let MaybeTlsStream::Plain(tcp_stream) = socket.get_mut() {
                Self::set_timeouts(tcp_stream, timeout_ms)?;
            }
        }

        let response = loop {
            let msg = socket.read().map_err(|e| {
                if timeout_ms != original_timeout {
                    if let MaybeTlsStream::Plain(tcp_stream) = socket.get_mut() {
                        let _ = Self::set_timeouts(tcp_stream, original_timeout);
                    }
                }
                match e {
                    tungstenite::Error::Io(ref io_err)
                        if io_err.kind() == std::io::ErrorKind::WouldBlock
                            || io_err.kind() == std::io::ErrorKind::TimedOut =>
                    {
                        TransportError::Timeout
                    }
                    _ => TransportError::WebSocket(e.to_string()),
                }
            })?;

            match msg {
                Message::Text(text) => {
                    break text.trim_matches(&['\r', '\n', ' '][..]).to_string();
                }
                Message::Binary(binary) => {
                    break bytes_to_hex(&binary).to_uppercase();
                }
                Message::Ping(_) | Message::Pong(_) | Message::Close(_) | Message::Frame(_) => {
                    continue;
                }
            }
        };

        if timeout_ms != original_timeout {
            if let MaybeTlsStream::Plain(tcp_stream) = socket.get_mut() {
                let _ = Self::set_timeouts(tcp_stream, original_timeout);
            }
        }

        Ok(response)
    }

    fn adapter_info(&self) -> AdapterInfo {
        AdapterInfo {
            name: format!("WebSocket Transport ({})", self.url),
            kind: TransportKind::WebSocket,
            connected: self.socket.is_some(),
            configured: self.configured,
            firmware: None,
            api_version: None,
            features: vec!["ISO-TP".to_string(), "UDS".to_string()],
        }
    }

    fn default_timeout(&self) -> u64 {
        self.timeout_ms
    }
}
