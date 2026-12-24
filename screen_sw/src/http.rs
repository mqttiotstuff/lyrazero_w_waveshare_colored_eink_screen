//! HTTP server that receives a picture and shows it on the panel.
//!
//! `POST /image` takes the picture as the request body and answers once the panel
//! has been refreshed. `GET /` tells whether the panel can take a picture.

use crate::epd7in3f::pack_rgb;
use image::{ImageReader, Limits};
use std::io::{self, Cursor, Read};
use std::sync::{Arc, Mutex, TryLockError};
use std::thread;
use std::time::{Duration, Instant};
use tiny_http::{Header, Method, Request, Response, Server};

/// Waveshare asks for at least 180 s between two refreshes.
const REST: Duration = Duration::from_secs(180);
const MAX_BODY: usize = 16 * 1024 * 1024;
const MAX_SIDE: u32 = 8192;
const MAX_DECODED: u64 = 128 * 1024 * 1024;

type Show = dyn Fn(&[u8]) -> io::Result<()> + Send + Sync;

/// The panel, and when its last refresh ended. The lock is held during a refresh.
struct Panel {
    last_refresh: Mutex<Option<Instant>>,
    show: Box<Show>,
}

#[derive(Debug, PartialEq, Eq)]
struct Reply {
    status: u16,
    text: String,
    retry_after: Option<u64>,
}

impl Reply {
    fn new(status: u16, text: impl Into<String>) -> Self {
        Self {
            status,
            text: text.into(),
            retry_after: None,
        }
    }

    fn resting(seconds: u64) -> Self {
        Self {
            retry_after: Some(seconds),
            ..Self::new(
                429,
                format!("The panel must rest between refreshes. Try again in {seconds} s."),
            )
        }
    }
}

pub fn serve(
    address: &str,
    show: impl Fn(&[u8]) -> io::Result<()> + Send + Sync + 'static,
) -> Result<(), Box<dyn std::error::Error>> {
    let server =
        Server::http(address).map_err(|err| format!("cannot listen on {address}: {err}"))?;
    println!("listening on {address}");
    let panel = Arc::new(Panel {
        last_refresh: Mutex::new(None),
        show: Box::new(show),
    });
    for request in server.incoming_requests() {
        let panel = panel.clone();
        // A refresh takes about 35 s, so other requests need their own thread.
        thread::spawn(move || answer(request, &panel));
    }
    Ok(())
}

fn answer(mut request: Request, panel: &Panel) {
    let method = request.method().clone();
    let path = request.url().split('?').next().unwrap_or("").to_string();
    let reply = match (&method, path.as_str()) {
        (Method::Post, "/image") => match read_body(request.as_reader(), MAX_BODY) {
            Ok(body) => panel.receive(&body),
            Err(reply) => reply,
        },
        (Method::Get, "/") => panel.state(),
        (_, "/image") => Reply::new(405, "Send the picture with POST."),
        _ => Reply::new(404, "Send a picture with POST /image."),
    };
    println!("{method} {path}: {} {}", reply.status, reply.text);

    let mut response =
        Response::from_string(format!("{}\n", reply.text)).with_status_code(reply.status);
    if let Some(seconds) = reply.retry_after {
        if let Ok(header) = Header::from_bytes("Retry-After", seconds.to_string()) {
            response.add_header(header);
        }
    }
    if let Err(err) = request.respond(response) {
        eprintln!("client left before the answer: {err}");
    }
}

fn read_body(reader: &mut dyn Read, limit: usize) -> Result<Vec<u8>, Reply> {
    let mut body = Vec::new();
    reader
        .take(limit as u64 + 1)
        .read_to_end(&mut body)
        .map_err(|err| Reply::new(400, format!("The picture did not arrive complete: {err}")))?;
    if body.len() > limit {
        return Err(Reply::new(
            413,
            format!("The picture is larger than {} MB.", limit / 1024 / 1024),
        ));
    }
    Ok(body)
}

fn decode(body: &[u8]) -> Result<Vec<u8>, String> {
    let mut reader = ImageReader::new(Cursor::new(body))
        .with_guessed_format()
        .map_err(|err| err.to_string())?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(MAX_DECODED);
    reader.limits(limits);
    let rgb = crate::fit_panel(reader.decode().map_err(|err| err.to_string())?);
    pack_rgb(rgb.as_raw(), rgb.width(), rgb.height()).map_err(|err| err.to_string())
}

fn rest_left(last_refresh: Option<Instant>) -> Option<u64> {
    let left = REST.checked_sub(last_refresh?.elapsed())?;
    Some(left.as_secs() + 1)
}

impl Panel {
    fn receive(&self, body: &[u8]) -> Reply {
        let packed = match decode(body) {
            Ok(packed) => packed,
            Err(err) => return Reply::new(400, format!("This is not a readable picture: {err}")),
        };
        let mut last_refresh = match self.last_refresh.try_lock() {
            Ok(guard) => guard,
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
            Err(TryLockError::WouldBlock) => {
                return Reply::new(409, "The panel is already refreshing.")
            }
        };
        if let Some(seconds) = rest_left(*last_refresh) {
            return Reply::resting(seconds);
        }
        match (self.show)(&packed) {
            Ok(()) => {
                *last_refresh = Some(Instant::now());
                Reply::new(200, "The picture is on the panel.")
            }
            Err(err) => Reply::new(500, format!("The panel failed: {err}")),
        }
    }

    fn state(&self) -> Reply {
        let last_refresh = match self.last_refresh.try_lock() {
            Ok(guard) => *guard,
            Err(TryLockError::Poisoned(poisoned)) => *poisoned.into_inner(),
            Err(TryLockError::WouldBlock) => return Reply::new(200, "refreshing"),
        };
        match rest_left(last_refresh) {
            Some(seconds) => Reply::new(200, format!("resting, ready in {seconds} s")),
            None => Reply::new(200, "ready"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::epd7in3f::{BUFFER_LEN, HEIGHT, WIDTH};
    use std::sync::mpsc;

    fn panel(show: impl Fn(&[u8]) -> io::Result<()> + Send + Sync + 'static) -> Panel {
        Panel {
            last_refresh: Mutex::new(None),
            show: Box::new(show),
        }
    }

    fn red_ppm() -> Vec<u8> {
        let mut ppm = format!("P6\n{WIDTH} {HEIGHT}\n255\n").into_bytes();
        ppm.extend([255u8, 0, 0].repeat((WIDTH * HEIGHT) as usize));
        ppm
    }

    #[test]
    fn shows_a_ppm_then_asks_for_rest() {
        let (sent, shown) = mpsc::channel();
        let panel = panel(move |packed| {
            sent.send(packed.to_vec()).unwrap();
            Ok(())
        });
        assert_eq!(panel.state().text, "ready");
        assert_eq!(panel.receive(&red_ppm()).status, 200);
        assert_eq!(shown.try_recv().unwrap(), vec![0x44; BUFFER_LEN]);

        let second = panel.receive(&red_ppm());
        assert_eq!(second.status, 429);
        assert!(second.retry_after.is_some_and(|s| (1..=181).contains(&s)));
        assert!(shown.try_recv().is_err(), "refreshed without rest");
    }

    #[test]
    fn refuses_what_is_not_a_picture() {
        let panel = panel(|_| panic!("must not reach the panel"));
        assert_eq!(panel.receive(b"hello").status, 400);
        assert_eq!(panel.receive(b"").status, 400);
        let cut = &red_ppm()[..1000];
        assert_eq!(panel.receive(cut).status, 400);
    }

    #[test]
    fn refuses_a_second_picture_during_a_refresh() {
        let panel = panel(|_| Ok(()));
        let _refreshing = panel.last_refresh.lock().unwrap();
        assert_eq!(panel.receive(&red_ppm()).status, 409);
        assert_eq!(panel.state().text, "refreshing");
    }

    #[test]
    fn a_failed_refresh_can_be_retried() {
        let panel = panel(|_| Err(io::Error::other("BUSY stayed low")));
        assert_eq!(panel.receive(&red_ppm()).status, 500);
        assert_eq!(panel.receive(&red_ppm()).status, 500);
    }

    #[test]
    fn body_size_is_limited() {
        assert_eq!(read_body(&mut &[0u8; 10][..], 10).unwrap().len(), 10);
        assert_eq!(read_body(&mut &[0u8; 11][..], 10).unwrap_err().status, 413);
    }
}
