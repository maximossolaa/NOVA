//! Experimental transport: the bytes of [`p2p`](crate::p2p) on a real socket.
//!
//! Everything up to here was a function of bytes already in hand. This module is
//! the first place where the input arrives over time, from a machine this node
//! does not own, and can stop arriving at any moment.
//!
//! The design rule that follows from that, and the reason this module is small:
//!
//! > The socket carries bytes. It never decides anything.
//!
//! So this file contains no validation, no relay policy and no chain rule. It
//! contains the two things a socket is actually responsible for, and which are
//! surprisingly easy to get wrong:
//!
//! - **A frame may arrive in pieces.** TCP is a stream, not a message queue. A
//!   reader that assumes one `read` returns one frame works perfectly on a quiet
//!   localhost and fails on the first slow link, which is the worst possible
//!   time to find out.
//! - **A frame may declare more than it delivers.** The declared length is a
//!   stranger's claim. It is checked against the limit *before* anything is
//!   reserved for it, and the buffer grows only with bytes that actually arrived.
//!
//! Both of those live in [`FrameReader`], which takes bytes and returns frames,
//! and knows nothing about NOVA.
//!
//! What this module deliberately does **not** do:
//!
//! - It does not encrypt. A frame on the wire is readable by anyone on the path.
//!   Whether that matters is a decision about what NOVA puts in a block, and it
//!   has not been made.
//! - It does not authenticate the peer beyond the network id in its first
//!   message. A peer that lies about which network it is on is caught; a peer
//!   that lies about who it is, is not — and cannot be, until the protocol says
//!   what identity a peer has.
//! - It does not discover peers, and it does not choose a chain.
//!
//! This is not a finalized NOVA protocol specification.

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

use crate::p2p::MAX_FRAME_BYTES;

/// How long a connect attempt may take.
///
/// Without this, a `connect` to a peer whose host silently drops packets hangs
/// for the operating system's own timeout — minutes, not seconds — and a node
/// that tries several peers at startup appears frozen for reasons the user cannot
/// see.
pub const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// How long a read may block before the caller gets control back.
///
/// A read timeout is not a failure: it is how a caller gets to check whether it
/// should still be running. [`FrameReader::poll`] reports it as "nothing yet",
/// which is the honest answer.
pub const DEFAULT_READ_TIMEOUT: Duration = Duration::from_secs(30);

/// Errors from the transport layer.
#[derive(Debug)]
pub enum TransportError {
    /// The peer could not be reached.
    Connect {
        /// The address tried.
        address: String,
        /// Why it failed.
        reason: String,
    },
    /// The socket failed while reading or writing.
    Io {
        /// What was being attempted.
        operation: &'static str,
        /// Why it failed.
        reason: String,
    },
    /// A peer declared a frame larger than this node accepts.
    ///
    /// Refused on the declaration, before the body is read or reserved.
    FrameTooLarge {
        /// What the peer claimed.
        declared: usize,
        /// What this node accepts.
        limit: usize,
    },
    /// The peer closed the connection partway through a frame.
    ///
    /// Kept apart from a clean close: a peer that finishes a frame and leaves is
    /// normal, and a peer that leaves in the middle of one is not.
    TruncatedFrame {
        /// How many body bytes were expected.
        expected: usize,
        /// How many arrived before the connection closed.
        received: usize,
    },
}

impl std::fmt::Display for TransportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Connect { address, reason } => {
                write!(f, "could not connect to {address}: {reason}")
            }
            Self::Io { operation, reason } => write!(f, "{operation} failed: {reason}"),
            Self::FrameTooLarge { declared, limit } => write!(
                f,
                "peer declared a frame of {declared} bytes, limit is {limit}"
            ),
            Self::TruncatedFrame { expected, received } => write!(
                f,
                "connection closed mid-frame: expected {expected} body bytes, got {received}"
            ),
        }
    }
}

impl std::error::Error for TransportError {}

/// What one call to [`FrameReader::poll`] produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Poll {
    /// A complete frame, length prefix included.
    Frame(Vec<u8>),
    /// Nothing complete yet: the caller should poll again later.
    Incomplete,
    /// The peer closed the connection cleanly, with no partial frame pending.
    Closed,
}

/// Turns a byte stream into the frames [`p2p`](crate::p2p) expects.
///
/// Owns the buffer, so that a frame split across many reads is assembled in one
/// place instead of in every caller. It knows nothing about NOVA's messages: the
/// bytes it returns are exactly what `PeerConnection::receive` takes.
pub struct FrameReader {
    buffer: Vec<u8>,
    limit: usize,
}

impl FrameReader {
    /// A reader that accepts frames up to `limit` body bytes.
    pub fn new(limit: usize) -> Self {
        Self {
            buffer: Vec::new(),
            limit,
        }
    }

    /// A reader using this node's peer limit.
    pub fn with_default_limit() -> Self {
        Self::new(MAX_FRAME_BYTES)
    }

    /// How many bytes are held waiting for the rest of their frame.
    pub fn buffered(&self) -> usize {
        self.buffer.len()
    }

    /// Reads from `stream` once and returns whatever complete frames that yielded.
    ///
    /// Returns at most one frame per call, and never reads past what the buffer
    /// needs: a peer cannot make this node hold more than one frame plus one
    /// read's worth of bytes.
    pub fn poll<R: Read>(&mut self, stream: &mut R) -> Result<Poll, TransportError> {
        // A complete frame may already be buffered from an earlier read.
        if let Some(poll) = self.take_frame()? {
            return Ok(poll);
        }

        // Grow by what actually arrives, never by what was declared. A peer that
        // announces a gigabyte and sends ten bytes costs ten bytes.
        let mut chunk = [0u8; 8192];

        let read = match stream.read(&mut chunk) {
            Ok(read) => read,
            Err(error)
                if error.kind() == std::io::ErrorKind::WouldBlock
                    || error.kind() == std::io::ErrorKind::TimedOut =>
            {
                return Ok(Poll::Incomplete);
            }
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {
                return Ok(Poll::Incomplete);
            }
            Err(error) => {
                return Err(TransportError::Io {
                    operation: "read",
                    reason: error.to_string(),
                });
            }
        };

        if read == 0 {
            // A close is only clean if a frame boundary is exactly where the
            // stream ended. Checking "is the buffer empty" is not the same
            // question: a frame whose prefix is complete but whose body is short
            // leaves the buffer non-empty *and* incomplete, and a prefix cut
            // before four bytes leaves it non-empty with nothing declared at all.
            //
            // Nothing buffered at all: the stream ended between frames, which is
            // the ordinary way a peer says goodbye.
            if self.buffer.is_empty() {
                return Ok(Poll::Closed);
            }

            let Some(declared) = self.declared_body() else {
                return Err(TransportError::TruncatedFrame {
                    expected: 4,
                    received: self.buffer.len(),
                });
            };

            if self.buffer.len() < 4 + declared {
                return Err(TransportError::TruncatedFrame {
                    expected: declared,
                    received: self.buffer.len() - 4,
                });
            }

            return match self.take_frame()? {
                Some(Poll::Frame(frame)) => Ok(Poll::Frame(frame)),
                // A complete frame is buffered and `take_frame` above would have
                // returned it; reaching here means the buffer is empty.
                _ => Ok(Poll::Closed),
            };
        }

        self.buffer.extend_from_slice(&chunk[..read]);

        Ok(self.take_frame()?.unwrap_or(Poll::Incomplete))
    }

    /// The body length the buffered prefix declares, once four bytes are known.
    fn declared_body(&self) -> Option<usize> {
        if self.buffer.len() < 4 {
            return None;
        }

        Some(u32::from_be_bytes([
            self.buffer[0],
            self.buffer[1],
            self.buffer[2],
            self.buffer[3],
        ]) as usize)
    }

    /// Removes one complete frame from the buffer, if there is one.
    fn take_frame(&mut self) -> Result<Option<Poll>, TransportError> {
        let Some(declared) = self.declared_body() else {
            return Ok(None);
        };

        if declared > self.limit {
            return Err(TransportError::FrameTooLarge {
                declared,
                limit: self.limit,
            });
        }

        let total = 4 + declared;

        if self.buffer.len() < total {
            return Ok(None);
        }

        let frame: Vec<u8> = self.buffer.drain(..total).collect();

        Ok(Some(Poll::Frame(frame)))
    }
}

/// A connected peer, and the bytes it has sent that are not yet a frame.
///
/// This is the whole of what a socket gives a node: a stream in, a stream out,
/// and a way to stop. It does not know what a block is.
pub struct Connection {
    stream: TcpStream,
    reader: FrameReader,
    peer: String,
}

impl Connection {
    /// Connects to a peer and waits for its first message.
    pub fn connect<A: ToSocketAddrs>(
        address: A,
        connect_timeout: Duration,
        read_timeout: Duration,
    ) -> Result<Self, TransportError> {
        let peer = format_address(&address);

        let mut last_error = String::from("no address resolved");

        // A name may resolve to several addresses; the first that answers is the
        // peer. Trying only the first would make a peer with one dead IPv6 record
        // unreachable over IPv4 as well.
        for socket_address in
            address
                .to_socket_addrs()
                .map_err(|error| TransportError::Connect {
                    address: peer.clone(),
                    reason: error.to_string(),
                })?
        {
            match TcpStream::connect_timeout(&socket_address, connect_timeout) {
                Ok(stream) => {
                    let _ = stream.set_read_timeout(Some(read_timeout));
                    let _ = stream.set_write_timeout(Some(read_timeout));

                    return Ok(Self {
                        stream,
                        reader: FrameReader::with_default_limit(),
                        peer: socket_address.to_string(),
                    });
                }
                Err(error) => last_error = error.to_string(),
            }
        }

        Err(TransportError::Connect {
            address: peer,
            reason: last_error,
        })
    }

    /// Wraps a socket the caller already accepted or opened.
    pub fn from_stream(stream: TcpStream, read_timeout: Duration) -> Result<Self, TransportError> {
        let peer = stream
            .peer_addr()
            .map(|address| address.to_string())
            .unwrap_or_else(|_| "unknown".to_string());

        stream
            .set_read_timeout(Some(read_timeout))
            .map_err(|error| TransportError::Io {
                operation: "set read timeout",
                reason: error.to_string(),
            })?;

        Ok(Self {
            stream,
            reader: FrameReader::with_default_limit(),
            peer,
        })
    }

    /// Who is on the other end, for logs and for the peer list.
    pub fn peer(&self) -> &str {
        &self.peer
    }

    /// Sends one frame, already encoded.
    ///
    /// `write_all` and then `flush`, because a socket that accepted the bytes into
    /// its own buffer has not sent them: a caller that assumes otherwise reports
    /// success for a message the peer may never see.
    pub fn send(&mut self, frame: &[u8]) -> Result<(), TransportError> {
        self.stream
            .write_all(frame)
            .and_then(|()| self.stream.flush())
            .map_err(|error| TransportError::Io {
                operation: "write",
                reason: error.to_string(),
            })
    }

    /// Reads whatever the peer has sent, and returns the next complete frame.
    pub fn receive(&mut self) -> Result<Poll, TransportError> {
        self.reader.poll(&mut self.stream)
    }

    /// How many bytes are held waiting for the rest of their frame.
    ///
    /// Exposed because a connection that always reports `Incomplete` while its
    /// buffer grows is the signature of a peer that sends slowly on purpose, and
    /// the caller needs to be able to see it.
    pub fn buffered(&self) -> usize {
        self.reader.buffered()
    }
}

/// Renders an address for an error message, without requiring it to be resolvable.
fn format_address<A: ToSocketAddrs>(address: &A) -> String {
    match address.to_socket_addrs() {
        Ok(mut addresses) => addresses
            .next()
            .map(|address| address.to_string())
            .unwrap_or_else(|| "unknown".to_string()),
        Err(_) => "unresolvable address".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use std::net::TcpListener;

    fn frame(body: &[u8]) -> Vec<u8> {
        let mut out = (body.len() as u32).to_be_bytes().to_vec();
        out.extend_from_slice(body);
        out
    }

    #[test]
    fn a_frame_in_one_read_is_returned() {
        let bytes = frame(b"hello");
        let mut stream = Cursor::new(bytes.clone());
        let mut reader = FrameReader::new(1024);

        assert_eq!(reader.poll(&mut stream).unwrap(), Poll::Frame(bytes));
    }

    #[test]
    fn a_frame_split_across_reads_is_assembled() {
        // The case that works on localhost and fails on a slow link.
        let bytes = frame(b"hello world");
        let mut reader = FrameReader::new(1024);
        let mut polls = Vec::new();

        for byte in bytes {
            let mut stream = Cursor::new(vec![byte]);
            polls.push(reader.poll(&mut stream).unwrap());
        }

        assert_eq!(
            polls.last().unwrap(),
            &Poll::Frame(frame(b"hello world")),
            "the frame must be delivered once its last byte arrives"
        );
        assert_eq!(reader.buffered(), 0);
    }

    #[test]
    fn two_frames_in_one_read_are_returned_one_at_a_time() {
        let mut bytes = frame(b"first");
        bytes.extend(frame(b"second"));

        let mut stream = Cursor::new(bytes);
        let mut reader = FrameReader::new(1024);

        assert_eq!(
            reader.poll(&mut stream).unwrap(),
            Poll::Frame(frame(b"first"))
        );
        // The second is already buffered: no further read is needed for it.
        assert_eq!(
            reader.poll(&mut stream).unwrap(),
            Poll::Frame(frame(b"second"))
        );
    }

    #[test]
    fn a_frame_larger_than_the_limit_is_refused_on_the_declaration() {
        let mut bytes = (5000u32).to_be_bytes().to_vec();
        bytes.extend_from_slice(&[0u8; 10]);

        let mut stream = Cursor::new(bytes);
        let mut reader = FrameReader::new(1024);

        assert!(matches!(
            reader.poll(&mut stream),
            Err(TransportError::FrameTooLarge {
                declared: 5000,
                limit: 1024
            })
        ));
    }

    #[test]
    fn a_large_declaration_does_not_reserve_memory() {
        // A peer that announces 3 MiB and sends 4 bytes costs 4 bytes.
        let mut bytes = (3u32 * 1024 * 1024).to_be_bytes().to_vec();
        bytes.extend_from_slice(b"abcd");

        let mut stream = Cursor::new(bytes);
        let mut reader = FrameReader::with_default_limit();

        assert_eq!(reader.poll(&mut stream).unwrap(), Poll::Incomplete);
        assert_eq!(reader.buffered(), 8);
    }

    #[test]
    fn a_clean_close_after_a_frame_is_reported_as_closed() {
        let mut stream = Cursor::new(frame(b"only"));
        let mut reader = FrameReader::new(1024);

        assert!(matches!(reader.poll(&mut stream).unwrap(), Poll::Frame(_)));
        assert_eq!(reader.poll(&mut stream).unwrap(), Poll::Closed);
    }

    #[test]
    fn a_close_mid_frame_is_not_reported_as_a_clean_close() {
        // A prefix declaring 10 body bytes, but only 2 of them present.
        let mut cut = (10u32).to_be_bytes().to_vec();
        cut.extend_from_slice(b"ab");
        let mut stream = Cursor::new(cut);
        let mut reader = FrameReader::new(1024);

        // The first call reads the 6 bytes and reports nothing complete, which
        // is right: the frame is not complete. The close is only knowable on the
        // call that reads zero.
        assert_eq!(reader.poll(&mut stream).unwrap(), Poll::Incomplete);

        let polled = reader.poll(&mut stream);

        assert!(
            matches!(polled, Err(TransportError::TruncatedFrame { .. })),
            "got {polled:?}"
        );
    }

    #[test]
    fn an_empty_body_is_a_valid_frame() {
        let bytes = frame(b"");
        let mut stream = Cursor::new(bytes.clone());
        let mut reader = FrameReader::new(1024);

        assert_eq!(reader.poll(&mut stream).unwrap(), Poll::Frame(bytes));
    }

    #[test]
    fn a_partial_prefix_waits_without_deciding() {
        let mut stream = Cursor::new(vec![0u8, 0u8]);
        let mut reader = FrameReader::new(1024);

        assert_eq!(reader.poll(&mut stream).unwrap(), Poll::Incomplete);
        assert_eq!(reader.buffered(), 2);
    }

    #[test]
    fn a_real_socket_carries_a_frame_whole() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();

        let handle = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            socket.write_all(&frame(b"over tcp")).unwrap();
        });

        let mut connection =
            Connection::connect(address, DEFAULT_CONNECT_TIMEOUT, DEFAULT_READ_TIMEOUT).unwrap();

        let poll = loop {
            match connection.receive().unwrap() {
                Poll::Incomplete => continue,
                other => break other,
            }
        };

        assert_eq!(poll, Poll::Frame(frame(b"over tcp")));

        handle.join().unwrap();
    }

    #[test]
    fn a_real_socket_carries_a_frame_sent_in_two_pieces() {
        // The same test as above, but the writer flushes a byte at a time. This
        // is what a slow link does, and the transport must not care.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();

        let handle = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let bytes = frame(b"split over tcp");

            for byte in bytes {
                socket.write_all(&[byte]).unwrap();
                socket.flush().unwrap();
                std::thread::sleep(Duration::from_millis(2));
            }
        });

        let mut connection =
            Connection::connect(address, DEFAULT_CONNECT_TIMEOUT, DEFAULT_READ_TIMEOUT).unwrap();

        let poll = loop {
            match connection.receive().unwrap() {
                Poll::Incomplete => continue,
                other => break other,
            }
        };

        assert_eq!(poll, Poll::Frame(frame(b"split over tcp")));

        handle.join().unwrap();
    }

    #[test]
    fn connecting_to_a_closed_port_fails_instead_of_hanging() {
        // Bind and drop, so the port is almost certainly free.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        drop(listener);

        let result = Connection::connect(
            address,
            Duration::from_millis(500),
            Duration::from_millis(500),
        );

        assert!(matches!(result, Err(TransportError::Connect { .. })));
    }

    #[test]
    fn a_write_reaches_the_other_end() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();

        let handle = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut buffer = Vec::new();
            socket.read_to_end(&mut buffer).unwrap();
            buffer
        });

        let mut connection =
            Connection::connect(address, DEFAULT_CONNECT_TIMEOUT, DEFAULT_READ_TIMEOUT).unwrap();
        let sent = frame(b"to the peer");
        connection.send(&sent).unwrap();
        drop(connection);

        assert_eq!(handle.join().unwrap(), sent);
    }
}
