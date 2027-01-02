//! The microphone, opened the way Windows means it for a voice assistant.
//!
//! An ordinary recording goes through the noise and echo filter of Windows. On some laptops that filter hands out nothing
//! but zeros, also while somebody speaks: on 2027-01-02 NEXUS heard none of the owner's calls, while the same microphone
//! opened as "speech" or without the filter heard the room in the same second (docs/changes/322). `cpal` cannot ask for
//! either, so this small stream does.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// How Windows is asked for the sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Path {
    /// For speech recognition: echo removed and the voice made louder.
    Speech,
    /// Without any filter: quieter and with the rumble of the room, but always there. NEXUS levels the sound and removes its
    /// own voice itself. Comes first: over the noise of a real room, test calls were found at every loudness.
    Unfiltered,
}

impl Path {
    pub(crate) fn other(self) -> Self {
        match self {
            Path::Speech => Path::Unfiltered,
            Path::Unfiltered => Path::Speech,
        }
    }
}

/// How much louder the unfiltered sound is made. Measured with the same voice at the same moment: 0.0056 without the filter
/// and 0.026 as "speech". All the loudness limits of NEXUS (end of speech, interruptions) were set with the louder one.
const LOUDER: f32 = 4.0;
/// Below this there is only the rumble of fans and streets.
const RUMBLE_HZ: f32 = 100.0;

/// For the unfiltered sound: takes the rumble away and makes the rest as loud as Windows would.
struct Leveler {
    b: [f32; 3],
    a: [f32; 2],
    /// Of each channel: the last two inputs and outputs.
    past: Vec<[f32; 4]>,
}

impl Leveler {
    /// A high-pass filter of second order (Butterworth).
    fn new(rate: u32, channels: usize) -> Self {
        let w = std::f32::consts::TAU * RUMBLE_HZ / rate.max(8_000) as f32;
        let (cos, alpha) = (w.cos(), w.sin() * std::f32::consts::FRAC_1_SQRT_2);
        let a0 = 1.0 + alpha;
        let b0 = (1.0 + cos) / 2.0 / a0;
        Leveler { b: [b0, -2.0 * b0, b0], a: [-2.0 * cos / a0, (1.0 - alpha) / a0], past: vec![[0.0; 4]; channels.max(1)] }
    }

    fn run(&mut self, sound: &[f32], out: &mut Vec<f32>) {
        out.clear();
        let channels = self.past.len();
        for (i, &x) in sound.iter().enumerate() {
            let x = if x.is_finite() { x } else { 0.0 };
            let [x1, x2, y1, y2] = self.past[i % channels];
            let y = self.b[0] * x + self.b[1] * x1 + self.b[2] * x2 - self.a[0] * y1 - self.a[1] * y2;
            self.past[i % channels] = [x, x1, y, y1];
            let loud = y * LOUDER;
            // A shout is bent, not cut off.
            out.push(if loud.abs() > 0.8 { loud.signum() * (0.8 + 0.2 * ((loud.abs() - 0.8) / 0.2).tanh()) } else { loud });
        }
    }
}

/// An open microphone. Dropping it closes it.
pub(crate) struct MicStream {
    stop: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
}

impl MicStream {
    pub(crate) fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::SeqCst);
    }
}

impl Drop for MicStream {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

/// Open the default microphone. `make` gets the sample rate and the channels and returns what is called with every piece
/// of sound; `on_error` is called once if the stream dies later (device removed).
pub(crate) fn open<M, F, E>(path: Path, make: M, on_error: E) -> Result<MicStream, String>
where
    M: FnOnce(u32, usize) -> F + Send + 'static,
    F: FnMut(&[f32]),
    E: FnOnce(String) + Send + 'static,
{
    let (stop, paused) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
    let stream = MicStream { stop: stop.clone(), paused: paused.clone() };
    let (tx, rx) = std::sync::mpsc::channel::<Result<(), String>>();
    std::thread::Builder::new()
        .name("microphone".into())
        .spawn(move || {
            use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
            let com = unsafe { CoInitializeEx(std::ptr::null(), COINIT_MULTITHREADED) }.is_ok();
            let started = tx.clone();
            let end = unsafe { run(path, make, &stop, &paused, started) };
            if let Err(e) = end {
                // Nobody waits for the first answer any more once it was given; then this is a stream that died.
                if tx.send(Err(e.clone())).is_err() && !stop.load(Ordering::SeqCst) {
                    on_error(e);
                }
            }
            if com {
                unsafe { CoUninitialize() };
            }
        })
        .map_err(|e| format!("microphone thread: {e}"))?;
    match rx.recv_timeout(std::time::Duration::from_secs(5)) {
        Ok(Ok(())) => Ok(stream),
        Ok(Err(e)) => Err(e),
        Err(_) => Err("the microphone did not open within 5 s".to_string()),
    }
}

unsafe fn run<M, F>(
    path: Path,
    make: M,
    stop: &AtomicBool,
    paused: &AtomicBool,
    started: std::sync::mpsc::Sender<Result<(), String>>,
) -> Result<(), String>
where
    M: FnOnce(u32, usize) -> F,
    F: FnMut(&[f32]),
{
    use windows::core::Interface;
    use windows::Win32::Media::Audio::*;
    use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL};
    let w = |e: windows::core::Error| e.to_string();

    let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(w)?;
    let device = devices.GetDefaultAudioEndpoint(eCapture, eConsole).map_err(w)?;
    let mut p: *mut std::ffi::c_void = std::ptr::null_mut();
    device.Activate(&IAudioClient2::IID, CLSCTX_ALL, std::ptr::null(), &mut p).map_err(w)?;
    let client: IAudioClient2 = std::mem::transmute(p);
    let (category, options) = match path {
        Path::Speech => (AudioCategory_Speech, AUDCLNT_STREAMOPTIONS_NONE),
        Path::Unfiltered => (AudioCategory_Other, AUDCLNT_STREAMOPTIONS_RAW),
    };
    client
        .SetClientProperties(&AudioClientProperties {
            cbSize: std::mem::size_of::<AudioClientProperties>() as u32,
            bIsOffload: false.into(),
            eCategory: category,
            Options: options,
        })
        .map_err(w)?;
    let format = client.GetMixFormat().map_err(w)?;
    let (rate, channels, bits, frame) =
        ((*format).nSamplesPerSec, (*format).nChannels as usize, (*format).wBitsPerSample, (*format).nBlockAlign as usize);
    // Half a second of room: a busy laptop may keep this thread waiting.
    let opened = client.Initialize(AUDCLNT_SHAREMODE_SHARED, 0, 5_000_000, 0, format, std::ptr::null());
    CoTaskMemFree(format as *const _);
    opened.map_err(w)?;
    // Windows mixes shared sound as 32-bit float; anything else is left to cpal.
    if bits != 32 || channels == 0 || frame != channels * 4 {
        return Err(format!("unexpected microphone format ({bits} bit, {channels} channels)"));
    }
    let capture: IAudioCaptureClient = client.GetService().map_err(w)?;
    client.Start().map_err(w)?;
    let mut give = make(rate, channels);
    let mut leveler = (path == Path::Unfiltered).then(|| Leveler::new(rate, channels));
    let mut leveled: Vec<f32> = Vec::new();
    let mut heard = |sound: &[f32]| match &mut leveler {
        Some(l) => {
            l.run(sound, &mut leveled);
            give(&leveled)
        }
        None => give(sound),
    };
    let _ = started.send(Ok(()));
    drop(started);

    let mut running = true;
    let mut silence: Vec<f32> = Vec::new();
    while !stop.load(Ordering::SeqCst) {
        let wanted = !paused.load(Ordering::SeqCst);
        if wanted != running {
            if wanted { client.Start() } else { client.Stop() }.map_err(w)?;
            running = wanted;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        while running && capture.GetNextPacketSize().map_err(w)? > 0 {
            let (mut data, mut frames, mut flags) = (std::ptr::null_mut::<u8>(), 0u32, 0u32);
            capture.GetBuffer(&mut data, &mut frames, &mut flags, std::ptr::null_mut(), std::ptr::null_mut()).map_err(w)?;
            let n = frames as usize * channels;
            if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                silence.resize(n, 0.0);
                heard(&silence[..n]);
            } else {
                heard(std::slice::from_raw_parts(data as *const f32, n));
            }
            capture.ReleaseBuffer(frames).map_err(w)?;
        }
    }
    let _ = client.Stop();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_unfiltered_voice_gets_louder_and_the_rumble_goes() {
        let rms = |hz: f32, loud: f32| {
            let mut l = Leveler::new(48_000, 2);
            // The second channel is silent and stays so.
            let sound: Vec<f32> = (0..48_000).flat_map(|i| [loud * (std::f32::consts::TAU * hz * i as f32 / 48_000.0).sin(), 0.0]).collect();
            let (mut all, mut out) = (Vec::new(), Vec::new());
            for piece in sound.chunks(960) {
                l.run(piece, &mut out);
                all.extend_from_slice(&out);
            }
            assert!(all.iter().skip(1).step_by(2).all(|v| *v == 0.0));
            assert!(all.iter().all(|v| v.abs() <= 1.0));
            let late: Vec<f32> = all.into_iter().step_by(2).skip(24_000).collect();
            (late.iter().map(|v| v * v).sum::<f32>() / late.len() as f32).sqrt()
        };
        let plain = 0.01 / 2f32.sqrt();
        assert!((rms(400.0, 0.01) / plain - LOUDER).abs() < 0.1, "a voice: {}", rms(400.0, 0.01) / plain);
        assert!(rms(20.0, 0.01) < plain * LOUDER * 0.06, "a fan: {}", rms(20.0, 0.01) / plain);
        assert!(rms(400.0, 0.9) < 1.0);
    }

    /// Real microphone: `cargo test --lib mic_stream -- --ignored --nocapture`. Only the loudness is kept.
    #[test]
    #[ignore]
    fn the_real_microphone_opens_both_ways_pauses_and_goes_on() {
        for path in [Path::Speech, Path::Unfiltered] {
            let seen = Arc::new(parking_lot::Mutex::new((0f64, 0usize)));
            let (s, format) = (seen.clone(), Arc::new(parking_lot::Mutex::new((0, 0))));
            let f = format.clone();
            let stream = open(
                path,
                move |rate, channels| {
                    *f.lock() = (rate, channels);
                    move |sound: &[f32]| {
                        let mut s = s.lock();
                        s.0 += sound.iter().map(|v| (*v as f64).powi(2)).sum::<f64>();
                        s.1 += sound.len();
                    }
                },
                |e| panic!("{e}"),
            )
            .unwrap();
            let wait = |ms| std::thread::sleep(std::time::Duration::from_millis(ms));
            wait(1500);
            let (sum, n) = *seen.lock();
            println!("{path:?}: {:?}, {n} samples, rms {:.6}", *format.lock(), (sum / n.max(1) as f64).sqrt());
            assert!(n > 20_000, "sound arrives");
            assert!(sum > 0.0, "and it is not zeros");
            stream.set_paused(true);
            wait(100);
            let paused_at = seen.lock().1;
            wait(400);
            assert_eq!(seen.lock().1, paused_at, "nothing while paused");
            stream.set_paused(false);
            wait(500);
            assert!(seen.lock().1 > paused_at, "and on again");
            drop(stream);
            wait(100);
            let closed_at = seen.lock().1;
            wait(300);
            assert_eq!(seen.lock().1, closed_at, "closed");
        }
    }
}
