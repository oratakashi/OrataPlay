//! Native `VelocityTracker` dan `MotionPredictor` (IN-2).
//!
//! Kecepatan dihitung dengan kuadrat terkecil derajat dua atas 100 ms terakhir, seperti
//! strategi `lsq2` bawaan Android. Prediksi gerak dijawab "tidak tersedia".

use super::Exec;
use super::thread::Cx;
use crate::heap::ObjRef;

#[derive(Debug, Clone, Copy)]
pub(super) enum VelocityCall {
    Initialize,
    Nothing,
    Clear,
    AddMovement,
    Compute,
    Velocity,
    AxisSupported,
    PredictorInitialize,
}

macro_rules! velocity {
    ($($method:literal => $call:ident,)+) => {
        &[$((concat!("Landroid/view/", $method), VelocityCall::$call),)+]
    };
}

pub(super) const NATIVES: &[(&str, VelocityCall)] = velocity! {
    "VelocityTracker;.nativeInitialize:(I)J" => Initialize,
    "VelocityTracker;.nativeDispose:(J)V" => Nothing,
    "VelocityTracker;.nativeClear:(J)V" => Clear,
    "VelocityTracker;.nativeAddMovement:(JLandroid/view/MotionEvent;)V" => AddMovement,
    "VelocityTracker;.nativeComputeCurrentVelocity:(JIF)V" => Compute,
    "VelocityTracker;.nativeGetVelocity:(JII)F" => Velocity,
    "VelocityTracker;.nativeIsAxisSupported:(I)Z" => AxisSupported,
    "MotionPredictor;.nativeGetNativeMotionPredictorFinalizer:()J" => Nothing,
    "MotionPredictor;.nativeInitialize:(I)J" => PredictorInitialize,
    "MotionPredictor;.nativeIsPredictionAvailable:(JII)Z" => Nothing,
    "MotionPredictor;.nativePredict:(JJ)Landroid/view/MotionEvent;" => Nothing,
    "MotionPredictor;.nativeRecord:(JLandroid/view/MotionEvent;)V" => Nothing,
};

/// Rentang waktu yang dihitung, dan jeda yang berarti pointernya sempat berhenti.
const HORIZON: u64 = 100_000_000;
const STOPPED: u64 = 40_000_000;

#[derive(Debug, Default)]
pub(crate) struct Tracker {
    /// (waktu dalam nanodetik, x, y).
    points: Vec<(u64, f32, f32)>,
    velocity: (f32, f32),
}

impl Tracker {
    fn add(&mut self, time: u64, x: f32, y: f32) {
        if self
            .points
            .last()
            .is_some_and(|&(last, ..)| time.saturating_sub(last) > STOPPED)
        {
            self.points.clear();
        }
        self.points.push((time, x, y));
        self.points
            .retain(|&(at, ..)| time.saturating_sub(at) <= HORIZON);
    }

    /// Kecepatan dalam satuan per `units` milidetik, dibatasi `limit`.
    fn compute(&mut self, units: i32, limit: f32) {
        let Some(&(newest, ..)) = self.points.last() else {
            self.velocity = (0.0, 0.0);
            return;
        };
        let scale = units as f32 / 1000.0;
        let axis = |value: fn(&(u64, f32, f32)) -> f32| {
            let points: Vec<(f64, f64)> = self
                .points
                .iter()
                .map(|point| {
                    let seconds = -((newest - point.0) as f64) / 1e9;
                    (seconds, f64::from(value(point)))
                })
                .collect();
            (slope(&points) as f32 * scale).clamp(-limit, limit)
        };
        self.velocity = (axis(|point| point.1), axis(|point| point.2));
    }
}

/// Turunan di waktu 0 dari kurva yang paling cocok: parabola, atau garis untuk dua titik.
fn slope(points: &[(f64, f64)]) -> f64 {
    // Jumlah pangkat waktu, dan jumlah nilai dikali pangkat waktu.
    let mut s = [0.0; 5];
    let mut v = [0.0; 3];
    for &(t, value) in points {
        let mut power = 1.0;
        for at in 0..5 {
            s[at] += power;
            if at < 3 {
                v[at] += value * power;
            }
            power *= t;
        }
    }
    let det = |m: [[f64; 3]; 3]| {
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    };
    let full = det([[s[0], s[1], s[2]], [s[1], s[2], s[3]], [s[2], s[3], s[4]]]);
    if points.len() >= 3 && full.abs() > 1e-12 {
        return det([[s[0], v[0], s[2]], [s[1], v[1], s[3]], [s[2], v[2], s[4]]]) / full;
    }
    let line = s[0] * s[2] - s[1] * s[1];
    if line.abs() > 1e-12 {
        (s[0] * v[1] - s[1] * v[0]) / line
    } else {
        0.0
    }
}

impl Cx<'_, '_, '_, '_> {
    pub(super) fn velocity_native(
        &mut self,
        call: VelocityCall,
        arguments: &[(u32, ObjRef)],
    ) -> Exec<(u64, ObjRef)> {
        let word = |at: usize| arguments.get(at).map_or(0, |a| a.0);
        let object = |at: usize| arguments.get(at).map_or(ObjRef::NULL, |a| a.1);
        let number = |value: u64| Ok((value, ObjRef::NULL));
        match call {
            VelocityCall::Initialize => {
                let trackers = &mut self.vm().machine.trackers;
                trackers.push(Tracker::default());
                number(trackers.len() as u64)
            }
            VelocityCall::Nothing => number(0),
            VelocityCall::PredictorInitialize => number(1),
            VelocityCall::AxisSupported => number(matches!(word(0), 0 | 1).into()),
            _ => {
                let at = (u64::from(word(0)) | u64::from(word(1)) << 32) as usize;
                let at = at.wrapping_sub(1);
                if at >= self.vm().machine.trackers.len() {
                    return self.verify_error("handle VelocityTracker tidak dikenal");
                }
                match call {
                    VelocityCall::Clear => self.vm().machine.trackers[at] = Tracker::default(),
                    VelocityCall::AddMovement => {
                        let field =
                            self.boot_field("Landroid/view/MotionEvent;", "mNativePtr", "J")?;
                        let event = self.vm().read_raw(object(2), field, b'J');
                        let motion = self.motion(event)?.clone();
                        let tracker = &mut self.vm().machine.trackers[at];
                        // `ACTION_DOWN` memulai gerakan baru.
                        if motion.action() == 0 {
                            *tracker = Tracker::default();
                        }
                        for sample in motion.samples() {
                            let (x, y) = motion.place(sample.x, sample.y);
                            tracker.add(sample.time, x, y);
                        }
                    }
                    VelocityCall::Compute => {
                        let limit = f32::from_bits(word(3)).abs();
                        self.vm().machine.trackers[at].compute(word(2) as i32, limit);
                    }
                    // `(ptr, axis, id)`.
                    _ => {
                        let (x, y) = self.vm().machine.trackers[at].velocity;
                        let value = match word(2) {
                            0 => x,
                            1 => y,
                            _ => 0.0,
                        };
                        return number(value.to_bits().into());
                    }
                }
                number(0)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Tracker;

    #[test]
    fn velocity_of_steady_motion() {
        let mut tracker = Tracker::default();
        for step in 0..6_u64 {
            tracker.add(step * 10_000_000, step as f32 * 5.0, 100.0 - step as f32);
        }
        // 5 piksel per 10 ms ke kanan, 1 piksel per 10 ms ke atas.
        tracker.compute(1000, 10_000.0);
        let (x, y) = tracker.velocity;
        assert!(
            (x - 500.0).abs() < 1.0 && (y + 100.0).abs() < 1.0,
            "{x} {y}"
        );
        tracker.compute(1000, 200.0);
        assert_eq!(tracker.velocity.0, 200.0);
        // Sesudah diam lebih dari 40 ms, gerakan lama tidak dihitung.
        tracker.add(200_000_000, 25.0, 95.0);
        tracker.compute(1000, 10_000.0);
        assert_eq!(tracker.velocity, (0.0, 0.0));
    }
}
