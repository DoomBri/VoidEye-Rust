use std::{
    mem::{size_of, zeroed},
    ptr::null_mut,
};
use windows_sys::Win32::Media::Audio::*;

const BLINK_PCM: &[u8] = include_bytes!("../assets/blink.pcm");

pub struct Audio {
    pub ambient: Option<Wave>,
    pub blink: Option<Wave>,
}
impl Audio {
    pub fn ensure_devices(&mut self, bg: u8, blink: u8) {
        if self.ambient.is_none() {
            self.ambient = Wave::open(include_bytes!("../assets/background.pcm"), bg, true);
        }
        if self.blink.is_none() {
            self.blink = Wave::open(BLINK_PCM, blink, false);
        }
    }

    pub fn play_blink(&mut self, volume: u8) -> bool {
        if self.blink.as_mut().is_some_and(Wave::play) {
            return true;
        }
        // Reopen on the current default output if the old device stopped accepting buffers.
        self.blink = None;
        self.blink = Wave::open(BLINK_PCM, volume, false);
        self.blink.as_mut().is_some_and(Wave::play)
    }

    pub fn stop_blink(&mut self) {
        if self.blink.as_mut().is_some_and(|wave| !wave.stop()) {
            self.blink = None;
        }
    }

    pub fn probe() -> bool {
        let mut audio = Self {
            ambient: None,
            blink: None,
        };
        audio.ensure_devices(0, 0);
        let first = audio.play_blink(0);
        let repeated = audio.play_blink(0);
        let Some(ambient) = &mut audio.ambient else {
            return false;
        };
        first && repeated && ambient.play() && ambient.pause() && ambient.play()
    }
}

pub struct Wave {
    out: HWAVEOUT,
    header: Box<WAVEHDR>,
    samples: Vec<i16>,
    original: &'static [u8],
    looping: bool,
    queued: bool,
    paused: bool,
}
impl Wave {
    fn open(raw: &'static [u8], volume: u8, looping: bool) -> Option<Self> {
        let format = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: 2,
            nSamplesPerSec: 44100,
            nAvgBytesPerSec: 176400,
            nBlockAlign: 4,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        let mut out = null_mut();
        if unsafe { waveOutOpen(&mut out, WAVE_MAPPER, &format, 0, 0, 0) } != 0 {
            return None;
        }
        let mut wave = Self {
            out,
            header: Box::new(unsafe { zeroed() }),
            samples: vec![0; raw.len() / 2],
            original: raw,
            looping,
            queued: false,
            paused: false,
        };
        wave.scale(volume);
        wave.header.lpData = wave.samples.as_mut_ptr().cast();
        wave.header.dwBufferLength = (wave.samples.len() * 2) as u32;
        if unsafe { waveOutPrepareHeader(wave.out, &mut *wave.header, size_of::<WAVEHDR>() as u32) }
            != 0
        {
            return None;
        }
        Some(wave)
    }
    fn scale(&mut self, volume: u8) {
        for (out, s) in self.samples.iter_mut().zip(self.original.chunks_exact(2)) {
            *out = (i16::from_le_bytes([s[0], s[1]]) as i32 * volume.min(100) as i32 / 100) as i16;
        }
    }
    pub fn volume(&mut self, v: u8) -> bool {
        if !self.stop() {
            return false;
        }
        self.scale(v);
        true
    }

    fn refresh_queue(&mut self) {
        if self.queued
            && unsafe { std::ptr::read_volatile(std::ptr::addr_of!(self.header.dwFlags)) }
                & WHDR_DONE
                != 0
        {
            self.queued = false;
        }
    }

    fn stop(&mut self) -> bool {
        self.refresh_queue();
        if (self.queued || self.paused) && unsafe { waveOutReset(self.out) } != 0 {
            return false;
        }
        self.queued = false;
        self.paused = false;
        true
    }

    pub fn play(&mut self) -> bool {
        if !self.looping && !self.stop() {
            return false;
        }
        self.refresh_queue();
        // Restart only resumes an actual pause. Start a fresh or reset device with Write.
        if self.paused {
            if unsafe { waveOutRestart(self.out) } != 0 {
                return false;
            }
            self.paused = false;
        }
        if !self.queued {
            self.queued = unsafe {
                waveOutWrite(self.out, &mut *self.header, size_of::<WAVEHDR>() as u32) == 0
            };
        }
        self.queued
    }

    pub fn pause(&mut self) -> bool {
        self.refresh_queue();
        if !self.queued || self.paused {
            return true;
        }
        if unsafe { waveOutPause(self.out) } != 0 {
            return self.stop();
        }
        self.paused = true;
        true
    }
}
impl Drop for Wave {
    fn drop(&mut self) {
        unsafe {
            waveOutReset(self.out);
            if waveOutUnprepareHeader(self.out, &mut *self.header, size_of::<WAVEHDR>() as u32)
                == WAVERR_STILLPLAYING
            {
                // A failing driver still owns these buffers and may access them.
                let _ = Box::leak(std::mem::replace(&mut self.header, Box::new(zeroed())));
                std::mem::forget(std::mem::take(&mut self.samples));
            }
            waveOutClose(self.out);
        }
    }
}
