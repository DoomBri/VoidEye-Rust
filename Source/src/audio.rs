use std::{
    mem::{size_of, zeroed},
    ptr::null_mut,
};
use windows_sys::Win32::Media::Audio::*;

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
            self.blink = Wave::open(include_bytes!("../assets/blink.pcm"), blink, false);
        }
    }
    pub fn probe() -> bool {
        let mut audio = Self {
            ambient: None,
            blink: None,
        };
        audio.ensure_devices(0, 0);
        let (Some(ambient), Some(blink)) = (&mut audio.ambient, &mut audio.blink) else {
            return false;
        };
        ambient.play();
        blink.play();
        let concurrent = ambient.queued && blink.queued;
        ambient.pause();
        let paused = !ambient.active;
        ambient.play();
        concurrent && paused && ambient.active
    }
}

pub struct Wave {
    out: HWAVEOUT,
    header: Box<WAVEHDR>,
    samples: Vec<i16>,
    original: &'static [u8],
    looping: bool,
    queued: bool,
    active: bool,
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
            active: false,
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
    pub fn volume(&mut self, v: u8) {
        self.stop();
        if !self.queued {
            self.scale(v);
        }
    }
    pub fn stop(&mut self) {
        if self.queued && unsafe { waveOutReset(self.out) } == 0 {
            self.queued = false;
            self.active = false;
        }
    }
    pub fn play(&mut self) {
        if !self.looping {
            self.stop();
        }
        // Drivers report completion on the prepared header. Requeue in software
        // so ambient audio works even when waveOut ignores driver loop flags.
        if self.queued
            && unsafe { std::ptr::read_volatile(std::ptr::addr_of!(self.header.dwFlags)) }
                & WHDR_DONE
                != 0
        {
            self.queued = false;
        }
        if !self.active && unsafe { waveOutRestart(self.out) } != 0 {
            return;
        }
        if !self.queued {
            self.queued = unsafe {
                waveOutWrite(self.out, &mut *self.header, size_of::<WAVEHDR>() as u32) == 0
            };
        }
        self.active = self.queued;
    }
    pub fn pause(&mut self) {
        if self.active {
            if unsafe { waveOutPause(self.out) } == 0 {
                self.active = false;
            } else {
                self.stop();
            }
        }
    }
}
impl Drop for Wave {
    fn drop(&mut self) {
        unsafe {
            waveOutReset(self.out);
            waveOutUnprepareHeader(self.out, &mut *self.header, size_of::<WAVEHDR>() as u32);
            waveOutClose(self.out);
        }
    }
}
