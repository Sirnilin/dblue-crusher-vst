use vst::buffer::AudioBuffer;
use vst::plugin::{Category, HostCallback, Info, Plugin, PluginParameters};
use vst::plugin_main;
use vst::util::AtomicFloat;

use std::sync::Arc;

// ---------------------------------------------------------------------------
// Parameters
// ---------------------------------------------------------------------------

const PARAM_REDUCTION: i32 = 0;
const PARAM_BITDEPTH: i32 = 1;
const PARAM_FOLDBACK: i32 = 2;
const PARAM_SMOOTHING: i32 = 3;
const PARAM_SMOOTHMODE: i32 = 4;
const PARAM_MIX: i32 = 5;
const NUM_PARAMS: i32 = 6;

struct CrusherParameters {
    /// 0.0–1.0 maps to 0–100 samples
    reduction: AtomicFloat,
    /// 0.0–1.0 maps to 1.0–16.0 bit
    bit_depth: AtomicFloat,
    /// 0.0–1.0 maps to 0.0–100.0 %
    foldback: AtomicFloat,
    /// 0.0–1.0 maps to 0.0–100.0 %
    smoothing: AtomicFloat,
    /// 0.0 = Normal, 1.0 = Extra
    smooth_mode: AtomicFloat,
    /// 0.0–1.0 maps to 0.0–100.0 %
    mix: AtomicFloat,
}

impl Default for CrusherParameters {
    fn default() -> Self {
        Self {
            reduction: AtomicFloat::new(0.0),       // 0 samples
            bit_depth: AtomicFloat::new(1.0),        // 16.0 bit (max)
            foldback: AtomicFloat::new(0.0),          // 0 %
            smoothing: AtomicFloat::new(0.0),         // 0 %
            smooth_mode: AtomicFloat::new(0.0),       // Normal
            mix: AtomicFloat::new(1.0),               // 100 %
        }
    }
}

impl PluginParameters for CrusherParameters {
    fn get_parameter(&self, index: i32) -> f32 {
        match index {
            PARAM_REDUCTION => self.reduction.get(),
            PARAM_BITDEPTH => self.bit_depth.get(),
            PARAM_FOLDBACK => self.foldback.get(),
            PARAM_SMOOTHING => self.smoothing.get(),
            PARAM_SMOOTHMODE => self.smooth_mode.get(),
            PARAM_MIX => self.mix.get(),
            _ => 0.0,
        }
    }

    fn set_parameter(&self, index: i32, val: f32) {
        let val = val.clamp(0.0, 1.0);
        match index {
            PARAM_REDUCTION => self.reduction.set(val),
            PARAM_BITDEPTH => self.bit_depth.set(val),
            PARAM_FOLDBACK => self.foldback.set(val),
            PARAM_SMOOTHING => self.smoothing.set(val),
            PARAM_SMOOTHMODE => self.smooth_mode.set(val),
            PARAM_MIX => self.mix.set(val),
            _ => {}
        }
    }

    fn get_parameter_text(&self, index: i32) -> String {
        match index {
            PARAM_REDUCTION => {
                let v = (self.reduction.get() * 100.0).round() as i32;
                format!("{}", v)
            }
            PARAM_BITDEPTH => {
                let v = 1.0 + self.bit_depth.get() * 15.0;
                format!("{:.2}", v)
            }
            PARAM_FOLDBACK => {
                let v = self.foldback.get() * 100.0;
                format!("{:.2}", v)
            }
            PARAM_SMOOTHING => {
                let v = self.smoothing.get() * 100.0;
                format!("{:.2}", v)
            }
            PARAM_SMOOTHMODE => {
                if self.smooth_mode.get() < 0.5 {
                    "Normal".to_string()
                } else {
                    "Extra".to_string()
                }
            }
            PARAM_MIX => {
                let v = self.mix.get() * 100.0;
                format!("{:.2}", v)
            }
            _ => String::new(),
        }
    }

    fn get_parameter_label(&self, index: i32) -> String {
        match index {
            PARAM_REDUCTION => "samples".to_string(),
            PARAM_BITDEPTH => "bit".to_string(),
            PARAM_FOLDBACK => "%".to_string(),
            PARAM_SMOOTHING => "%".to_string(),
            PARAM_SMOOTHMODE => String::new(),
            PARAM_MIX => "%".to_string(),
            _ => String::new(),
        }
    }

    fn get_parameter_name(&self, index: i32) -> String {
        match index {
            PARAM_REDUCTION => "Reduction".to_string(),
            PARAM_BITDEPTH => "BitDepth".to_string(),
            PARAM_FOLDBACK => "Foldback".to_string(),
            PARAM_SMOOTHING => "Smoothing".to_string(),
            PARAM_SMOOTHMODE => "SmoothMode".to_string(),
            PARAM_MIX => "Mix".to_string(),
            _ => String::new(),
        }
    }
}

// ---------------------------------------------------------------------------
// Plugin
// ---------------------------------------------------------------------------

struct DblueCrusher {
    params: Arc<CrusherParameters>,
    /// Hold buffer per channel (last held sample).
    hold: [f32; 2],
    /// Counter per channel for sample-rate reduction.
    hold_count: [i32; 2],
    /// Previous output per channel for smoothing (1st stage).
    prev_out: [f32; 2],
    /// Previous output per channel for smoothing (2nd stage, Extra mode).
    prev_out2: [f32; 2],
}

impl Default for DblueCrusher {
    fn default() -> Self {
        Self {
            params: Arc::new(CrusherParameters::default()),
            hold: [0.0; 2],
            hold_count: [0; 2],
            prev_out: [0.0; 2],
            prev_out2: [0.0; 2],
        }
    }
}

impl Plugin for DblueCrusher {
    fn new(_host: HostCallback) -> Self {
        Self::default()
    }

    fn get_info(&self) -> Info {
        Info {
            name: "dblue Crusher".to_string(),
            vendor: "dblue".to_string(),
            // "dCr5" -> 0x64437235
            unique_id: 0x64437235,
            version: 100,
            inputs: 2,
            outputs: 2,
            parameters: NUM_PARAMS,
            category: Category::Effect,
            ..Default::default()
        }
    }

    fn get_parameter_object(&mut self) -> Arc<dyn PluginParameters> {
        self.params.clone()
    }

    fn process(&mut self, buffer: &mut AudioBuffer<f32>) {
        // Read parameters once per buffer for consistency
        let reduction_norm = self.params.reduction.get();
        let bitdepth_norm = self.params.bit_depth.get();
        let foldback_norm = self.params.foldback.get();
        let smoothing_norm = self.params.smoothing.get();
        let smooth_mode_extra = self.params.smooth_mode.get() >= 0.5;
        let mix_norm = self.params.mix.get();

        // Map normalized parameters to real ranges
        let reduction = (reduction_norm * 100.0).round() as i32; // 0–100 samples
        let bit_depth = 1.0 + bitdepth_norm * 15.0;              // 1.0–16.0 bit
        let foldback_pct = foldback_norm * 100.0;                 // 0–100 %
        let smoothing_pct = smoothing_norm * 100.0;               // 0–100 %
        let mix = mix_norm;                                        // 0.0–1.0

        // Precompute bit-crush parameters
        let levels = (2.0_f32).powf(bit_depth);
        let half_step = 1.0 / levels;

        // Foldback threshold
        let fold_threshold = if foldback_pct > 0.0 {
            1.0 - (foldback_pct / 100.0) * 0.99
        } else {
            1.0
        };

        // Smoothing coefficient: 0 = no smoothing, 0.95 = heavy smoothing
        let smooth_coeff = (smoothing_pct / 100.0) * 0.95;

        let (inputs, mut outputs) = buffer.split();
        let num_channels = inputs.len().min(outputs.len()).min(2);
        if num_channels == 0 {
            return;
        }
        let num_samples = inputs[0].len();

        for ch in 0..num_channels {
            let input = &inputs[ch];
            let output = &mut outputs[ch];

            for i in 0..num_samples {
                let dry = input[i];
                let mut s = dry;

                // --- Bit depth reduction (quantize) ---
                s = (s * levels + half_step).floor() / levels;

                // --- Foldback distortion ---
                if foldback_pct > 0.0 {
                    s = foldback_distortion(s, fold_threshold);
                }

                // --- Sample rate reduction (sample-and-hold) ---
                if reduction > 0 {
                    self.hold_count[ch] += 1;
                    if self.hold_count[ch] >= reduction {
                        self.hold_count[ch] = 0;
                        self.hold[ch] = s;
                    }
                    s = self.hold[ch];
                }

                // --- Smoothing (one-pole lowpass) ---
                if smoothing_pct > 0.0 {
                    s = self.prev_out[ch] * smooth_coeff + s * (1.0 - smooth_coeff);
                    self.prev_out[ch] = s;

                    if smooth_mode_extra {
                        s = self.prev_out2[ch] * smooth_coeff + s * (1.0 - smooth_coeff);
                        self.prev_out2[ch] = s;
                    }
                }

                // --- Dry/wet mix ---
                output[i] = dry * (1.0 - mix) + s * mix;
            }
        }
    }
}

/// Foldback distortion: reflects the signal back whenever it exceeds the threshold.
fn foldback_distortion(mut input: f32, threshold: f32) -> f32 {
    if threshold <= 0.0 {
        return 0.0;
    }
    let mut iters = 0;
    while (input > threshold || input < -threshold) && iters < 32 {
        if input > threshold {
            input = threshold - (input - threshold);
        } else if input < -threshold {
            input = -threshold + (-threshold - input);
        }
        iters += 1;
    }
    // Normalize back to [-1, 1] range
    input / threshold
}

plugin_main!(DblueCrusher);
