//! The microphone gives only zeros: is it broken, or is nobody speaking?
//!
//! Many laptops run a noise and echo filter inside Windows on the normal microphone path. While nobody speaks near the
//! laptop it hands out exact zeros. NEXUS took those for a stuck driver and restarted the microphone about once a minute
//! (275 times in three days, docs/changes/314). So before a restart it listens for half a second on the path WITHOUT
//! that filter: any room makes a little sound there, and only a really dead microphone does not.
//!
//! [`Watch`] is the decision (pure, tested); [`look`] is the half second.

/// What the unfiltered path says.
// Only the Windows `look` can hear or see a muted microphone; elsewhere it always answers `Unknown`.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Heard {
    /// The room can be heard: the microphone works.
    Sound(f32),
    /// Zeros here too.
    Nothing,
    /// Switched off in the Windows sound settings, or volume zero.
    Muted,
    /// This device or system has no such path.
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    Leave,
    Restart,
}

/// What the owner is told, once until sound comes back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tell {
    Muted,
    NoSound,
}

impl Tell {
    pub(crate) fn line(self) -> &'static str {
        match self {
            Tell::Muted => "Your microphone is muted in Windows, so I can't hear you.",
            Tell::NoSound => "Your microphone gives no sound, so I can't hear you. Please check it in the Windows sound settings.",
        }
    }
}

const MIN: u64 = 60_000;
/// A working microphone is looked at again after this long; zeros for hours are normal in an empty room.
const LOOK_AGAIN_MS: u64 = 10 * MIN;
/// The unfiltered path works but the normal one has been zero this long: one precautionary restart, in case only
/// NEXUS's own stream is stuck.
const PRECAUTION_MS: u64 = 30 * MIN;
/// Longest wait between two restarts of a microphone that gives nothing (1, 2, 4, 8, then this).
const MAX_GAP_MS: u64 = 15 * MIN;

/// One stretch of zeros. Dropped as soon as sound arrives.
#[derive(Debug, Default)]
pub(crate) struct Watch {
    next_look_ms: u64,
    precaution_ms: u64,
    restarts: u32,
    told: Option<Tell>,
}

impl Watch {
    /// Time for another look? The caller only asks while the zeros go on.
    pub(crate) fn due(&self, now_ms: u64) -> bool {
        now_ms >= self.next_look_ms
    }

    pub(crate) fn sound_is_back(&mut self) {
        *self = Self::default();
    }

    pub(crate) fn decide(&mut self, heard: Heard, now_ms: u64) -> (Step, Option<Tell>) {
        match heard {
            Heard::Sound(_) => {
                self.next_look_ms = now_ms + LOOK_AGAIN_MS;
                self.restarts = 0;
                self.told = None;
                if self.precaution_ms == 0 {
                    self.precaution_ms = now_ms + PRECAUTION_MS;
                }
                if now_ms >= self.precaution_ms {
                    self.precaution_ms = now_ms + PRECAUTION_MS;
                    return (Step::Restart, None);
                }
                (Step::Leave, None)
            }
            // A restart cannot unmute it.
            Heard::Muted => {
                self.next_look_ms = now_ms + MIN;
                (Step::Leave, self.tell(Tell::Muted))
            }
            Heard::Nothing | Heard::Unknown => {
                self.next_look_ms = now_ms + (MIN << self.restarts.min(4)).min(MAX_GAP_MS);
                self.restarts += 1;
                // Said only when one restart has already not helped, and never on a guess.
                let tell = (heard == Heard::Nothing && self.restarts > 1).then_some(Tell::NoSound);
                (Step::Restart, tell.and_then(|t| self.tell(t)))
            }
        }
    }

    fn tell(&mut self, what: Tell) -> Option<Tell> {
        (self.told != Some(what)).then(|| {
            self.told = Some(what);
            what
        })
    }
}

/// Quieter than any room without a filter (measured idle: 5e-5 to 1e-3), louder than the dither of a dead driver.
#[cfg(target_os = "windows")]
const ROOM_RMS: f32 = 1.0e-5;

#[cfg(not(target_os = "windows"))]
pub(crate) fn look() -> Heard {
    Heard::Unknown
}

/// Listen for half a second on the default microphone without the Windows filter. The sound is only measured, never kept.
/// Blocks: call it from a worker thread.
#[cfg(target_os = "windows")]
pub(crate) fn look() -> Heard {
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
    let com = unsafe { CoInitializeEx(std::ptr::null(), COINIT_MULTITHREADED) }.is_ok();
    let heard = unsafe { listen() }.unwrap_or_else(|e| {
        tracing::debug!("mic probe: no unfiltered path ({e})");
        Heard::Unknown
    });
    if com {
        unsafe { CoUninitialize() };
    }
    heard
}

#[cfg(target_os = "windows")]
unsafe fn listen() -> windows::core::Result<Heard> {
    use windows::core::Interface;
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::*;
    use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL};

    let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
    let device = devices.GetDefaultAudioEndpoint(eCapture, eConsole)?;

    let mut p: *mut std::ffi::c_void = std::ptr::null_mut();
    device.Activate(&IAudioEndpointVolume::IID, CLSCTX_ALL, std::ptr::null(), &mut p)?;
    let volume: IAudioEndpointVolume = std::mem::transmute(p);
    if volume.GetMute().map(|m| m.as_bool()).unwrap_or(false) || volume.GetMasterVolumeLevelScalar().is_ok_and(|v| v <= 0.0) {
        return Ok(Heard::Muted);
    }

    let mut p: *mut std::ffi::c_void = std::ptr::null_mut();
    device.Activate(&IAudioClient2::IID, CLSCTX_ALL, std::ptr::null(), &mut p)?;
    let client: IAudioClient2 = std::mem::transmute(p);
    client.SetClientProperties(&AudioClientProperties {
        cbSize: std::mem::size_of::<AudioClientProperties>() as u32,
        bIsOffload: false.into(),
        eCategory: AudioCategory_Other,
        Options: AUDCLNT_STREAMOPTIONS_RAW,
    })?;
    let format = client.GetMixFormat()?;
    let (bits, bytes_per_frame) = ((*format).wBitsPerSample, (*format).nBlockAlign as usize);
    let opened = client.Initialize(AUDCLNT_SHAREMODE_SHARED, 0, 5_000_000, 0, format, std::ptr::null());
    CoTaskMemFree(format as *const _);
    opened?;
    let capture: IAudioCaptureClient = client.GetService()?;
    client.Start()?;

    let (mut sum, mut count) = (0.0f64, 0u64);
    let start = std::time::Instant::now();
    while start.elapsed().as_millis() < 500 {
        std::thread::sleep(std::time::Duration::from_millis(20));
        while capture.GetNextPacketSize()? > 0 {
            let (mut data, mut frames, mut flags) = (std::ptr::null_mut::<u8>(), 0u32, 0u32);
            capture.GetBuffer(&mut data, &mut frames, &mut flags, std::ptr::null_mut(), std::ptr::null_mut())?;
            // The first 100 ms of a new stream can click.
            if start.elapsed().as_millis() > 100 && !data.is_null() {
                let silent = flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0;
                let bytes = std::slice::from_raw_parts(data, frames as usize * bytes_per_frame);
                let (s, n) = energy(bytes, bits);
                sum += if silent { 0.0 } else { s };
                count += n;
            }
            capture.ReleaseBuffer(frames)?;
        }
    }
    let _ = client.Stop();
    if count == 0 {
        return Ok(Heard::Nothing);
    }
    let rms = (sum / count as f64).sqrt() as f32;
    Ok(if rms > ROOM_RMS { Heard::Sound(rms) } else { Heard::Nothing })
}

/// Sum of squares and number of samples; Windows shares a microphone as 32-bit float, older drivers as 16-bit.
#[cfg(any(target_os = "windows", test))]
fn energy(bytes: &[u8], bits: u16) -> (f64, u64) {
    let add = |(s, n): (f64, u64), v: f64| if v.is_finite() { (s + v * v, n + 1) } else { (s, n) };
    match bits {
        32 => bytes.chunks_exact(4).map(|b| f32::from_ne_bytes([b[0], b[1], b[2], b[3]]) as f64).fold((0.0, 0), add),
        16 => bytes.chunks_exact(2).map(|b| i16::from_ne_bytes([b[0], b[1]]) as f64 / 32768.0).fold((0.0, 0), add),
        _ => (0.0, 0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs one stretch of zeros, looking every 5 s from the first minute on: (restarts, what was said).
    fn zeros_for(minutes: u64, heard: Heard) -> (usize, Vec<Tell>) {
        let (mut w, mut restarts, mut said) = (Watch::default(), 0, vec![]);
        for now in (MIN..=minutes * MIN).step_by(5_000) {
            if w.due(now) {
                let (step, tell) = w.decide(heard, now);
                restarts += (step == Step::Restart) as usize;
                said.extend(tell);
            }
        }
        (restarts, said)
    }

    #[test]
    fn a_quiet_room_behind_the_windows_filter_is_not_a_broken_microphone() {
        assert_eq!(zeros_for(29, Heard::Sound(0.001)), (0, vec![]));
        // Eight hours at night: the old rule restarted about 480 times.
        let (restarts, said) = zeros_for(480, Heard::Sound(0.001));
        assert!(restarts <= 16, "{restarts}");
        assert!(said.is_empty());
    }

    #[test]
    fn a_dead_microphone_is_restarted_with_growing_gaps_and_reported_once() {
        assert_eq!(zeros_for(1, Heard::Nothing), (1, vec![]), "at once, and quietly the first time");
        assert_eq!(zeros_for(3, Heard::Nothing), (2, vec![Tell::NoSound]));
        let (restarts, said) = zeros_for(480, Heard::Nothing);
        assert!((30..40).contains(&restarts), "{restarts}");
        assert_eq!(said, vec![Tell::NoSound]);
    }

    #[test]
    fn a_muted_microphone_is_reported_once_and_never_restarted() {
        assert_eq!(zeros_for(480, Heard::Muted), (0, vec![Tell::Muted]));
    }

    #[test]
    fn without_an_answer_it_restarts_but_claims_nothing() {
        let (restarts, said) = zeros_for(60, Heard::Unknown);
        assert!((5..10).contains(&restarts), "{restarts}");
        assert!(said.is_empty());
    }

    #[test]
    fn sound_starts_everything_afresh() {
        let mut w = Watch::default();
        w.decide(Heard::Nothing, 0);
        assert_eq!(w.decide(Heard::Nothing, MIN), (Step::Restart, Some(Tell::NoSound)));
        assert!(!w.due(MIN + 1));
        w.sound_is_back();
        assert!(w.due(MIN + 1));
        assert_eq!(w.decide(Heard::Nothing, 5 * MIN), (Step::Restart, None));
        assert_eq!(w.decide(Heard::Nothing, 6 * MIN), (Step::Restart, Some(Tell::NoSound)), "a new failure is told again");
    }

    #[test]
    fn loudness_is_read_from_both_formats() {
        let f: Vec<u8> = [0.5f32, -0.5].iter().flat_map(|v| v.to_ne_bytes()).collect();
        assert_eq!(energy(&f, 32), (0.5, 2));
        let i: Vec<u8> = [16384i16, -16384].iter().flat_map(|v| v.to_ne_bytes()).collect();
        assert_eq!(energy(&i, 16), (0.5, 2));
        assert_eq!(energy(&f, 24), (0.0, 0));
    }

    /// Real microphone: `cargo test --lib mic_probe -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn the_real_microphone_is_heard_without_the_filter() {
        for _ in 0..5 {
            let t = std::time::Instant::now();
            println!("{:?} in {} ms", look(), t.elapsed().as_millis());
        }
    }
}
