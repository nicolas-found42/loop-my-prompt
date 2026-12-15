use super::{INTERRUPTED, INVALID, provider::Api};
use serde_json::Value;

const TRUNCATED: &str = "The model ran out of room. Shorten the prompt or choose another model.";
const STOPPED: &str = "The provider stopped generating. Try again or choose another model.";

// Some compatible endpoints embed a reasoning block in content. Wait for
// the closing tag even if a chunk splits the tag itself.
fn visible(mut text: &str) -> &str {
    loop {
        let trimmed = text.trim_start();
        if "<think>".starts_with(trimmed) {
            return "";
        }
        if !trimmed.starts_with("<think>") {
            return text;
        }
        let Some((_, rest)) = trimmed.split_once("</think>") else {
            return "";
        };
        text = rest.trim_start();
    }
}

pub struct Stream {
    api: Api,
    pending: Vec<u8>,
    output: String,
}

impl Stream {
    pub fn new(api: Api) -> Self {
        Self {
            api,
            pending: Vec::new(),
            output: String::new(),
        }
    }

    pub fn text(&self) -> &str {
        if self.api == Api::Chat {
            visible(&self.output)
        } else {
            &self.output
        }
    }

    pub fn push(&mut self, bytes: &[u8]) -> super::Result<bool> {
        self.pending.extend_from_slice(bytes);
        let mut start = 0;
        for (i, byte) in self.pending.iter().enumerate() {
            if *byte == b'\n' {
                if frame(self.api, &self.pending[start..i], &mut self.output)? {
                    if self.text().trim().is_empty() {
                        return Err("No rewrite returned. Try another model.");
                    }
                    return Ok(true);
                }
                start = i + 1;
            }
        }
        self.pending.drain(..start);
        Ok(false)
    }

    pub fn finish(&mut self) -> super::Result<String> {
        if self.push(b"\n")? {
            Ok(self.text().to_owned())
        } else {
            Err(INTERRUPTED)
        }
    }
}

fn frame(api: Api, bytes: &[u8], output: &mut String) -> super::Result<bool> {
    let mut line = std::str::from_utf8(bytes).map_err(|_| INVALID)?.trim();
    if line.is_empty() {
        return Ok(false);
    }
    if api != Api::Ollama {
        let Some(data) = line.strip_prefix("data:") else {
            return Ok(false);
        };
        line = data.trim();
        if line == "[DONE]" {
            return Ok(true);
        }
        if line.is_empty() {
            return Ok(false);
        }
    }
    let v: Value = serde_json::from_str(line).map_err(|_| INVALID)?;
    if !v["error"].is_null() || v["type"] == "error" {
        return Err(STOPPED);
    }
    let mut append = |text: &Value| {
        if let Some(s) = text.as_str() {
            output.push_str(s);
        }
    };
    match api {
        Api::Ollama => {
            append(&v["message"]["content"]);
            if v["done_reason"] == "length" {
                return Err(TRUNCATED);
            }
            Ok(v["done"] == true)
        }
        Api::Chat => {
            let choice = &v["choices"][0];
            let content = &choice["delta"]["content"];
            if let Some(parts) = content.as_array() {
                for part in parts {
                    if part["type"] == "text" {
                        append(&part["text"]);
                    }
                }
            } else {
                append(content);
            }
            match choice["finish_reason"].as_str() {
                None | Some("") => Ok(false),
                Some("stop") => Ok(true),
                Some("length" | "model_length") => Err(TRUNCATED),
                _ => Err(STOPPED),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fragmented_sse_only_reveals_public_text() {
        let data = concat!(
            ": ping\r\n\r\n",
            "data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"private\",\"content\":\"<thi\"}}]}\r\n\r\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"nk>private</think>café\"}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"content\":[{\"type\":\"thinking\",\"text\":\"private\"},{\"type\":\"text\",\"text\":\"!\"}]}}]}\n\n",
            "data: [DONE]"
        );
        let mut stream = Stream::new(Api::Chat);
        for byte in data.bytes() {
            assert!(!stream.push(&[byte]).unwrap());
            assert!("café!".starts_with(stream.text()));
        }
        assert_eq!(stream.finish().unwrap(), "café!");
    }

    #[test]
    fn incomplete_error_and_truncated_streams_fail_closed() {
        for event in [
            r#"{"choices":[{"delta":{"content":"partial"}}]}"#,
            r#"{"choices":[{"delta":{"content":"partial"},"finish_reason":"length"}]}"#,
            r#"{"error":{"message":"secret"}}"#,
            "[DONE]",
        ] {
            let mut stream = Stream::new(Api::Chat);
            stream.push(format!("data: {event}").as_bytes()).unwrap();
            assert!(!stream.finish().unwrap_err().contains("secret"));
        }
    }
}
