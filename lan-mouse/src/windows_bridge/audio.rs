use super::{Apartment, Mac};
use crate::screen_state::retry_delay;
use std::{
    io,
    process::Stdio,
    thread,
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    sync::mpsc,
    time::{sleep, timeout},
};
use windows::Win32::{
    Media::Audio::*,
    System::Com::{CLSCTX_ALL, CoCreateInstance},
};

fn capture(tx: mpsc::Sender<Vec<u8>>) -> windows::core::Result<()> {
    let _com = Apartment::new()?;
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let endpoint = devices.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
        let client: IAudioClient = endpoint.Activate(CLSCTX_ALL, None)?;
        let format = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: 2,
            nSamplesPerSec: 48000,
            nAvgBytesPerSec: 192000,
            nBlockAlign: 4,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
            1_000_000,
            0,
            &format,
            None,
        )?;
        let source: IAudioCaptureClient = client.GetService()?;
        client.Start()?;
        while !tx.is_closed() {
            if source.GetNextPacketSize()? == 0 {
                thread::sleep(Duration::from_millis(5));
                continue;
            }
            let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0, 0);
            source.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
            if frames == 0 {
                continue;
            }
            let len = frames as usize * 4;
            let packet = if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                vec![0; len]
            } else {
                // Copy before releasing the WASAPI-owned buffer on this thread.
                std::slice::from_raw_parts(data, len).to_vec()
            };
            source.ReleaseBuffer(frames)?;
            // Drop excess packets rather than accumulating a delayed soundtrack.
            let _ = tx.try_send(packet);
        }
        client.Stop()
    }
}

async fn stream(mac: &Mac, offline: &mut Instant) -> io::Result<()> {
    let mut child = mac
        .ssh("exec /Applications/kvmless.app/Contents/MacOS/kvmless-player")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut ready = [0; 6];
    timeout(
        Duration::from_secs(10),
        child.stdout.take().unwrap().read_exact(&mut ready),
    )
    .await??;
    if &ready != b"ready\n" {
        return Err(io::Error::other("Mac player not ready"));
    }
    let mut pipe = child.stdin.take().unwrap();
    let (tx, mut rx) = mpsc::channel(4);
    thread::Builder::new()
        .name("kvmless-audio".into())
        .spawn(move || {
            if let Err(e) = capture(tx) {
                log::warn!("Windows playback capture unavailable: {}", e.code().0);
            }
        })?;
    log::info!("Mac player ready; forwarding Windows default output");
    loop {
        tokio::select! {
            _=child.wait()=>break,
            packet=rx.recv()=>{
                let Some(bytes)=packet else {break;};
                timeout(Duration::from_secs(2),pipe.write_all(&bytes)).await??;
                *offline=Instant::now();
            }
        }
    }
    Ok(())
}
pub async fn run(mac: Mac) {
    let mut offline = Instant::now();
    loop {
        let _ = stream(&mac, &mut offline).await;
        let seconds = retry_delay(offline.elapsed().as_secs());
        log::warn!("Speaker disconnected; retry in {seconds}s");
        sleep(Duration::from_secs(seconds)).await;
    }
}
