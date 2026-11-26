use serde::Serialize;
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const MAX_BASELINES: usize = 4096;

#[derive(Debug, Clone)]
pub struct GuardConfig {
    /// Files per second above which behaviour is considered abnormal.
    pub max_files_per_second: usize,
    /// Sliding window used for rate measurement.
    pub window: Duration,
    /// Entropy (bits/byte, max 8) above which content looks encrypted.
    pub entropy_ceiling: f64,
    /// Sudden entropy jump compared with the previous version of a file.
    pub entropy_jump: f64,
    /// Files smaller than this are counted for rate but not judged by entropy.
    pub min_entropy_sample: usize,
}

impl Default for GuardConfig {
    fn default() -> Self {
        Self {
            max_files_per_second: 10,
            window: Duration::from_secs(2),
            entropy_ceiling: 7.4,
            entropy_jump: 1.5,
            min_entropy_sample: 256,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ThreatSignal {
    pub files_modified: usize,
    pub average_entropy: f64,
    pub detail: String,
}

struct Observation {
    at: Instant,
    path: PathBuf,
    entropy: f64,
}

/// Behavioural guard: keeps a sliding window of recently touched files and
/// compares their Shannon entropy with the previous version of each file.
/// A burst of high-entropy rewrites is the signature of a ransomware attack.
pub struct Guard {
    config: GuardConfig,
    observations: VecDeque<Observation>,
    baselines: HashMap<PathBuf, f64>,
    emergency: bool,
}

impl Guard {
    pub fn new(config: GuardConfig) -> Self {
        Self {
            config,
            observations: VecDeque::new(),
            baselines: HashMap::new(),
            emergency: false,
        }
    }

    pub fn reset(&mut self) {
        self.observations.clear();
        self.baselines.clear();
        self.emergency = false;
    }

    pub fn is_emergency(&self) -> bool {
        self.emergency
    }

    pub fn clear_emergency(&mut self) {
        self.reset();
    }

    /// Records a file modification and returns a threat signal when the
    /// behaviour looks like an attack. Once triggered the guard stays in
    /// emergency mode until it is cleared.
    pub fn observe(&mut self, path: &Path, data: &[u8]) -> Option<ThreatSignal> {
        if self.emergency {
            return None;
        }

        let now = Instant::now();
        let entropy = shannon_entropy(data);
        let baseline = self.baselines.insert(path.to_path_buf(), entropy);

        self.observations.push_back(Observation {
            at: now,
            path: path.to_path_buf(),
            entropy,
        });
        while let Some(front) = self.observations.front() {
            if now.duration_since(front.at) > self.config.window {
                self.observations.pop_front();
            } else {
                break;
            }
        }

        if self.baselines.len() > MAX_BASELINES {
            self.baselines.clear();
        }

        let window_secs = self.config.window.as_secs_f64().max(0.25);
        let rate = self.observations.len() as f64 / window_secs;
        let jump = baseline.map(|previous| entropy - previous).unwrap_or(0.0);
        let high_entropy =
            data.len() >= self.config.min_entropy_sample && entropy >= self.config.entropy_ceiling;
        // A file that was readable text and is suddenly full of random bytes is
        // the clearest single-file ransomware signature we can observe.
        let sudden_encryption = high_entropy && jump >= self.config.entropy_jump;
        let rate_exceeded = rate > self.config.max_files_per_second as f64;

        if !sudden_encryption && !rate_exceeded {
            return None;
        }

        let sampled: Vec<&Observation> = self
            .observations
            .iter()
            .filter(|obs| {
                obs.entropy > 0.0
                    && std::fs::metadata(&obs.path)
                        .map(|m| m.len() as usize >= self.config.min_entropy_sample)
                        .unwrap_or(false)
            })
            .collect();

        let average_entropy = if sampled.is_empty() {
            0.0
        } else {
            sampled.iter().map(|obs| obs.entropy).sum::<f64>() / sampled.len() as f64
        };

        let average_suspicious =
            !sampled.is_empty() && average_entropy >= self.config.entropy_ceiling;

        if !sudden_encryption && !(rate_exceeded && (high_entropy || average_suspicious)) {
            return None;
        }

        self.emergency = true;
        let reason = if sudden_encryption {
            "sudden entropy jump in a single file"
        } else {
            "burst of high-entropy writes"
        };
        Some(ThreatSignal {
            files_modified: self.observations.len(),
            average_entropy,
            detail: format!(
                "{reason}: {:.1} files/second touched, average entropy {:.2} bits/byte (encrypted data looks like this)",
                rate, average_entropy
            ),
        })
    }
}

/// Shannon entropy in bits per byte, 0.0 (empty / uniform) .. 8.0 (random).
pub fn shannon_entropy(data: &[u8]) -> f64 {
    if data.is_empty() {
        return 0.0;
    }
    let mut counts = [0usize; 256];
    for byte in data {
        counts[*byte as usize] += 1;
    }
    let len = data.len() as f64;
    let mut entropy = 0.0;
    for count in counts {
        if count > 0 {
            let p = count as f64 / len;
            entropy -= p * p.log2();
        }
    }
    entropy
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entropy_is_low_for_repetitive_data_and_high_for_random_data() {
        assert!(shannon_entropy(&[b'a'; 4096]) < 0.5);
        let random: Vec<u8> = (0..4096u32)
            .map(|i| (i.wrapping_mul(2654435761) % 256) as u8)
            .collect();
        assert!(shannon_entropy(&random) > 7.0);
    }

    #[test]
    fn a_sudden_entropy_jump_triggers_on_a_single_file() {
        let mut guard = Guard::new(GuardConfig::default());
        let path = PathBuf::from("C:/Users/test/notes.txt");

        // A normal text save is not a threat.
        assert!(guard.observe(&path, &[b'a'; 4096]).is_none());

        // The same file is rewritten with random-looking bytes.
        let encrypted: Vec<u8> = (0..4096u32)
            .map(|i| (i.wrapping_mul(2654435761) % 256) as u8)
            .collect();
        let signal = guard.observe(&path, &encrypted);
        assert!(signal.is_some());
        assert!(guard.is_emergency());
    }

    #[test]
    fn a_burst_of_encrypted_writes_triggers_emergency() {
        let mut guard = Guard::new(GuardConfig::default());
        let encrypted: Vec<u8> = (0..2048u32)
            .map(|i| (i.wrapping_mul(2246822519) % 256) as u8)
            .collect();
        for index in 0..40 {
            let path = PathBuf::from(format!("C:/Users/test/file-{index}.docx"));
            if guard.observe(&path, &encrypted).is_some() {
                assert!(guard.is_emergency());
                return;
            }
        }
        panic!("the guard did not detect the simulated attack burst");
    }
}
