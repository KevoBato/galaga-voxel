//! Plays the sound each game tick makes.
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::game::SAMPLES;

/// Samples waiting to be played, between the game and the sound system.
#[derive(Default)]
pub struct Queue {
    samples: VecDeque<i16>,
    /// Loudness from 0 to 10.
    volume: i32,
    paused: bool,
    /// Enough was queued to begin; false again when it runs dry.
    flowing: bool,
}

/// Two ticks wait before playing begins, so one late tick isn't heard; more
/// than five is a lag, so the oldest go.
const START_AT: usize = SAMPLES * 2;
const MOST: usize = SAMPLES * 5;

impl Queue {
    pub fn push(&mut self, sound: &[i16]) {
        self.samples.extend(sound);
        if self.samples.len() > MOST {
            self.samples.drain(..self.samples.len() - START_AT);
        }
        self.flowing |= self.samples.len() >= START_AT;
    }

    /// The next samples, or silence while there are none.
    pub fn fill(&mut self, out: &mut [i16]) {
        for o in out {
            let next = if self.flowing && !self.paused { self.samples.pop_front() } else { None };
            self.flowing &= next.is_some() || self.paused;
            *o = (i32::from(next.unwrap_or(0)) * self.volume / 10) as i16;
        }
    }
}

pub struct Audio {
    queue: Arc<Mutex<Queue>>,
    running: Arc<AtomicBool>,
    #[cfg(target_os = "linux")]
    _player: Option<crate::sdl::Player>,
}

impl Default for Audio {
    fn default() -> Self {
        Self::new()
    }
}

impl Audio {
    pub fn new() -> Self {
        let queue = Arc::new(Mutex::new(Queue::default()));
        let running = Arc::new(AtomicBool::new(true));
        #[cfg(windows)]
        {
            let (queue, running) = (queue.clone(), running.clone());
            std::thread::spawn(move || windows::play(&queue, &running));
        }
        #[cfg(target_os = "linux")]
        let _player = crate::sdl::Player::new(queue.clone()).map_err(|e| eprintln!("galaga: no sound: {e}")).ok();
        Self {
            queue,
            running,
            #[cfg(target_os = "linux")]
            _player,
        }
    }

    /// What is waiting to be played, for a system that asks for it.
    pub fn queue(&self) -> Arc<Mutex<Queue>> {
        self.queue.clone()
    }

    pub fn push(&self, sound: &[i16]) {
        if let Ok(mut q) = self.queue.lock() {
            q.push(sound);
        }
    }

    /// Sets the loudness, from 0 to 10, and whether to be silent for now.
    pub fn set_volume(&self, volume: u32, paused: bool) {
        if let Ok(mut q) = self.queue.lock() {
            (q.volume, q.paused) = (volume.min(10) as i32, paused);
        }
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
    }
}

#[cfg(windows)]
mod windows {
    use super::*;
    use crate::game::SAMPLE_RATE;
    use std::mem::size_of;
    use windows_sys::Win32::Media::Audio::{
        waveOutClose, waveOutOpen, waveOutPrepareHeader, waveOutReset, waveOutWrite, HWAVEOUT, WAVEFORMATEX, WAVEHDR,
        WAVE_FORMAT_PCM, WAVE_MAPPER, WHDR_DONE,
    };

    /// Six buffers of 1/120 s each are kept playing.
    const BUFFERS: usize = 6;
    const LENGTH: usize = 400;

    pub fn play(queue: &Mutex<Queue>, running: &AtomicBool) {
        let format = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: 1,
            nSamplesPerSec: SAMPLE_RATE,
            nAvgBytesPerSec: SAMPLE_RATE * 2,
            nBlockAlign: 2,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        let mut out: HWAVEOUT = std::ptr::null_mut();
        // SAFETY: the buffers and headers stay in place until the device is
        // reset and closed below, and are only touched when it is done with them.
        unsafe {
            if waveOutOpen(&mut out, WAVE_MAPPER, &format, 0, 0, 0) != 0 {
                eprintln!("galaga: no sound device");
                return;
            }
            let mut buffers = vec![[0i16; LENGTH]; BUFFERS];
            let mut headers: Vec<WAVEHDR> = vec![std::mem::zeroed(); BUFFERS];
            for (buffer, header) in buffers.iter_mut().zip(&mut headers) {
                header.lpData = buffer.as_mut_ptr().cast();
                header.dwBufferLength = (LENGTH * 2) as u32;
                waveOutPrepareHeader(out, header, size_of::<WAVEHDR>() as u32);
                header.dwFlags |= WHDR_DONE;
            }
            let mut at = 0;
            while running.load(Ordering::Relaxed) {
                let header = &mut headers[at];
                if std::ptr::addr_of!(header.dwFlags).read_unaligned() & WHDR_DONE == 0 {
                    std::thread::sleep(std::time::Duration::from_millis(1));
                    continue;
                }
                let samples = std::slice::from_raw_parts_mut(header.lpData.cast::<i16>(), LENGTH);
                match queue.lock() {
                    Ok(mut q) => q.fill(samples),
                    Err(_) => break,
                }
                header.dwFlags &= !WHDR_DONE;
                waveOutWrite(out, header, size_of::<WAVEHDR>() as u32);
                at = (at + 1) % BUFFERS;
            }
            waveOutReset(out);
            waveOutClose(out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_waits_for_a_little_then_plays_in_order() {
        let mut q = Queue { volume: 10, ..Queue::default() };
        let tick: Vec<i16> = (1..=SAMPLES as i16).collect();
        let mut out = [9; 4];
        q.push(&tick);
        q.fill(&mut out);
        assert_eq!(out, [0; 4]);
        q.push(&tick);
        q.fill(&mut out);
        assert_eq!(out, [1, 2, 3, 4]);
        q.paused = true;
        q.fill(&mut out);
        assert_eq!(out, [0; 4]);
        q.paused = false;
        q.fill(&mut out);
        assert_eq!(out, [5, 6, 7, 8]);
    }

    #[test]
    fn a_backlog_is_dropped() {
        let mut q = Queue::default();
        for _ in 0..100 {
            q.push(&[1; SAMPLES]);
            assert!(q.samples.len() <= MOST);
        }
    }
}
