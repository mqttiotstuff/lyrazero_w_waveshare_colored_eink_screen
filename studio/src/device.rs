//! Sends the prepared picture to the HTTP server of `screen_sw`.

use std::time::Duration;

/// The device answers after the refresh: 35 s normally, over two minutes at worst.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(180);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

/// Check the address typed by the user. `http://` may be left out.
pub fn endpoint(text: &str) -> Result<String, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("Set the device URL first, in the Device group.".to_string());
    }
    match text.split_once("://") {
        None => Ok(format!("http://{text}")),
        Some(("http", _)) => Ok(text.to_string()),
        Some((scheme, _)) => Err(format!(
            "The device URL must start with http://, not {scheme}://."
        )),
    }
}

/// Post the picture and wait for the answer of the device.
pub fn send_ppm(url: &str, ppm: &[u8]) -> Result<String, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_connect(Some(CONNECT_TIMEOUT))
        .timeout_global(Some(ANSWER_TIMEOUT))
        // The device explains a refusal in the body.
        .http_status_as_error(false)
        // The device is on the local network.
        .proxy(None)
        .build()
        .into();
    let mut response = agent
        .post(url)
        .header("Content-Type", "image/x-portable-pixmap")
        .send(ppm)
        .map_err(|err| format!("Could not send to {url}: {err}"))?;
    let status = response.status();
    let text = response.body_mut().read_to_string().unwrap_or_default();
    let text = text.trim();
    if status.is_success() {
        Ok(text.to_string())
    } else {
        Err(format!("The device refused the picture ({status}). {text}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;

    /// Answer one request, and return its body.
    fn device(status: &'static str, text: &'static str) -> (String, thread::JoinHandle<Vec<u8>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/image", listener.local_addr().unwrap());
        let served = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut got = Vec::new();
            let mut chunk = [0u8; 4096];
            loop {
                let n = stream.read(&mut chunk).unwrap();
                got.extend_from_slice(&chunk[..n]);
                if n == 0 || got.ends_with(b"END") {
                    break;
                }
            }
            let answer = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
                text.len()
            );
            stream.write_all(answer.as_bytes()).unwrap();
            got
        });
        (url, served)
    }

    #[test]
    fn posts_the_picture() {
        let (url, served) = device("200 OK", "The picture is on the panel.\n");
        assert_eq!(
            send_ppm(&url, b"P6 END").unwrap(),
            "The picture is on the panel."
        );
        let got = String::from_utf8(served.join().unwrap()).unwrap();
        assert!(got.starts_with("POST /image HTTP/1.1\r\n"), "{got}");
        assert!(got.ends_with("\r\n\r\nP6 END"), "{got}");
    }

    #[test]
    fn a_refusal_keeps_the_explanation() {
        let (url, served) = device("429 Too Many Requests", "Try again in 90 s.");
        let err = send_ppm(&url, b"P6 END").unwrap_err();
        assert!(err.contains("Try again in 90 s."), "{err}");
        served.join().unwrap();
    }

    #[test]
    fn checks_the_address() {
        assert!(endpoint("  ").is_err());
        assert!(endpoint("https://panel/image").is_err());
        assert_eq!(
            endpoint(" 192.168.0.50:8080/image ").unwrap(),
            "http://192.168.0.50:8080/image"
        );
        assert_eq!(
            endpoint("http://panel/image").unwrap(),
            "http://panel/image"
        );
    }
}
