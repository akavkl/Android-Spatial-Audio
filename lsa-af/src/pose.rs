//! Head poses into the renderer (headphones only: speakers are fixed in the room).
//!
//! Android's head-to-stage pose maps stage coordinates into the head's
//! (`p_head = R(r)·s + t`, `libheadtracking`'s Pose3f), in Android's frame:
//! X right, Y front, Z up. lsa-core's frame (AmbiX, `geometry::unit`) is
//! x front, y left, z up: C = [[0,1,0],[-1,0,0],[0,0,1]] takes Android's to the
//! core's, a proper rotation, so C·R(r)·Cᵀ = R(C·r) with C·r = (r_y, -r_x, r_z).
//! The translation is ignored (always zero from IMU-only head trackers).
//!
//! The rotation takes stage directions into the head's frame. The bed's
//! per-position filters follow it (`lsa_core::render::Instance::set_listener`),
//! and it turns the Ambisonics scene (`lsa_core::rotation::Turn`,
//! `Instance::scene_turn_mut`).

use lsa_core::geometry::{Vec3, unit};
use lsa_core::rotation;

/// The head-to-stage rotation in lsa-core's frame, or None if the pose is
/// not finite (the caller keeps its previous one).
pub fn head_rotation(pose: &[f32; 6]) -> Option<[[f64; 3]; 3]> {
    let r = [pose[3] as f64, pose[4] as f64, pose[5] as f64];
    r.iter().all(|x| x.is_finite()).then(|| rotation::from_vector([r[1], -r[0], r[2]]))
}

pub fn rotate(r: &[[f64; 3]; 3], d: Vec3) -> Vec3 {
    [0, 1, 2].map(|i| r[i][0] * d[0] + r[i][1] * d[1] + r[i][2] * d[2])
}

/// A bed position's direction (degrees, azimuth positive to the left) as
/// Master Objects' X, Y, Z (m; x right, y up, z back), `r` metres away,
/// after the head rotation.
pub fn object_position(rot: &[[f64; 3]; 3], az: f64, el: f64, r: f64) -> [f64; 3] {
    let d = rotate(rot, unit(az, el));
    [-d[1] * r, d[2] * r, -d[0] * r]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_head_turned_left_hears_the_front_on_the_right() {
        // Android's head yaw to the left by 90 degrees: about +Z, R(r) = Rz(-90) maps the
        // stage into the head (the libheadtracking sign check), r = (0, 0, -pi/2).
        let rot = head_rotation(&[0.0, 0.0, 0.0, 0.0, 0.0, -std::f32::consts::FRAC_PI_2]).unwrap();
        let p = object_position(&rot, 0.0, 0.0, 1.0);
        assert!((p[0] - 1.0).abs() < 1e-6 && p[1].abs() < 1e-6 && p[2].abs() < 1e-6, "front -> right: {p:?}");
        // Nodding up (about Android's X, the right axis) by 30 degrees: the front comes out 30 degrees down.
        let up = head_rotation(&[0.0, 0.0, 0.0, (-std::f64::consts::FRAC_PI_6) as f32, 0.0, 0.0]).unwrap();
        let d = rotate(&up, unit(0.0, 0.0));
        let el = d[2].atan2(d[0].hypot(d[1])).to_degrees();
        assert!((el + 30.0).abs() < 1e-4, "elevation {el}");
        assert!(head_rotation(&[0.0, 0.0, 0.0, f32::NAN, 0.0, 0.0]).is_none());
    }
}
