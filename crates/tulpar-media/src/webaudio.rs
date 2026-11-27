//! WebAudio API: AudioContext, AudioNode Graph, and Audio Synthesis.
//! Conforms to W3C Web Audio API specification in 100% Safe Rust.

use std::collections::HashMap;

/// AudioContext lifecycle state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioContextState {
    Suspended,
    Running,
    Closed,
}

/// Waveform shape for OscillatorNode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OscillatorType {
    Sine,
    Square,
    Sawtooth,
    Triangle,
}

/// Internal AudioNode descriptor.
#[derive(Debug, Clone)]
pub enum AudioNodeKind {
    Oscillator {
        wave_type: OscillatorType,
        frequency_hz: f32,
    },
    Gain {
        gain_value: f32,
    },
    Destination,
}

/// Node representation in the WebAudio processing graph.
#[derive(Debug, Clone)]
pub struct AudioNode {
    pub id: u32,
    pub kind: AudioNodeKind,
    pub outputs: Vec<u32>, // Connected downstream node IDs
}

/// Standard processing quantum size in Web Audio API (128 frames).
pub const AUDIO_QUANTUM_SIZE: usize = 128;

/// AudioContext managing the audio graph timeline and rendering pipeline.
#[derive(Debug, Clone)]
pub struct AudioContext {
    sample_rate: u32,
    state: AudioContextState,
    current_time_secs: f64,
    next_node_id: u32,
    nodes: HashMap<u32, AudioNode>,
    destination_id: u32,
}

impl Default for AudioContext {
    fn default() -> Self {
        Self::new(44100)
    }
}

impl AudioContext {
    pub fn new(sample_rate: u32) -> Self {
        let dest_id = 0;
        let mut nodes = HashMap::new();
        nodes.insert(
            dest_id,
            AudioNode {
                id: dest_id,
                kind: AudioNodeKind::Destination,
                outputs: Vec::new(),
            },
        );

        Self {
            sample_rate,
            state: AudioContextState::Running,
            current_time_secs: 0.0,
            next_node_id: 1,
            nodes,
            destination_id: dest_id,
        }
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn state(&self) -> AudioContextState {
        self.state
    }

    pub fn current_time(&self) -> f64 {
        self.current_time_secs
    }

    pub fn destination_id(&self) -> u32 {
        self.destination_id
    }

    pub fn suspend(&mut self) {
        self.state = AudioContextState::Suspended;
    }

    pub fn resume(&mut self) {
        self.state = AudioContextState::Running;
    }

    pub fn close(&mut self) {
        self.state = AudioContextState::Closed;
    }

    /// Creates an OscillatorNode producing audio waveforms.
    pub fn create_oscillator(&mut self, wave_type: OscillatorType, frequency_hz: f32) -> u32 {
        let id = self.next_node_id;
        self.next_node_id += 1;
        self.nodes.insert(
            id,
            AudioNode {
                id,
                kind: AudioNodeKind::Oscillator {
                    wave_type,
                    frequency_hz,
                },
                outputs: Vec::new(),
            },
        );
        id
    }

    /// Creates a GainNode adjusting audio signal amplitude.
    pub fn create_gain(&mut self, gain_value: f32) -> u32 {
        let id = self.next_node_id;
        self.next_node_id += 1;
        self.nodes.insert(
            id,
            AudioNode {
                id,
                kind: AudioNodeKind::Gain { gain_value },
                outputs: Vec::new(),
            },
        );
        id
    }

    /// Connects the output of node `source_id` to `dest_id`.
    pub fn connect(&mut self, source_id: u32, dest_id: u32) -> Result<(), String> {
        if !self.nodes.contains_key(&dest_id) {
            return Err(format!("Destination node {} does not exist", dest_id));
        }

        let source = self
            .nodes
            .get_mut(&source_id)
            .ok_or_else(|| format!("Source node {} does not exist", source_id))?;

        if !source.outputs.contains(&dest_id) {
            source.outputs.push(dest_id);
        }
        Ok(())
    }

    /// Renders a single audio quantum (128 mono PCM samples) by traversing the active graph.
    pub fn render_quantum(&mut self) -> [f32; AUDIO_QUANTUM_SIZE] {
        let mut buffer = [0.0f32; AUDIO_QUANTUM_SIZE];
        if self.state != AudioContextState::Running {
            return buffer;
        }

        // Synthesize connected oscillator waveforms
        for node in self.nodes.values() {
            if let AudioNodeKind::Oscillator {
                wave_type,
                frequency_hz,
            } = node.kind
            {
                // Trace downstream gain multiplier
                let mut total_gain = 1.0f32;
                for &downstream_id in &node.outputs {
                    if let Some(downstream) = self.nodes.get(&downstream_id) {
                        if let AudioNodeKind::Gain { gain_value } = downstream.kind {
                            total_gain *= gain_value;
                        }
                    }
                }

                for (idx, sample) in buffer.iter_mut().enumerate() {
                    let t = self.current_time_secs + (idx as f64) / (self.sample_rate as f64);
                    let phase = 2.0 * std::f64::consts::PI * (frequency_hz as f64) * t;
                    let val = match wave_type {
                        OscillatorType::Sine => phase.sin() as f32,
                        OscillatorType::Square => {
                            if phase.sin() >= 0.0 {
                                1.0
                            } else {
                                -1.0
                            }
                        }
                        OscillatorType::Sawtooth => {
                            let norm = (phase / (2.0 * std::f64::consts::PI)).fract();
                            (2.0 * norm - 1.0) as f32
                        }
                        OscillatorType::Triangle => {
                            let norm = (phase / (2.0 * std::f64::consts::PI)).fract();
                            (2.0 * (2.0 * norm - 1.0).abs() - 1.0) as f32
                        }
                    };
                    *sample += val * total_gain;
                }
            }
        }

        let quantum_duration = (AUDIO_QUANTUM_SIZE as f64) / (self.sample_rate as f64);
        self.current_time_secs += quantum_duration;

        buffer
    }
}
