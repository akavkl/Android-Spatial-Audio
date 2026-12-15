//! The 3D speaker view: the Linux GUI's (`speakers_tab.rs`, `view`) on its
//! own maths (`view3d.rs`), as numbers for a canvas. Coordinates and radii
//! are in dp; the page paints them with its theme's colours. One finger on a
//! speaker drags it on the plane facing the camera, one finger elsewhere
//! turns the view, two fingers zoom.

use crate::positions::{IS_LFE, N_POS};
use crate::session::Session;
use crate::view3d::{Camera, Frame, View, drag_on_plane, from_xyz, pick, project_all, to_xyz};

/// A finger is wider than a pointer: the marker under it, or near it.
const REACH_DP: f32 = 28.0;
/// A finger that stays within this of where it came down taps: it moves no speaker.
const SLOP_DP: f32 = 8.0;
/// Degrees the view turns per dp.
const TURN: f64 = 0.4;

/// A finger on a speaker.
#[derive(Clone, Copy)]
struct Drag {
    speaker: usize,
    /// The point the drag plane goes through.
    through: [f64; 3],
    /// Where the finger came down, and the marker's place from there: the
    /// speaker keeps it, or it would jump to the finger.
    from: [f32; 2],
    offset: [f32; 2],
    moved: bool,
}

#[derive(Default)]
pub struct Scene {
    cam: Camera,
    size: [f32; 2],
    frame: Frame,
    dragging: Option<Drag>,
}

/// One speaker's marker.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Marker {
    pub position: usize,
    pub at: [f32; 2],
    pub radius: f32,
    /// Its foot on the listener's plane, where it can be seen.
    pub floor: Option<[f32; 2]>,
    pub lfe: bool,
    /// Its distance is set (drawn filled), else it is drawn as a ring.
    pub placed: bool,
    pub dragged: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Picture {
    /// Rings a metre apart on the listener's plane, as line segments.
    pub rings: Vec<[f32; 4]>,
    /// Front, left, back, right: the line and the label's place.
    pub axes: Vec<[f32; 4]>,
    pub labels: [Option<[f32; 2]>; 4],
    /// The listener: the head's place and radius, the nose's end.
    pub head: Option<[f32; 5]>,
    /// Far to near.
    pub markers: Vec<Marker>,
}

impl Session {
    fn far(&self) -> f64 {
        self.model.display_dist().iter().copied().fold(1.0, f64::max)
    }

    fn view(&self) -> View {
        View { cam: self.scene.cam, rect_min: [0.0, 0.0], rect_size: self.scene.size }
    }

    fn points(&self) -> [[f64; 3]; N_POS] {
        let (h, d) = (self.model.held(), self.model.display_dist());
        std::array::from_fn(|i| if h.present >> i & 1 != 0 { to_xyz(h.az[i], h.el[i], d[i]) } else { [0.0; 3] })
    }

    fn project(&mut self) {
        let far = self.far();
        self.scene.cam.clamp(far);
        let (v, p, present) = (self.view(), self.points(), self.model.held().present);
        project_all(&v, &p, present, &mut self.scene.frame);
    }

    pub fn scene_size(&mut self, w: f32, h: f32) {
        self.scene.size = [w.max(1.0), h.max(1.0)];
    }

    /// A finger came down: whether it took a speaker.
    pub fn scene_press(&mut self, x: f32, y: f32) -> bool {
        self.project();
        let p = self.points();
        let f = &self.scene.frame;
        self.scene.dragging = pick(f, [x, y], REACH_DP).map(|i| {
            let offset = [f.screen[i][0] - x, f.screen[i][1] - y];
            Drag { speaker: i, through: p[i], from: [x, y], offset, moved: false }
        });
        self.scene.dragging.is_some()
    }

    /// The finger moved to (x, y), by (dx, dy): the speaker follows, else the view turns.
    pub fn scene_move(&mut self, x: f32, y: f32, dx: f32, dy: f32) {
        match self.scene.dragging {
            Some(d) if !d.moved && (x - d.from[0]).hypot(y - d.from[1]) < SLOP_DP => {}
            Some(d) => {
                let at = [x + d.offset[0], y + d.offset[1]];
                let (az, el, r) = from_xyz(drag_on_plane(&self.view(), d.through, at));
                self.model.set_angle(d.speaker, az, el);
                self.model.set_distance(d.speaker, r);
                self.scene.dragging = Some(Drag { moved: true, ..d });
            }
            None => {
                self.scene.cam.yaw_deg -= dx as f64 * TURN;
                self.scene.cam.pitch_deg += dy as f64 * TURN;
            }
        }
    }

    /// The finger is up: whether a speaker was moved (to be committed).
    pub fn scene_release(&mut self) -> bool {
        self.scene.dragging.take().is_some_and(|d| d.moved)
    }

    /// A second finger, or the system, took the touch over: the speaker goes
    /// back to where it is in settings.ini.
    pub fn scene_cancel(&mut self) {
        if self.scene_release() {
            self.model.discard();
        }
    }

    /// Two fingers: `factor` above 1 comes nearer.
    pub fn scene_zoom(&mut self, factor: f32) {
        if factor.is_finite() && factor > 0.0 {
            self.scene.cam.dist /= factor as f64;
        }
    }

    pub fn scene_reset(&mut self) {
        self.scene.cam = Camera::default();
    }

    pub fn picture(&mut self) -> Picture {
        self.project();
        let (v, p) = (self.view(), self.points());
        let at = |q: [f64; 3]| v.project(q).map(|(s, _)| s);
        let mut out = Picture::default();
        let rings = self.far().ceil() as usize;
        // Twenty rings tell distance as well as a thousand would.
        let step = rings.div_ceil(20).max(1);
        for r in (step..=rings).step_by(step) {
            let mut before = at(to_xyz(0.0, 0.0, r as f64));
            for k in 1..=72 {
                let now = at(to_xyz(k as f64 * 5.0, 0.0, r as f64));
                if let (Some(a), Some(b)) = (before, now) {
                    out.rings.push([a[0], a[1], b[0], b[1]]);
                }
                before = now;
            }
        }
        let edge = rings as f64 + 0.5;
        for (k, az) in [0.0, 90.0, 180.0, -90.0].into_iter().enumerate() {
            if let (Some(a), Some(b)) = (at([0.0; 3]), at(to_xyz(az, 0.0, edge - 0.3))) {
                out.axes.push([a[0], a[1], b[0], b[1]]);
            }
            out.labels[k] = at(to_xyz(az, 0.0, edge));
        }
        if let (Some((head, d)), Some(nose)) = (v.project([0.0; 3]), at(to_xyz(0.0, 0.0, 0.3))) {
            out.head = Some([head[0], head[1], (60.0 / d as f32).clamp(5.0, 14.0), nose[0], nose[1]]);
        }
        let (f, h) = (&self.scene.frame, self.model.held());
        for i in f.order[..f.n as usize].iter().map(|&i| i as usize) {
            out.markers.push(Marker {
                position: i,
                at: f.screen[i],
                radius: (84.0 / f.depth[i] as f32).clamp(8.0, 20.0),
                floor: at([p[i][0], p[i][1], 0.0]),
                lfe: IS_LFE[i],
                placed: h.dist_set >> i & 1 != 0,
                dragged: self.scene.dragging.is_some_and(|d| d.speaker == i && d.moved),
            });
        }
        out
    }

    /// The picture as one run of numbers for JNI: the count of each part,
    /// then the parts. A missing point is NaN.
    pub fn picture_numbers(&mut self) -> Vec<f32> {
        let p = self.picture();
        let none = [f32::NAN; 2];
        let mut out = vec![p.rings.len() as f32, p.axes.len() as f32, p.markers.len() as f32];
        out.extend(p.rings.iter().flatten());
        out.extend(p.axes.iter().flatten());
        out.extend(p.labels.iter().flat_map(|l| l.unwrap_or(none)));
        out.extend(p.head.unwrap_or([f32::NAN; 5]));
        for m in &p.markers {
            let foot = m.floor.unwrap_or(none);
            let flags = m.lfe as u32 | (m.placed as u32) << 1 | (m.dragged as u32) << 2;
            out.extend([m.position as f32, m.at[0], m.at[1], m.radius, foot[0], foot[1], flags as f32]);
        }
        out
    }

    /// The speaker under the finger, for the line that says where it is now.
    pub fn scene_dragged(&self) -> Option<usize> {
        self.scene.dragging.map(|d| d.speaker)
    }
}

