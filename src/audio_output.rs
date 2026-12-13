//! Keeps an audio output stream running. A supervisor thread picks the chosen device
//! (or the system default), rebuilds the stream when the device disappears or reports an
//! error, and switches back once the chosen device returns. Every new stream gets a fresh
//! `PadSynth`, which picks up the current target and fades the sounding key back in.

use std::panic::{self, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, PoisonError, TryLockError};
use std::thread;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, I24, SampleFormat, SizedSample, StreamConfig};

use crate::RepaintRequest;
use crate::controller::{AudioProblem, AudioStatus, SharedController, SharedSynthTarget, lock_controller};
use crate::synth::{PadSynth, SynthTarget};

const SUPERVISOR_INTERVAL: Duration = Duration::from_millis(500);
const DEVICE_SCAN_INTERVAL: Duration = Duration::from_secs(2);
const RETRY_INTERVAL: Duration = Duration::from_secs(1);
const RENDER_CHUNK_FRAMES: usize = 1024;

struct RunningStream {
    /// Dropping the stream stops it, so it is only kept here.
    _stream: cpal::Stream,
    device_name: String,
    has_failed: Arc<AtomicBool>,
}

pub fn spawn_audio_supervisor(
    controller: SharedController,
    synth_target: SharedSynthTarget,
    repaint_request: RepaintRequest,
) {
    thread::Builder::new()
        .name("audio-supervisor".to_string())
        .spawn(move || supervise_audio_output(&controller, &synth_target, &repaint_request))
        .expect("the audio supervisor thread could not be started");
}

fn supervise_audio_output(
    controller: &SharedController,
    synth_target: &SharedSynthTarget,
    repaint_request: &RepaintRequest,
) {
    let audio_host = cpal::default_host();
    let mut running_stream: Option<RunningStream> = None;
    let mut output_device_names: Vec<String> = Vec::new();
    let mut default_device_name: Option<String> = None;
    let mut last_device_scan: Option<Instant> = None;
    let mut last_start_attempt: Option<Instant> = None;
    let mut start_problem: Option<AudioProblem> = None;

    loop {
        if last_device_scan.is_none_or(|scanned_at| scanned_at.elapsed() >= DEVICE_SCAN_INTERVAL) {
            output_device_names = list_output_device_names(&audio_host);
            default_device_name = audio_host.default_output_device().and_then(|device| device_name(&device));
            last_device_scan = Some(Instant::now());
        }

        let chosen_device_name = lock_controller(controller).settings().audio_output_name.clone();
        // While the chosen device is unplugged, play through the system default.
        let wanted_device_name = chosen_device_name
            .filter(|chosen_name| output_device_names.contains(chosen_name))
            .or_else(|| default_device_name.clone());

        let has_stream_failed =
            running_stream.as_ref().is_some_and(|current_stream| current_stream.has_failed.load(Ordering::Relaxed));
        let is_on_wrong_device = running_stream
            .as_ref()
            .is_some_and(|current_stream| Some(&current_stream.device_name) != wanted_device_name.as_ref());
        if has_stream_failed || is_on_wrong_device {
            running_stream = None;
            // A failed device often shows up differently in the next scan.
            last_device_scan = None;
        }

        let may_retry = last_start_attempt.is_none_or(|attempted_at| attempted_at.elapsed() >= RETRY_INTERVAL);
        if running_stream.is_none() && may_retry {
            last_start_attempt = Some(Instant::now());
            match wanted_device_name.as_deref().map(|device_name| start_stream(&audio_host, device_name, synth_target))
            {
                Some(Ok((started_stream, stream_status))) => {
                    running_stream = Some(started_stream);
                    start_problem = None;
                    publish_status(controller, repaint_request, stream_status, &output_device_names);
                }
                Some(Err(stream_problem)) => start_problem = Some(stream_problem),
                None => start_problem = Some(AudioProblem::NoOutputDevice),
            }
        }

        if running_stream.is_none() {
            let failed_status = AudioStatus { device_name: None, sample_rate: 0, problem: start_problem.clone() };
            publish_status(controller, repaint_request, failed_status, &output_device_names);
        } else {
            let current_status = lock_controller(controller).audio_status().clone();
            publish_status(controller, repaint_request, current_status, &output_device_names);
        }

        thread::sleep(SUPERVISOR_INTERVAL);
    }
}

fn publish_status(
    controller: &SharedController,
    repaint_request: &RepaintRequest,
    audio_status: AudioStatus,
    output_device_names: &[String],
) {
    let has_changed = lock_controller(controller).update_audio_state(audio_status, output_device_names.to_vec());
    if has_changed {
        repaint_request();
    }
}

fn device_name(device: &cpal::Device) -> Option<String> {
    device.description().ok().map(|device_description| device_description.name().to_string())
}

fn list_output_device_names(audio_host: &cpal::Host) -> Vec<String> {
    audio_host
        .output_devices()
        .map(|output_devices| output_devices.filter_map(|device| device_name(&device)).collect())
        .unwrap_or_default()
}

fn start_stream(
    audio_host: &cpal::Host,
    wanted_device_name: &str,
    synth_target: &SharedSynthTarget,
) -> Result<(RunningStream, AudioStatus), AudioProblem> {
    let device_error = |error_details: String| AudioProblem::DeviceError {
        device_name: wanted_device_name.to_string(),
        details: error_details,
    };
    let output_device = audio_host
        .output_devices()
        .map_err(|devices_error| device_error(devices_error.to_string()))?
        .find(|device| device_name(device).as_deref() == Some(wanted_device_name))
        .ok_or_else(|| AudioProblem::DeviceNotFound { device_name: wanted_device_name.to_string() })?;
    let supported_config =
        output_device.default_output_config().map_err(|config_error| device_error(config_error.to_string()))?;
    let stream_config = supported_config.config();
    let has_failed = Arc::new(AtomicBool::new(false));

    let built_stream = match supported_config.sample_format() {
        SampleFormat::F32 => build_stream::<f32>(&output_device, &stream_config, synth_target, &has_failed),
        SampleFormat::F64 => build_stream::<f64>(&output_device, &stream_config, synth_target, &has_failed),
        SampleFormat::I16 => build_stream::<i16>(&output_device, &stream_config, synth_target, &has_failed),
        SampleFormat::I24 => build_stream::<I24>(&output_device, &stream_config, synth_target, &has_failed),
        SampleFormat::I32 => build_stream::<i32>(&output_device, &stream_config, synth_target, &has_failed),
        SampleFormat::U16 => build_stream::<u16>(&output_device, &stream_config, synth_target, &has_failed),
        unsupported_format => {
            return Err(AudioProblem::UnsupportedSampleFormat {
                device_name: wanted_device_name.to_string(),
                sample_format: unsupported_format.to_string(),
            });
        }
    }
    .map_err(|stream_error| device_error(stream_error.to_string()))?;
    built_stream.play().map_err(|play_error| device_error(play_error.to_string()))?;

    let audio_status = AudioStatus {
        device_name: Some(wanted_device_name.to_string()),
        sample_rate: stream_config.sample_rate,
        problem: None,
    };
    let running_stream =
        RunningStream { _stream: built_stream, device_name: wanted_device_name.to_string(), has_failed };
    Ok((running_stream, audio_status))
}

fn build_stream<SampleType>(
    output_device: &cpal::Device,
    stream_config: &StreamConfig,
    synth_target: &SharedSynthTarget,
    has_failed: &Arc<AtomicBool>,
) -> Result<cpal::Stream, cpal::Error>
where
    SampleType: SizedSample + FromSample<f32>,
{
    let channel_count = usize::from(stream_config.channels);
    let mut pad_synth = PadSynth::new(stream_config.sample_rate as f32);
    let mut left_buffer = vec![0.0f32; RENDER_CHUNK_FRAMES];
    let mut right_buffer = vec![0.0f32; RENDER_CHUNK_FRAMES];
    let mut has_panicked = false;
    let target_for_callback = synth_target.clone();
    let failure_flag_for_callback = has_failed.clone();
    let failure_flag_for_errors = has_failed.clone();

    output_device.build_output_stream::<SampleType, _, _>(
        *stream_config,
        move |output_samples: &mut [SampleType], _callback_info: &cpal::OutputCallbackInfo| {
            if has_panicked {
                output_samples.fill(SampleType::EQUILIBRIUM);
                return;
            }
            // A bug in the synth must cost one silent buffer, not the whole app:
            // the supervisor sees the flag and starts a fresh stream.
            let render_outcome = panic::catch_unwind(AssertUnwindSafe(|| {
                if let Some(current_target) = read_synth_target(&target_for_callback) {
                    pad_synth.apply_target(&current_target);
                }
                write_interleaved(&mut pad_synth, output_samples, channel_count, &mut left_buffer, &mut right_buffer);
            }));
            if render_outcome.is_err() {
                has_panicked = true;
                output_samples.fill(SampleType::EQUILIBRIUM);
                failure_flag_for_callback.store(true, Ordering::Relaxed);
            }
        },
        move |_stream_error| failure_flag_for_errors.store(true, Ordering::Relaxed),
        None,
    )
}

/// Never waits: if the controller is writing right now, the previous target is used for one more buffer.
fn read_synth_target(synth_target: &SharedSynthTarget) -> Option<SynthTarget> {
    match synth_target.try_lock() {
        Ok(target_guard) => Some(*target_guard),
        Err(TryLockError::Poisoned(poisoned_guard)) => Some(*PoisonError::into_inner(poisoned_guard)),
        Err(TryLockError::WouldBlock) => None,
    }
}

fn write_interleaved<SampleType>(
    pad_synth: &mut PadSynth,
    output_samples: &mut [SampleType],
    channel_count: usize,
    left_buffer: &mut [f32],
    right_buffer: &mut [f32],
) where
    SampleType: SizedSample + FromSample<f32>,
{
    if channel_count == 0 {
        return;
    }
    for output_chunk in output_samples.chunks_mut(RENDER_CHUNK_FRAMES * channel_count) {
        let frame_count = output_chunk.len() / channel_count;
        pad_synth.render(&mut left_buffer[..frame_count], &mut right_buffer[..frame_count]);
        for (frame_index, output_frame) in output_chunk.chunks_exact_mut(channel_count).enumerate() {
            let left_sample = left_buffer[frame_index];
            let right_sample = right_buffer[frame_index];
            if channel_count == 1 {
                output_frame[0] = SampleType::from_sample((left_sample + right_sample) * 0.5);
            } else {
                output_frame[0] = SampleType::from_sample(left_sample);
                output_frame[1] = SampleType::from_sample(right_sample);
                output_frame[2..].fill(SampleType::EQUILIBRIUM);
            }
        }
    }
}
