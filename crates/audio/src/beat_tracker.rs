//! Tempo and beat position of a live mix.
//!
//! Onset strength is measured in eight bands on its own short hop, then the
//! last few seconds are compared with themselves. A single onset can be early,
//! missing or a hi-hat; the whole window rarely agrees on the wrong tempo.

use super::fft_in_place;

const BAND_COUNT: usize = 8;
const BAND_EDGES_HZ: [f32; BAND_COUNT + 1] = [
    30.0, 120.0, 250.0, 500.0, 1_000.0, 2_000.0, 4_000.0, 8_000.0, 16_000.0,
];
const WINDOW_SECONDS: f32 = 8.0;
const MIN_WINDOW_SECONDS: f32 = 4.0;
const ESTIMATE_INTERVAL_SECONDS: f32 = 0.5;
const SCORE_MEMORY_SECONDS: f32 = 4.0;
const SILENCE_RESET_SECONDS: f32 = 4.0;
const CORRELATION_SIZE: usize = 4_096;
const SEARCH_MIN_BPM: f32 = 60.0;
const SEARCH_MAX_BPM: f32 = 200.0;
const STEPS_PER_OCTAVE: f32 = 240.0;
/// Reported tempi stay in one octave, so half- and double-time readings of the
/// same music move the lights at the same pace.
const REPORTED_MIN_BPM: f32 = 75.0;
const REPORTED_MAX_BPM: f32 = 150.0;
const PHASE_BINS: usize = 48;
/// Beat multiples that must line up, with their weight in the score.
const BEAT_MULTIPLES: [(f32, f32); 4] = [(1.0, 0.5), (2.0, 1.0), (4.0, 1.0), (8.0, 1.0)];
/// RMS below about -60 dBFS is silence, not a quiet passage.
const SILENCE_RMS: f32 = 0.001;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeatEstimate {
    pub bpm: f32,
    /// 0 to 1: how strongly the window repeats at this tempo.
    pub confidence: f32,
    /// 0 to 1 position inside the current beat, at the last pushed sample.
    pub beat_phase: f32,
}

#[derive(Debug, Clone)]
pub struct BeatTracker {
    sample_rate: f32,
    fft_size: usize,
    hop_size: usize,
    sample_ring: Vec<f32>,
    write_index: usize,
    collected: usize,
    since_hop: usize,
    total_samples: u64,
    last_sound_sample: Option<u64>,
    hann: Vec<f32>,
    scale: f32,
    real: Vec<f32>,
    imaginary: Vec<f32>,
    band_for_bin: Vec<u8>,
    previous_bands: [f32; BAND_COUNT],
    /// Oldest first once full; `history_len` hops are valid.
    history: Vec<[f32; BAND_COUNT]>,
    history_index: usize,
    history_len: usize,
    hops_since_estimate: usize,
    last_hop_sample: u64,
    tempi: Vec<f32>,
    scores: Option<Vec<f32>>,
    correlation_real: Vec<f32>,
    correlation_imaginary: Vec<f32>,
    /// Tempo, confidence and the sample position of one beat.
    locked: Option<(f32, f32, f64)>,
}

impl BeatTracker {
    pub fn new(sample_rate: u32) -> Self {
        let rate = sample_rate.max(1) as f32;
        let fft_size = ((rate / 47.0) as usize)
            .next_power_of_two()
            .clamp(256, 8_192);
        // 1,024 samples at 44.1 and 48 kHz, scaled up for higher rates.
        let hop_size = fft_size / 2;
        let hann = (0..fft_size)
            .map(|index| {
                0.5 - 0.5 * (std::f32::consts::TAU * index as f32 / (fft_size - 1) as f32).cos()
            })
            .collect::<Vec<_>>();
        let scale = 2.0 / hann.iter().sum::<f32>();
        let band_for_bin = (0..=fft_size / 2)
            .map(|bin| {
                let frequency = bin as f32 * rate / fft_size as f32;
                (0..BAND_COUNT)
                    .find(|band| {
                        (BAND_EDGES_HZ[*band]..BAND_EDGES_HZ[band + 1]).contains(&frequency)
                    })
                    .map_or(u8::MAX, |band| band as u8)
            })
            .collect();
        let octaves = (SEARCH_MAX_BPM / SEARCH_MIN_BPM).log2();
        let tempi = (0..=(octaves * STEPS_PER_OCTAVE) as usize)
            .map(|step| SEARCH_MIN_BPM * (step as f32 / STEPS_PER_OCTAVE).exp2())
            .collect();
        let window_hops =
            ((WINDOW_SECONDS * rate / hop_size as f32) as usize).clamp(16, CORRELATION_SIZE / 2);
        Self {
            sample_rate: rate,
            fft_size,
            hop_size,
            sample_ring: vec![0.0; fft_size],
            write_index: 0,
            collected: 0,
            since_hop: 0,
            total_samples: 0,
            last_sound_sample: None,
            hann,
            scale,
            real: vec![0.0; fft_size],
            imaginary: vec![0.0; fft_size],
            band_for_bin,
            previous_bands: [0.0; BAND_COUNT],
            history: vec![[0.0; BAND_COUNT]; window_hops],
            history_index: 0,
            history_len: 0,
            hops_since_estimate: 0,
            last_hop_sample: 0,
            tempi,
            scores: None,
            correlation_real: vec![0.0; CORRELATION_SIZE],
            correlation_imaginary: vec![0.0; CORRELATION_SIZE],
            locked: None,
        }
    }

    pub fn reset(&mut self) {
        self.sample_ring.fill(0.0);
        self.write_index = 0;
        self.collected = 0;
        self.since_hop = 0;
        self.total_samples = 0;
        self.last_sound_sample = None;
        self.forget_rhythm();
    }

    fn forget_rhythm(&mut self) {
        self.previous_bands = [0.0; BAND_COUNT];
        self.history_index = 0;
        self.history_len = 0;
        self.hops_since_estimate = 0;
        self.scores = None;
        self.locked = None;
    }

    pub fn push_sample(&mut self, sample: f32) {
        self.sample_ring[self.write_index] = if sample.is_finite() { sample } else { 0.0 };
        self.write_index = (self.write_index + 1) % self.fft_size;
        self.total_samples = self.total_samples.saturating_add(1);
        self.collected = (self.collected + 1).min(self.fft_size);
        self.since_hop += 1;
        if self.collected == self.fft_size && self.since_hop >= self.hop_size {
            self.since_hop = 0;
            self.analyze_hop();
        }
    }

    pub fn estimate(&self) -> Option<BeatEstimate> {
        let (bpm, confidence, beat_sample) = self.locked?;
        let beats = (self.total_samples as f64 - beat_sample) * f64::from(bpm)
            / (60.0 * f64::from(self.sample_rate));
        Some(BeatEstimate {
            bpm,
            confidence,
            beat_phase: beats.rem_euclid(1.0) as f32,
        })
    }

    fn analyze_hop(&mut self) {
        let mut sum_squares = 0.0;
        for index in 0..self.fft_size {
            let sample = self.sample_ring[(self.write_index + index) % self.fft_size];
            sum_squares += sample * sample;
            self.real[index] = sample * self.hann[index];
            self.imaginary[index] = 0.0;
        }
        if (sum_squares / self.fft_size as f32).sqrt() >= SILENCE_RMS {
            self.last_sound_sample = Some(self.total_samples);
        } else if self.last_sound_sample.is_none_or(|sample| {
            self.total_samples.saturating_sub(sample) as f32 / self.sample_rate
                >= SILENCE_RESET_SECONDS
        }) {
            self.forget_rhythm();
            return;
        }

        fft_in_place(&mut self.real, &mut self.imaginary);
        let mut power = [0.0_f32; BAND_COUNT];
        for (bin, band) in self.band_for_bin.iter().enumerate() {
            if *band != u8::MAX {
                power[*band as usize] +=
                    self.real[bin] * self.real[bin] + self.imaginary[bin] * self.imaginary[bin];
            }
        }
        let mut rise = [0.0_f32; BAND_COUNT];
        for band in 0..BAND_COUNT {
            let level = (300.0 * power[band].sqrt() * self.scale).ln_1p();
            rise[band] = (level - self.previous_bands[band]).max(0.0);
            self.previous_bands[band] = level;
        }
        self.history[self.history_index] = rise;
        self.history_index = (self.history_index + 1) % self.history.len();
        self.history_len = (self.history_len + 1).min(self.history.len());
        self.last_hop_sample = self.total_samples;

        self.hops_since_estimate += 1;
        let hops_per_second = self.sample_rate / self.hop_size as f32;
        if self.hops_since_estimate as f32 >= ESTIMATE_INTERVAL_SECONDS * hops_per_second {
            self.hops_since_estimate = 0;
            if self.history_len as f32 >= MIN_WINDOW_SECONDS * hops_per_second {
                self.update_estimate(hops_per_second);
            }
        }
    }

    /// Onset strength of the window, oldest first, each band scaled to the
    /// same loudness.
    fn onset_strength(&self) -> Vec<f32> {
        let len = self.history_len;
        let start = (self.history_index + self.history.len() - len) % self.history.len();
        let at = |index: usize| &self.history[(start + index) % self.history.len()];
        let mut weights = [0.0_f32; BAND_COUNT];
        for index in 0..len {
            for (weight, value) in weights.iter_mut().zip(at(index)) {
                *weight += value * value;
            }
        }
        for weight in &mut weights {
            *weight = 1.0 / ((*weight / len as f32).sqrt() + 1.0e-3);
        }
        (0..len)
            .map(|index| at(index).iter().zip(&weights).map(|(v, w)| v * w).sum())
            .collect()
    }

    fn update_estimate(&mut self, hops_per_second: f32) {
        let onsets = self.onset_strength();
        let len = onsets.len();
        // Remove the local average so sustained parts do not count as rhythm.
        let half = (hops_per_second * 0.25) as usize;
        let mut prefix = Vec::with_capacity(len + 1);
        prefix.push(0.0_f32);
        for value in &onsets {
            prefix.push(prefix[prefix.len() - 1] + value);
        }
        let mut pulses = (0..len)
            .map(|index| {
                let from = index.saturating_sub(half);
                let to = (index + half + 1).min(len);
                (onsets[index] - (prefix[to] - prefix[from]) / (to - from) as f32).max(0.0)
            })
            .collect::<Vec<_>>();
        let mean = pulses.iter().sum::<f32>() / len as f32;
        for value in &mut pulses {
            *value -= mean;
        }

        self.correlation_real.fill(0.0);
        self.correlation_imaginary.fill(0.0);
        self.correlation_real[..len].copy_from_slice(&pulses);
        fft_in_place(&mut self.correlation_real, &mut self.correlation_imaginary);
        for (real, imaginary) in self
            .correlation_real
            .iter_mut()
            .zip(&mut self.correlation_imaginary)
        {
            *real = *real * *real + *imaginary * *imaginary;
            *imaginary = 0.0;
        }
        // The spectrum's magnitude at each tempo, before it is turned back
        // into a correlation. The power spectrum is real and even, so a
        // second forward transform is its inverse up to scale.
        let spectrum = self.correlation_real[..CORRELATION_SIZE / 2]
            .iter()
            .map(|power| power.sqrt())
            .collect::<Vec<_>>();
        fft_in_place(&mut self.correlation_real, &mut self.correlation_imaginary);
        let zero_lag = self.correlation_real[0];
        if zero_lag.partial_cmp(&1.0e-6) != Some(std::cmp::Ordering::Greater) {
            return;
        }
        let correlation = |lag: f32| {
            let below = lag.floor() as usize;
            if below + 1 >= len {
                return 0.0;
            }
            let value = |index: usize| {
                self.correlation_real[index] / zero_lag * len as f32
                    / (len - index).max(len * 3 / 10) as f32
            };
            let part = lag.fract();
            value(below) * (1.0 - part) + value(below + 1) * part
        };
        let magnitude = |bpm: f32| {
            let position = bpm / 60.0 * CORRELATION_SIZE as f32 / hops_per_second;
            let below = (position as usize).min(spectrum.len() - 2);
            let part = (position - below as f32).clamp(0.0, 1.0);
            spectrum[below] * (1.0 - part) + spectrum[below + 1] * part
        };
        let weight_sum = BEAT_MULTIPLES.iter().map(|(_, weight)| weight).sum::<f32>();
        let raw = self
            .tempi
            .iter()
            .map(|bpm| {
                let beat = 60.0 / bpm * hops_per_second;
                let sum = BEAT_MULTIPLES
                    .iter()
                    .map(|(multiple, weight)| weight * correlation(beat * multiple))
                    .sum::<f32>();
                (sum / weight_sum).max(0.0)
            })
            .collect::<Vec<_>>();
        let strengths = self
            .tempi
            .iter()
            .map(|bpm| magnitude(*bpm) + 0.5 * magnitude(bpm * 2.0))
            .collect::<Vec<_>>();
        let strongest = strengths.iter().copied().fold(f32::EPSILON, f32::max);
        let mut fresh = raw
            .iter()
            .zip(&strengths)
            .map(|(score, strength)| score * (strength / strongest).sqrt())
            .collect::<Vec<_>>();
        let best = fresh.iter().copied().fold(0.0, f32::max);
        if best <= 0.0 {
            return;
        }
        for score in &mut fresh {
            *score /= best;
        }
        let keep = (-ESTIMATE_INTERVAL_SECONDS / SCORE_MEMORY_SECONDS).exp();
        let scores = match self.scores.take() {
            Some(mut scores) => {
                for (score, fresh) in scores.iter_mut().zip(&fresh) {
                    *score = *score * keep + fresh * (1.0 - keep);
                }
                scores
            }
            None => fresh,
        };
        let weighted = |index: usize| {
            let octaves = (self.tempi[index] / 125.0).log2() / 0.9;
            scores[index] * (-0.5 * octaves * octaves).exp()
        };
        let peak = (0..scores.len())
            .max_by(|left, right| weighted(*left).total_cmp(&weighted(*right)))
            .unwrap_or(0);
        let refined = if peak > 0 && peak + 1 < scores.len() {
            let (before, at, after) = (weighted(peak - 1), weighted(peak), weighted(peak + 1));
            let curve = before - 2.0 * at + after;
            let shift = if curve < -f32::EPSILON {
                (0.5 * (before - after) / curve).clamp(-0.5, 0.5)
            } else {
                0.0
            };
            self.tempi[peak] * (shift / STEPS_PER_OCTAVE).exp2()
        } else {
            self.tempi[peak]
        };
        // Half and double time of the same pulse count as agreement.
        let confidence = (raw[peak] * scores[peak] * 1.6).clamp(0.0, 1.0);
        self.scores = Some(scores);

        let mut bpm = refined;
        while bpm >= REPORTED_MAX_BPM {
            bpm *= 0.5;
        }
        while bpm < REPORTED_MIN_BPM {
            bpm *= 2.0;
        }
        // Small corrections glide; a different tempo is taken as it is.
        let previous = self.locked;
        if let Some((locked_bpm, _, _)) = previous {
            if (bpm / locked_bpm - 1.0).abs() < 0.03 {
                bpm = locked_bpm * 0.7 + bpm * 0.3;
            }
        }
        let beat_sample = self.locate_beat(&pulses, bpm, hops_per_second, previous);
        self.locked = Some((bpm, confidence, beat_sample));
    }

    /// Sample position of the latest beat: the window folded over one beat.
    fn locate_beat(
        &self,
        pulses: &[f32],
        bpm: f32,
        hops_per_second: f32,
        previous: Option<(f32, f32, f64)>,
    ) -> f64 {
        let beat_hops = 60.0 / bpm * hops_per_second;
        let len = pulses.len();
        let mut bins = [0.0_f32; PHASE_BINS];
        for (index, pulse) in pulses.iter().enumerate() {
            let age = (len - 1 - index) as f32;
            let bin = ((age / beat_hops).fract() * PHASE_BINS as f32) as usize % PHASE_BINS;
            bins[bin] += pulse.max(0.0) * (-age / (len as f32 * 0.7)).exp();
        }
        let smoothed = |bin: usize| {
            let at = |offset: usize| bins[(bin + PHASE_BINS + offset - 2) % PHASE_BINS];
            0.25 * at(0) + 0.75 * at(1) + at(2) + 0.75 * at(3) + 0.25 * at(4)
        };
        let strongest = |from: usize, count: usize| {
            (from..from + count)
                .map(|bin| bin % PHASE_BINS)
                .max_by(|left, right| smoothed(*left).total_cmp(&smoothed(*right)))
                .unwrap_or(0)
        };
        let samples_per_beat = f64::from(60.0 / bpm * self.sample_rate);
        // An onset is loudest about half a window before the hop that saw it.
        let window_end = self.last_hop_sample as f64 - self.fft_size as f64 / 2.0;
        let mut bin = strongest(0, PHASE_BINS);
        if let Some((locked_bpm, _, beat_sample)) = previous {
            if (bpm / locked_bpm - 1.0).abs() < 0.03 {
                // Keep counting on the same side of the beat unless the
                // off-beat has clearly become the stronger one.
                let age = ((window_end - beat_sample) / samples_per_beat).rem_euclid(1.0);
                let kept_bin = (age * PHASE_BINS as f64) as usize % PHASE_BINS;
                let near = strongest(kept_bin + PHASE_BINS - 4, 9);
                if smoothed(near) >= 0.7 * smoothed(bin) {
                    bin = near;
                }
            }
        }
        let age_beats = (bin as f64 + 0.5) / PHASE_BINS as f64;
        window_end - age_beats * samples_per_beat
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    /// Kick on every beat, snare on two and four, a hat on every eighth.
    fn drum_loop(rate: u32, bpm: f32, seconds: f32, first_beat: f32) -> Vec<f32> {
        let mut noise = 0x1234_5678_u32;
        let beat = 60.0 / bpm;
        (0..(rate as f32 * seconds) as usize)
            .map(|index| {
                noise ^= noise << 13;
                noise ^= noise >> 17;
                noise ^= noise << 5;
                let white = noise as f32 / u32::MAX as f32 * 2.0 - 1.0;
                let time = index as f32 / rate as f32 - first_beat;
                if time < 0.0 {
                    return 0.0;
                }
                let in_beat = time % beat;
                let kick = (std::f32::consts::TAU * 60.0 * in_beat).sin() * (-in_beat * 18.0).exp();
                let snare = if (time / beat) as u32 % 2 == 1 {
                    white * (-in_beat * 25.0).exp()
                } else {
                    0.0
                };
                let hat = white * (-(time % (beat / 2.0)) * 60.0).exp();
                0.5 * kick + 0.25 * snare + 0.08 * hat
            })
            .collect()
    }

    fn track(rate: u32, samples: &[f32]) -> BeatTracker {
        let mut tracker = BeatTracker::new(rate);
        for sample in samples {
            tracker.push_sample(*sample);
        }
        tracker
    }

    #[test]
    fn a_drum_loop_gives_its_tempo_and_beat_position() {
        for (rate, bpm) in [(RATE, 86.0_f32), (RATE, 127.0), (44_100, 132.0), (96_000, 100.0)] {
            let seconds = 12.0;
            let estimate = track(rate, &drum_loop(rate, bpm, seconds, 0.3))
                .estimate()
                .unwrap();
            assert!((estimate.bpm / bpm - 1.0).abs() < 0.01, "{bpm}: {estimate:?}");
            assert!(estimate.confidence > 0.5, "{bpm}: {estimate:?}");
            let expected = ((seconds - 0.3) * bpm / 60.0).rem_euclid(1.0);
            let error = (estimate.beat_phase - expected + 0.5).rem_euclid(1.0) - 0.5;
            assert!(error.abs() * 60.0 / bpm < 0.03, "{bpm}: off by {error} beats");
        }
    }

    #[test]
    fn half_and_double_time_are_reported_in_one_octave() {
        for (bpm, reported) in [(180.0, 90.0), (65.0, 130.0)] {
            let estimate = track(RATE, &drum_loop(RATE, bpm, 12.0, 0.0))
                .estimate()
                .unwrap();
            assert!((estimate.bpm / reported - 1.0).abs() < 0.015, "{estimate:?}");
        }
    }

    #[test]
    fn a_tempo_change_is_followed() {
        let mut samples = drum_loop(RATE, 90.0, 12.0, 0.0);
        samples.extend(drum_loop(RATE, 128.0, 16.0, 0.0));
        let estimate = track(RATE, &samples).estimate().unwrap();
        assert!((estimate.bpm - 128.0).abs() < 1.5, "{estimate:?}");
    }

    #[test]
    fn silence_and_a_steady_tone_have_no_confident_tempo() {
        let mut samples = drum_loop(RATE, 120.0, 10.0, 0.0);
        samples.extend(vec![0.0; RATE as usize * 5]);
        assert_eq!(track(RATE, &samples).estimate(), None);

        let tone = (0..RATE * 10)
            .map(|index| 0.3 * (index as f32 * 440.0 * std::f32::consts::TAU / RATE as f32).sin())
            .collect::<Vec<_>>();
        assert!(track(RATE, &tone)
            .estimate()
            .is_none_or(|estimate| estimate.confidence < 0.35));
    }

    /// Reads mono 32-bit float files named `<bpm>_<anything>.f32` at 48 kHz
    /// from a folder outside the repository.
    #[test]
    #[ignore = "needs SYNDOCAL_BEAT_TRACKER_SONGS"]
    fn real_songs_keep_their_tempo() {
        let folder = std::env::var("SYNDOCAL_BEAT_TRACKER_SONGS").unwrap();
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_stem().unwrap().to_string_lossy().to_string();
            let Some(expected) = name.split('_').next().and_then(|v| v.parse::<f32>().ok()) else {
                continue;
            };
            let bytes = std::fs::read(&path).unwrap();
            let mut tracker = BeatTracker::new(RATE);
            let (mut good, mut sure, mut sure_good, mut total) = (0, 0, 0, 0);
            for (index, chunk) in bytes.chunks_exact(4).enumerate() {
                tracker.push_sample(f32::from_le_bytes(chunk.try_into().unwrap()));
                if index % (RATE as usize / 2) == 0 && index > RATE as usize * 6 {
                    let Some(estimate) = tracker.estimate() else {
                        continue;
                    };
                    let right = (estimate.bpm / expected - 1.0).abs() < 0.015;
                    total += 1;
                    good += u32::from(right);
                    sure += u32::from(estimate.confidence >= 0.4);
                    sure_good += u32::from(right && estimate.confidence >= 0.4);
                }
            }
            println!("{name}: right {good}/{total}, confident {sure}, confident and right {sure_good}");
            assert!(good * 100 >= total * 85, "{name}");
        }
    }
}
