//! A process's output, numbered so a reader can resume where it stopped.

use std::collections::VecDeque;

/// The most output the runtime keeps for one process. Older output drops
/// first, and a reader that missed it gets a [`Output::Dropped`] marker.
pub const OUTPUT_CAP: usize = 1 << 20;

/// The largest single chunk. Reads return whole chunks, so this bounds how
/// far a read can pass its byte cap.
pub const MAX_CHUNK: usize = 64 << 10;

/// One numbered piece of output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputChunk {
    /// Starts at 1 and grows by one per chunk, across both streams.
    pub seq: u64,
    pub output: Output,
}

/// What a chunk holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Output {
    Stdout(Vec<u8>),
    Stderr(Vec<u8>),
    /// Output past the 1 MiB cap dropped before this reader saw it.
    /// `bytes` counts everything dropped so far; the marker's `seq` is the
    /// last dropped chunk's.
    Dropped {
        bytes: u64,
    },
}

impl Output {
    fn len(&self) -> usize {
        match self {
            Output::Stdout(bytes) | Output::Stderr(bytes) => bytes.len(),
            Output::Dropped { .. } => 0,
        }
    }
}

/// Which stream a byte came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stream {
    Stdout,
    Stderr,
}

#[derive(Debug)]
pub(crate) struct OutputLog {
    chunks: VecDeque<OutputChunk>,
    retained: usize,
    cap: usize,
    last_seq: u64,
    /// The last dropped chunk's seq and the bytes dropped so far.
    dropped: Option<(u64, u64)>,
}

impl OutputLog {
    pub(crate) fn new(cap: usize) -> Self {
        Self {
            chunks: VecDeque::new(),
            retained: 0,
            cap,
            last_seq: 0,
            dropped: None,
        }
    }

    pub(crate) fn push(&mut self, stream: Stream, bytes: &[u8]) {
        for piece in bytes.chunks(MAX_CHUNK) {
            self.last_seq += 1;
            let output = match stream {
                Stream::Stdout => Output::Stdout(piece.to_vec()),
                Stream::Stderr => Output::Stderr(piece.to_vec()),
            };
            self.retained += piece.len();
            self.chunks.push_back(OutputChunk {
                seq: self.last_seq,
                output,
            });
        }
        while self.retained > self.cap {
            let Some(evicted) = self.chunks.pop_front() else {
                break;
            };
            let len = evicted.output.len();
            self.retained -= len;
            let total = self.dropped.map_or(0, |(_, bytes)| bytes) + len as u64;
            self.dropped = Some((evicted.seq, total));
        }
    }

    /// The seq of the newest chunk, or 0 before any output.
    pub(crate) fn last_seq(&self) -> u64 {
        self.last_seq
    }

    /// The chunks after `after_seq`, whole, until adding the next would
    /// pass `max_bytes`; always at least one when any is left. A reader
    /// behind the oldest kept chunk gets a drop marker first.
    pub(crate) fn read(&self, after_seq: u64, max_bytes: usize) -> Vec<OutputChunk> {
        let mut out = Vec::new();
        if let Some((seq, bytes)) = self.dropped
            && after_seq < seq
        {
            out.push(OutputChunk {
                seq,
                output: Output::Dropped { bytes },
            });
        }
        let start = self.chunks.partition_point(|chunk| chunk.seq <= after_seq);
        let mut total = 0;
        let mut data = 0;
        for chunk in self.chunks.range(start..) {
            let len = chunk.output.len();
            if data > 0 && total + len > max_bytes {
                break;
            }
            total += len;
            data += 1;
            out.push(chunk.clone());
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn big_writes_split_into_chunks() {
        let mut log = OutputLog::new(OUTPUT_CAP);
        log.push(Stream::Stdout, &vec![b'x'; MAX_CHUNK * 2 + 1]);
        assert_eq!(log.last_seq(), 3);
        let sizes: Vec<usize> = log
            .read(0, usize::MAX)
            .iter()
            .map(|c| c.output.len())
            .collect();
        assert_eq!(sizes, [MAX_CHUNK, MAX_CHUNK, 1]);
    }
}
