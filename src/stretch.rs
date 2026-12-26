//! Streaming sample-rate conversion and pitch-preserving speech speed.
//! Work in stereo frames. No correlation search or overlap buffer at 1x.
type Frame = [f32; 2];
const HOP: usize = 960; // 20 ms
const OVERLAP: usize = 384;
const LOOK: usize = 192;
#[derive(Default)]
pub struct Converter {
    phase: f64,
    prior: Option<Frame>,
    queue: Vec<Frame>,
    tail: Vec<Frame>,
    speed: u16,
}
fn write(pcm: &mut Vec<u8>, frame: Frame) {
    for x in frame {
        pcm.extend_from_slice(&((x.clamp(-1.0, 1.0) * 32767.) as i16).to_le_bytes())
    }
}
fn blend(a: Frame, b: Frame, t: f32) -> Frame {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}
impl Converter {
    fn sample(&mut self, f: Frame, pcm: &mut Vec<u8>) {
        if self.speed == 100 {
            write(pcm, f)
        } else {
            self.queue.push(f)
        }
    }
    pub fn push(
        &mut self,
        input: &[f32],
        channels: usize,
        rate: u32,
        speed: u16,
        pcm: &mut Vec<u8>,
    ) {
        let speed = speed.clamp(75, 250);
        if self.speed != speed {
            self.finish(pcm);
            self.speed = speed;
        }
        let step = rate as f64 / 48000.;
        for sample in input.chunks_exact(channels) {
            let f = [sample[0], sample[usize::from(channels > 1)]];
            if rate == 48000 {
                self.sample(f, pcm)
            } else if let Some(prev) = self.prior {
                while self.phase < 1.0 {
                    self.sample(blend(prev, f, self.phase as f32), pcm);
                    self.phase += step
                }
                self.phase -= 1.0;
            }
            self.prior = Some(f);
        }
        if speed == 100 {
            return;
        }
        let input_hop = HOP * speed as usize / 100;
        while self.queue.len() >= input_hop.max(HOP + OVERLAP + 2 * LOOK) {
            let mut best = LOOK;
            if !self.tail.is_empty() {
                // Find a compatible phase at the join without drifting from
                // the requested source-to-output ratio.
                let mut score = f32::NEG_INFINITY;
                for off in (0..2 * LOOK).step_by(4) {
                    let mut dot = 0.;
                    let mut energy = 1e-8;
                    for i in (0..OVERLAP).step_by(4) {
                        let a = self.tail[i][0];
                        let b = self.queue[off + i][0];
                        dot += a * b;
                        energy += b * b;
                    }
                    let quality = dot / energy.sqrt();
                    if quality > score {
                        score = quality;
                        best = off
                    }
                }
            } else {
                best = 0
            }
            for i in 0..HOP {
                let new = self.queue[best + i];
                write(
                    pcm,
                    if i < self.tail.len() {
                        blend(self.tail[i], new, i as f32 / OVERLAP as f32)
                    } else {
                        new
                    },
                );
            }
            self.tail.clear();
            self.tail
                .extend_from_slice(&self.queue[best + HOP..best + HOP + OVERLAP]);
            self.queue.drain(..input_hop);
        }
    }
    pub fn finish(&mut self, pcm: &mut Vec<u8>) {
        for f in self.queue.drain(..) {
            write(pcm, f)
        }
        self.tail.clear();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn speech_speed_keeps_pitch_and_frame_count() {
        let source = (0..44100 * 2)
            .map(|i| (std::f32::consts::TAU * 440. * i as f32 / 44100.).sin() * 0.5)
            .collect::<Vec<_>>();
        for speed in [75, 100, 125, 150, 175, 200] {
            let mut c = Converter::default();
            let mut bytes = vec![];
            for frames in source.chunks(1152) {
                c.push(frames, 1, 44100, speed, &mut bytes)
            }
            c.finish(&mut bytes);
            let samples = bytes
                .as_chunks::<4>()
                .0
                .iter()
                .map(|p| i16::from_le_bytes([p[0], p[1]]))
                .collect::<Vec<_>>();
            let length = samples.len() as f32 / 48000.;
            assert!((length - 200. / speed as f32).abs() < 0.035);
            let hz = samples.windows(2).filter(|p| p[0] < 0 && p[1] >= 0).count() as f32 / length;
            assert!((hz - 440.).abs() < 8.0, "{hz}");
        }
    }
}
