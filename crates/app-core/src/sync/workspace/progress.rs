//! Real-time progress tracking for a folder's sync bursts: stable file and
//! byte totals across multi-turn uploads and downloads, a recent-window
//! transfer rate, and rate-limited updates to the Settings screen.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant};

use sync_protocol::types::Id;

use crate::folder_sync::{SyncProgress, SyncProgressPhase};

/// Callback that receives live progress snapshots while a round runs.
pub type ProgressSink = Arc<dyn Fn(Option<SyncProgress>) + Send + Sync>;

/// Minimum gap between progress updates within the same phase.
const EMIT_EVERY: Duration = Duration::from_millis(120);
/// Rolling window over which network throughput is measured.
const RATE_WINDOW: Duration = Duration::from_secs(3);
/// Minimum transfer duration before reporting a byte rate.
const RATE_MIN_ELAPSED: Duration = Duration::from_millis(150);

/// Measures recent network transfer throughput over a rolling window.
#[derive(Default)]
struct RateMeter {
    window: VecDeque<(Instant, u64)>,
    window_start: Option<Instant>,
    window_bytes: u64,
}

impl RateMeter {
    fn reset(&mut self) {
        self.window.clear();
        self.window_start = None;
        self.window_bytes = 0;
    }

    fn start_at(&mut self, now: Instant) {
        if self.window_start.is_none() {
            self.window_start = Some(now);
        }
    }

    fn record_at(&mut self, now: Instant, bytes: u64) {
        if bytes == 0 {
            return;
        }
        self.window_start.get_or_insert(now);
        self.window.push_back((now, bytes));
        self.window_bytes = self.window_bytes.saturating_add(bytes);
        self.prune_at(now);
    }

    fn prune_at(&mut self, now: Instant) {
        while let Some(&(at, bytes)) = self.window.front() {
            if now.duration_since(at) > RATE_WINDOW {
                self.window.pop_front();
                self.window_bytes = self.window_bytes.saturating_sub(bytes);
                self.window_start = Some(at);
            } else {
                break;
            }
        }
    }

    fn bytes_per_sec_at(&self, now: Instant) -> Option<u64> {
        let start = self.window_start?;
        if self.window_bytes == 0 {
            return None;
        }
        let elapsed = now.duration_since(start);
        if elapsed < RATE_MIN_ELAPSED {
            return None;
        }
        let ms = elapsed.as_millis().max(1);
        let bps = ((u128::from(self.window_bytes) * 1_000) / ms) as u64;
        (bps > 0).then_some(bps)
    }
}

/// Tracks active upload, download, and catch-up progress across rounds
/// until sync returns to idle.
#[derive(Default)]
pub(super) struct ProgressTracker {
    sink: Option<ProgressSink>,
    current: Option<SyncProgress>,
    last_emit: Option<Instant>,
    rate: RateMeter,
    upload_done_files: usize,
    upload_done_bytes: u64,
    upload_blob_offsets: HashMap<Id, u64>,
    download_done_files: usize,
    download_done_bytes: u64,
    download_total_files: usize,
    download_total_bytes: u64,
    download_blob_offsets: HashMap<Id, u64>,
}

impl ProgressTracker {
    pub(super) fn set_sink(&mut self, sink: Option<ProgressSink>) {
        self.sink = sink;
    }

    pub(super) fn snapshot(&self) -> Option<SyncProgress> {
        self.current.clone()
    }

    /// Clears the current sync burst once sync finishes or pauses.
    pub(super) fn reset(&mut self) {
        let had = self.current.is_some();
        self.current = None;
        self.last_emit = None;
        self.rate.reset();
        self.upload_done_files = 0;
        self.upload_done_bytes = 0;
        self.upload_blob_offsets.clear();
        self.download_done_files = 0;
        self.download_done_bytes = 0;
        self.download_total_files = 0;
        self.download_total_bytes = 0;
        self.download_blob_offsets.clear();
        if had {
            self.emit_now(Instant::now());
        }
    }

    /// Marks the start of a catch-up check, unless an upload or download
    /// burst is already in progress.
    pub(super) fn begin_checking(&mut self) {
        if self.current.is_some() {
            return;
        }
        self.current = Some(SyncProgress {
            phase: SyncProgressPhase::Checking,
            done_files: 0,
            total_files: 0,
            done_bytes: 0,
            total_bytes: 0,
            bytes_per_sec: None,
        });
        self.emit_now(Instant::now());
    }

    /// How many bytes of `blob` remain to upload in this burst.
    pub(super) fn remaining_upload_blob_bytes(&self, blob: Id, ciphertext_length: u64) -> u64 {
        let sent = self.upload_blob_offsets.get(&blob).copied().unwrap_or(0);
        ciphertext_length.saturating_sub(sent)
    }

    /// Synchronizes upload totals with the current outbox state.
    pub(super) fn sync_uploads(&mut self, remaining_files: usize, remaining_bytes: u64) {
        if remaining_files == 0 && self.upload_done_files == 0 && self.upload_done_bytes == 0 {
            return;
        }
        let now = Instant::now();
        let switched = self
            .current
            .as_ref()
            .is_none_or(|p| p.phase != SyncProgressPhase::Uploading);
        if switched {
            self.rate.reset();
            self.rate.start_at(now);
        }
        let total_files = self.upload_done_files.saturating_add(remaining_files);
        let total_bytes = self.upload_done_bytes.saturating_add(remaining_bytes);
        self.current = Some(SyncProgress {
            phase: SyncProgressPhase::Uploading,
            done_files: self.upload_done_files,
            total_files,
            done_bytes: self.upload_done_bytes,
            total_bytes,
            bytes_per_sec: self.rate.bytes_per_sec_at(now),
        });
        self.emit(now, switched);
    }

    /// Notes bytes the server already holds for a resumed blob upload,
    /// advancing the bar without distorting the measured network rate.
    pub(super) fn note_upload_resumed(&mut self, blob: Id, offset: u64) {
        let prev = self.upload_blob_offsets.entry(blob).or_insert(0);
        if offset <= *prev {
            return;
        }
        let delta = offset - *prev;
        *prev = offset;
        self.upload_done_bytes = self.upload_done_bytes.saturating_add(delta);
        let now = Instant::now();
        if let Some(current) = self.current.as_mut()
            && current.phase == SyncProgressPhase::Uploading
        {
            current.done_bytes = self.upload_done_bytes;
            current.total_bytes = current.total_bytes.max(current.done_bytes);
            self.emit(now, false);
        }
    }

    /// Notes bytes just uploaded for a blob segment.
    pub(super) fn note_upload_blob_sent(&mut self, blob: Id, new_offset: u64, sent: u64) {
        let now = Instant::now();
        let prev = self.upload_blob_offsets.entry(blob).or_insert(0);
        let delta = new_offset.saturating_sub(*prev);
        *prev = (*prev).max(new_offset);
        self.upload_done_bytes = self.upload_done_bytes.saturating_add(delta);
        self.rate.record_at(now, sent);
        if let Some(current) = self.current.as_mut()
            && current.phase == SyncProgressPhase::Uploading
        {
            current.done_bytes = self.upload_done_bytes;
            current.total_bytes = current.total_bytes.max(current.done_bytes);
            current.bytes_per_sec = self.rate.bytes_per_sec_at(now);
            self.emit(now, false);
        }
    }

    /// Notes a batch of acknowledged outbox records and updates the
    /// remaining work.
    pub(super) fn note_upload_records_sent(
        &mut self,
        files: usize,
        record_bytes: u64,
        wire_bytes: u64,
        remaining_files: usize,
        remaining_bytes: u64,
    ) {
        let now = Instant::now();
        self.upload_done_files = self.upload_done_files.saturating_add(files);
        self.upload_done_bytes = self.upload_done_bytes.saturating_add(record_bytes);
        self.rate.record_at(now, wire_bytes);
        let total_files = self.upload_done_files.saturating_add(remaining_files);
        let total_bytes = self.upload_done_bytes.saturating_add(remaining_bytes);
        let switched = self
            .current
            .as_ref()
            .is_none_or(|p| p.phase != SyncProgressPhase::Uploading);
        self.current = Some(SyncProgress {
            phase: SyncProgressPhase::Uploading,
            done_files: self.upload_done_files,
            total_files,
            done_bytes: self.upload_done_bytes,
            total_bytes,
            bytes_per_sec: self.rate.bytes_per_sec_at(now),
        });
        self.emit(now, switched);
    }

    /// How many bytes of `blob` remain to download in this burst.
    pub(super) fn remaining_download_blob_bytes(&self, blob: Id, ciphertext_length: u64) -> u64 {
        let got = self.download_blob_offsets.get(&blob).copied().unwrap_or(0);
        ciphertext_length.saturating_sub(got)
    }

    /// Switches into the downloading phase when pulling pages or
    /// bootstrapping without known blob totals yet.
    pub(super) fn begin_downloading(&mut self) {
        let now = Instant::now();
        if self
            .current
            .as_ref()
            .is_some_and(|p| p.phase == SyncProgressPhase::Downloading)
        {
            return;
        }
        self.rate.reset();
        self.rate.start_at(now);
        self.current = Some(SyncProgress {
            phase: SyncProgressPhase::Downloading,
            done_files: self.download_done_files,
            total_files: self.download_total_files,
            done_bytes: self.download_done_bytes,
            total_bytes: self.download_total_bytes,
            bytes_per_sec: self.rate.bytes_per_sec_at(now),
        });
        self.emit_now(now);
    }

    /// Adds newly discovered inline or wanted blobs to the download burst.
    pub(super) fn add_download_queue(&mut self, files: usize, bytes: u64) {
        if files == 0 && bytes == 0 {
            return;
        }
        let now = Instant::now();
        let switched = self
            .current
            .as_ref()
            .is_none_or(|p| p.phase != SyncProgressPhase::Downloading);
        if switched {
            self.rate.reset();
            self.rate.start_at(now);
        }
        self.download_total_files = self.download_total_files.saturating_add(files);
        self.download_total_bytes = self.download_total_bytes.saturating_add(bytes);
        self.current = Some(SyncProgress {
            phase: SyncProgressPhase::Downloading,
            done_files: self.download_done_files,
            total_files: self.download_total_files,
            done_bytes: self.download_done_bytes,
            total_bytes: self.download_total_bytes,
            bytes_per_sec: self.rate.bytes_per_sec_at(now),
        });
        self.emit(now, switched);
    }

    /// Synchronizes download totals with the currently awaited large
    /// attachments across turns.
    pub(super) fn sync_arriving_downloads(&mut self, remaining_files: usize, remaining_bytes: u64) {
        if remaining_files == 0 && self.download_done_files == 0 && self.download_done_bytes == 0 {
            return;
        }
        let now = Instant::now();
        let switched = self
            .current
            .as_ref()
            .is_none_or(|p| p.phase != SyncProgressPhase::Downloading);
        if switched {
            self.rate.reset();
            self.rate.start_at(now);
        }
        self.download_total_files = self
            .download_total_files
            .max(self.download_done_files.saturating_add(remaining_files));
        self.download_total_bytes = self
            .download_total_bytes
            .max(self.download_done_bytes.saturating_add(remaining_bytes));
        self.current = Some(SyncProgress {
            phase: SyncProgressPhase::Downloading,
            done_files: self.download_done_files,
            total_files: self.download_total_files,
            done_bytes: self.download_done_bytes,
            total_bytes: self.download_total_bytes,
            bytes_per_sec: self.rate.bytes_per_sec_at(now),
        });
        self.emit(now, switched);
    }

    /// Notes bytes streamed for a downloading blob.
    pub(super) fn note_download_blob_chunk(&mut self, blob: Id, new_offset: u64, chunk_len: u64) {
        let now = Instant::now();
        let prev = self.download_blob_offsets.entry(blob).or_insert(0);
        let delta = new_offset.saturating_sub(*prev);
        *prev = (*prev).max(new_offset);
        self.download_done_bytes = self.download_done_bytes.saturating_add(delta);
        self.download_total_bytes = self.download_total_bytes.max(self.download_done_bytes);
        self.rate.record_at(now, chunk_len);
        if let Some(current) = self.current.as_mut()
            && current.phase == SyncProgressPhase::Downloading
        {
            current.done_bytes = self.download_done_bytes;
            current.total_bytes = self.download_total_bytes;
            current.bytes_per_sec = self.rate.bytes_per_sec_at(now);
            self.emit(now, false);
        }
    }

    /// Notes a completed file download.
    pub(super) fn note_download_file_done(&mut self) {
        let now = Instant::now();
        self.download_done_files = self.download_done_files.saturating_add(1);
        self.download_total_files = self.download_total_files.max(self.download_done_files);
        if let Some(current) = self.current.as_mut()
            && current.phase == SyncProgressPhase::Downloading
        {
            current.done_files = self.download_done_files;
            current.total_files = self.download_total_files;
            current.bytes_per_sec = self.rate.bytes_per_sec_at(now);
            self.emit(now, false);
        }
    }

    /// Notes inline records applied from a pulled page (bytes without a
    /// separate blob download).
    pub(super) fn note_pull_inline(&mut self, files: usize, bytes: u64) {
        if files == 0 && bytes == 0 {
            return;
        }
        let now = Instant::now();
        self.download_done_files = self.download_done_files.saturating_add(files);
        self.download_total_files = self.download_total_files.max(self.download_done_files);
        self.download_done_bytes = self.download_done_bytes.saturating_add(bytes);
        self.download_total_bytes = self.download_total_bytes.max(self.download_done_bytes);
        self.rate.record_at(now, bytes);
        if let Some(current) = self.current.as_mut()
            && current.phase == SyncProgressPhase::Downloading
        {
            current.done_files = self.download_done_files;
            current.total_files = self.download_total_files;
            current.done_bytes = self.download_done_bytes;
            current.total_bytes = self.download_total_bytes;
            current.bytes_per_sec = self.rate.bytes_per_sec_at(now);
            self.emit(now, false);
        }
    }

    fn emit(&mut self, now: Instant, force: bool) {
        if force
            || self
                .last_emit
                .is_none_or(|at| now.duration_since(at) >= EMIT_EVERY)
        {
            self.emit_now(now);
        }
    }

    fn emit_now(&mut self, now: Instant) {
        self.last_emit = Some(now);
        if let Some(sink) = &self.sink {
            sink(self.current.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn rate_meter_waits_for_meaningful_elapsed_and_tracks_window() {
        let mut meter = RateMeter::default();
        let t0 = Instant::now();
        meter.start_at(t0);
        // Too early: no rate yet.
        meter.record_at(t0 + Duration::from_millis(50), 100_000);
        assert_eq!(meter.bytes_per_sec_at(t0 + Duration::from_millis(50)), None);
        // After 500ms with 500_000 bytes: ~1_000_000 B/s.
        meter.record_at(t0 + Duration::from_millis(500), 400_000);
        assert_eq!(
            meter.bytes_per_sec_at(t0 + Duration::from_millis(500)),
            Some(1_000_000)
        );
        // Old samples outside the 3s window drop out cleanly.
        meter.record_at(t0 + Duration::from_millis(4_000), 700_000);
        let rate = meter
            .bytes_per_sec_at(t0 + Duration::from_millis(4_000))
            .expect("rate after prune");
        // Window pruned t0+50ms and t0+500ms, leaving 700_000 bytes over 3.5s = 200_000 B/s.
        assert_eq!(rate, 200_000);
    }

    #[test]
    fn upload_totals_stay_stable_across_turns_and_resumes() {
        let mut tracker = ProgressTracker::default();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let record = seen.clone();
        tracker.set_sink(Some(Arc::new(move |p| record.lock().unwrap().push(p))));

        let blob_a = Id([1; 16]);
        let blob_b = Id([2; 16]);
        // Two files: 10 MB + 1000 B each.
        tracker.sync_uploads(2, 20_002_000);
        let snap = tracker.snapshot().unwrap();
        assert_eq!(snap.phase, SyncProgressPhase::Uploading);
        assert_eq!((snap.done_files, snap.total_files), (0, 2));
        assert_eq!((snap.done_bytes, snap.total_bytes), (0, 20_002_000));

        // First turn uploads 4 MB of blob_a.
        tracker.note_upload_blob_sent(blob_a, 4_000_000, 4_000_000);
        assert_eq!(
            tracker.remaining_upload_blob_bytes(blob_a, 10_000_000),
            6_000_000
        );
        // Second turn reconciles outbox: 6 MB left on blob_a + 10 MB on blob_b + 2000 record bytes.
        tracker.sync_uploads(2, 16_002_000);
        let snap = tracker.snapshot().unwrap();
        assert_eq!(snap.done_bytes, 4_000_000);
        assert_eq!(snap.total_bytes, 20_002_000);

        // Resumed offset on blob_b already has 2 MB on server: advances bar without fake rate.
        tracker.note_upload_resumed(blob_b, 2_000_000);
        let snap = tracker.snapshot().unwrap();
        assert_eq!(snap.done_bytes, 6_000_000);
        assert_eq!(snap.total_bytes, 20_002_000);

        // Finish blob_a + its record.
        tracker.note_upload_blob_sent(blob_a, 10_000_000, 6_000_000);
        tracker.note_upload_records_sent(1, 1_000, 1_200, 1, 8_001_000);
        let snap = tracker.snapshot().unwrap();
        assert_eq!((snap.done_files, snap.total_files), (1, 2));
        assert_eq!(
            (snap.done_bytes, snap.total_bytes),
            (12_001_000, 20_002_000)
        );

        // Reset clears everything and notifies sink with None.
        tracker.reset();
        assert_eq!(tracker.snapshot(), None);
        assert_eq!(seen.lock().unwrap().last(), Some(&None));
    }
}
