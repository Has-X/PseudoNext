//! Shared Content-Length framing for LSP and DAP on standard input and output.
use serde_json::Value;
use std::io::{self, BufRead, Read, Write};

pub(crate) fn receive(input: &mut impl BufRead) -> io::Result<Option<Value>> {
    const MAX_HEADER: u64 = 4096;
    let mut header = input.by_ref().take(MAX_HEADER);
    let mut length = None;
    loop {
        let mut line = String::new();
        if header.read_line(&mut line)? == 0 {
            return match header.limit() {
                MAX_HEADER => Ok(None),
                0 => Err(io::ErrorKind::InvalidData.into()),
                _ => Err(io::ErrorKind::UnexpectedEof.into()),
            };
        }
        if line.trim().is_empty() {
            break;
        }
        if let Some((key, value)) = line.split_once(':')
            && key.eq_ignore_ascii_case("Content-Length")
        {
            if length.is_some() {
                return Err(io::ErrorKind::InvalidData.into());
            }
            length = Some(
                value
                    .trim()
                    .parse::<usize>()
                    .map_err(|_| io::ErrorKind::InvalidData)?,
            );
        }
    }
    let size = length
        .filter(|n| *n > 0 && *n <= 16 * 1024 * 1024)
        .ok_or(io::ErrorKind::InvalidData)?;
    let mut buf = vec![0; size];
    input.read_exact(&mut buf)?;
    Ok(Some(serde_json::from_slice(&buf)?))
}
pub(crate) fn send(output: &mut impl Write, msg: Value) -> io::Result<()> {
    let body = msg.to_string();
    write!(output, "Content-Length: {}\r\n\r\n{}", body.len(), body)?;
    output.flush()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn back_to_back_frames_use_byte_lengths() {
        let mut bytes = vec![];
        let message = json!({"value": "árvíz"});
        send(&mut bytes, message.clone()).unwrap();
        send(&mut bytes, json!(42)).unwrap();
        let mut input = bytes.as_slice();
        assert_eq!(receive(&mut input).unwrap(), Some(message));
        assert_eq!(receive(&mut input).unwrap(), Some(json!(42)));
        assert_eq!(receive(&mut input).unwrap(), None);
    }

    #[test]
    fn incomplete_or_ambiguous_frames_are_rejected() {
        for frame in [
            "Content-Length: 2\r\n",
            "Content-Length: 5\r\n\r\n{}",
            "Content-Length: 2\r\ncontent-length: 2\r\n\r\n{}",
            "Content-Length: 16777217\r\n\r\n",
            &"x".repeat(4097),
        ] {
            assert!(receive(&mut frame.as_bytes()).is_err());
        }
    }
}
