//! Local fixture library. All dimensions are in metres, referenced to the
//! tilt pivot for moving heads and to the fixture body for fixed optics.
use crate::{arrays, fixed, geometry::*, moving, show::Show};
use protocol::PatchedFixtureSummary;
use serde::{Deserialize, Serialize};
use visualizer::FixtureGeometryNode;
#[derive(PartialEq, Eq, Clone, Copy, Debug, Serialize, Deserialize)]
pub enum Kind {
    Spot,
    Wash,
    MiniSpot,
    MiniGobo,
    Beam,
    Wash7,
    TiltBar,
    Par,
    MegaParEp,
    MegaParPlus,
    Saber,
    Fresnel,
    Profile,
    Blinder,
    Blinder4,
    Strongpoint,
    Xenon,
    Matrix,
    Laser,
    F3200,
    Bar,
    MegaBar,
    PinSpot,
    Mega64Ep,
    Mega64Plus,
    Smoke,
    UltrasonicMist,
    MiniBeam,
}
pub struct Model {
    pub name: &'static str,
    pub lens: f32,
    pub radius: f32,
    pub half: V,
    pub base: f32,
    pub distance: f32,
}
impl Kind {
    pub const ALL: &'static [Self] = &[
        Self::Spot,
        Self::Wash,
        Self::MiniSpot,
        Self::MiniGobo,
        Self::Beam,
        Self::Wash7,
        Self::TiltBar,
        Self::Par,
        Self::MegaParEp,
        Self::MegaParPlus,
        Self::Saber,
        Self::Fresnel,
        Self::Profile,
        Self::Blinder,
        Self::Blinder4,
        Self::Strongpoint,
        Self::Xenon,
        Self::Matrix,
        Self::Laser,
        Self::F3200,
        Self::Bar,
        Self::MegaBar,
        Self::PinSpot,
        Self::Mega64Ep,
        Self::Mega64Plus,
        Self::Smoke,
        Self::UltrasonicMist,
        Self::MiniBeam,
    ];
    pub fn spec(self) -> Model {
        let (name, lens, radius, half, base, distance) = match self {
            Self::PinSpot => (
                "Pin Spot LED Quad",
                0.078,
                0.0225,
                [0.064, 0.104, 0.086],
                0.,
                0.31,
            ),
            Self::Spot => (
                "Moving Spot",
                0.225,
                0.085,
                [0.245, 0.193, 0.225],
                0.46,
                1.02,
            ),
            Self::Wash => (
                "Wash · 19 LED",
                0.15,
                0.145,
                [0.245, 0.193, 0.225],
                0.46,
                1.02,
            ),
            Self::MiniSpot => (
                "Mini Spot 30W",
                0.075,
                0.0328,
                [0.05, 0.061, 0.076],
                0.214,
                0.38,
            ),
            Self::MiniGobo => (
                "Mini Moving Head Gobo",
                0.081,
                0.0335,
                [0.052, 0.054, 0.081],
                0.188,
                0.373,
            ),
            Self::Beam => ("Moving Beam", 0.238, 0.074, [0.14, 0.14, 0.238], 0.46, 1.),
            // 330 x 230 x 150 mm: the big beam's bodywork at 47 %.
            Self::MiniBeam => (
                "150W Mini Beam Spot",
                0.238 * moving::MINI_BEAM,
                0.074 * moving::MINI_BEAM,
                [
                    0.14 * moving::MINI_BEAM,
                    0.14 * moving::MINI_BEAM,
                    0.238 * moving::MINI_BEAM,
                ],
                0.46 * moving::MINI_BEAM,
                moving::MINI_BEAM,
            ),
            Self::Wash7 => (
                "Wash · 7 LED",
                0.081,
                0.079,
                [0.094, 0.094, 0.086],
                0.276,
                0.551,
            ),
            Self::TiltBar => (
                "Tilt Bar · 10 LED",
                0.075,
                0.035,
                [0.446, 0.052, 0.075],
                0.19,
                0.966,
            ),
            Self::Par => (
                "PAR · Barn doors",
                0.16,
                0.095,
                [0.18, 0.175, 0.18],
                0.,
                0.72,
            ),
            Self::MegaParEp => (
                "Mega Par Profile EP",
                0.046,
                0.0865,
                [0.11, 0.122, 0.05],
                0.,
                0.339,
            ),
            Self::MegaParPlus => (
                "Mega Par Profile Plus",
                0.046,
                0.0865,
                [0.11, 0.122, 0.05],
                0.,
                0.339,
            ),
            Self::Mega64Ep => (
                "MEGA 64 Profile EP",
                0.052,
                0.095,
                [0.128, 0.132, 0.056],
                0.,
                0.37,
            ),
            Self::Mega64Plus => (
                "MEGA 64 Profile Plus",
                0.052,
                0.095,
                [0.128, 0.132, 0.056],
                0.,
                0.37,
            ),
            Self::Smoke => (
                "Smoke / Hazer",
                0.168,
                0.012,
                [0.132, 0.155, 0.168],
                0.,
                0.56,
            ),
            Self::UltrasonicMist => (
                "MM-500S Ultrasonic Mist",
                0.125,
                0.055,
                [0.277, 0.295, 0.145],
                0.,
                0.78,
            ),
            Self::Saber => (
                "Saber Spot RGBW",
                0.084,
                0.0345,
                [0.068, 0.119, 0.11],
                0.,
                0.33,
            ),
            Self::Fresnel => (
                "Fresnel · FR50Z",
                0.122,
                0.0506,
                [0.12, 0.174, 0.234],
                0.,
                0.61,
            ),
            Self::Profile => (
                "Profile · Ellipsoidal",
                0.335,
                0.072,
                [0.165, 0.255, 0.355],
                0.,
                0.924,
            ),
            Self::Blinder => ("Blinder · 2", 0.1, 0.1, [0.27, 0.155, 0.115], 0., 0.72),
            Self::Blinder4 => ("Blinder · 4", 0.119, 0.093, [0.27, 0.28, 0.135], 0., 0.801),
            Self::Strongpoint => (
                "Strongpoint · 960 LED",
                0.096,
                0.095,
                [0.271, 0.177, 0.11],
                0.,
                0.7,
            ),
            Self::Xenon => ("Xenon Strobe", 0.1, 0.013, [0.275, 0.19, 0.134], 0., 0.705),
            Self::Matrix => (
                "Matrix · 8 × 4",
                0.098,
                0.025,
                [0.285, 0.215, 0.132],
                0.,
                0.758,
            ),
            Self::Laser => ("Laser", 0.16, 0.004, [0.18, 0.13, 0.17], 0., 0.59),
            Self::F3200 => ("F3200A", 0.152, 0.004, [0.132, 0.19, 0.154], 0., 0.503),
            Self::Bar => ("LED Bar · 12", 0.068, 0.028, [0.5, 0.085, 0.078], 0., 0.92),
            Self::MegaBar => (
                "Mega Bar RGBA",
                0.041,
                0.022,
                [0.5, 0.058, 0.051],
                0.,
                0.921,
            ),
        };
        Model {
            name,
            lens,
            radius,
            half,
            base,
            distance,
        }
    }
    pub fn build(self) -> [Batch; 3] {
        let [mut a, mut b, mut c] = std::array::from_fn(|_| Batch::default());
        match self {
            Self::PinSpot => fixed::pinspot(&mut b, &mut c),
            Self::Spot => moving::build(&mut a, &mut b, &mut c, false),
            Self::Wash => moving::build(&mut a, &mut b, &mut c, true),
            Self::MiniSpot => moving::mini_spot(&mut a, &mut b, &mut c),
            Self::MiniGobo => moving::mini_gobo(&mut a, &mut b, &mut c),
            Self::Beam => moving::beam(&mut a, &mut b, &mut c),
            Self::MiniBeam => moving::mini_beam(&mut a, &mut b, &mut c),
            Self::Wash7 => moving::wash7(&mut a, &mut b, &mut c),
            Self::TiltBar => moving::tilt_bar(&mut a, &mut b, &mut c),
            Self::Par => fixed::par_split(&mut b, &mut c),
            Self::MegaParEp => fixed::megapar(&mut b, &mut c, false),
            Self::MegaParPlus => fixed::megapar(&mut b, &mut c, true),
            Self::Mega64Ep => fixed::mega64(&mut b, &mut c, false),
            Self::Mega64Plus => fixed::mega64(&mut b, &mut c, true),
            Self::Smoke => arrays::smoke(&mut c),
            Self::UltrasonicMist => arrays::mm500s(&mut c),
            Self::Saber => fixed::saber(&mut b, &mut c),
            Self::Fresnel => fixed::fresnel(&mut b, &mut c),
            Self::Profile => fixed::profile(&mut b, &mut c),
            Self::Blinder => fixed::blinder(&mut c),
            Self::Blinder4 => arrays::blinder4(&mut c),
            Self::Strongpoint => arrays::strongpoint(&mut c),
            Self::Xenon => arrays::xenon(&mut c),
            Self::Matrix => arrays::matrix(&mut c),
            Self::Laser => fixed::laser(&mut c),
            Self::F3200 => arrays::f3200a(&mut c),
            Self::Bar => fixed::bar(&mut c),
            Self::MegaBar => arrays::megabar(&mut c),
        }
        [a, b, c]
    }
    pub fn bar(self) -> bool {
        matches!(self, Self::Bar | Self::MegaBar)
    }
    pub fn laser(self) -> bool {
        matches!(self, Self::Laser | Self::F3200)
    }
    pub fn is_effect(self) -> bool {
        matches!(self, Self::Smoke | Self::UltrasonicMist)
    }
    pub fn fork(self) -> bool {
        self.spec().base > 0.
            || matches!(
                self,
                Self::Par
                    | Self::MegaParEp
                    | Self::MegaParPlus
                    | Self::Mega64Ep
                    | Self::Mega64Plus
                    | Self::Saber
                    | Self::PinSpot
                    | Self::Fresnel
                    | Self::Profile
            )
    }
    pub fn for_lamp(show: &Show, i: usize) -> Self {
        show.style
            .models
            .get(&show.source_ids[i])
            .copied()
            .unwrap_or_else(|| Self::detect(&show.patch.fixtures[i]))
    }
    fn detect(f: &PatchedFixtureSummary) -> Self {
        let profile = f.profile_name.to_lowercase();
        let label = f.label.to_lowercase();
        let identify = |value: &str| {
            let compact: String = value.chars().filter(|c| c.is_alphanumeric()).collect();
            let any = |terms: &[&str]| terms.iter().any(|t| compact.contains(t));
            Some(if any(&["f3200a", "f3200laser"]) {
                Self::F3200
            } else if any(&["mega64profileplus", "mega64plus"])
                || (any(&["mega64"]) && value.contains('+'))
            {
                Self::Mega64Plus
            } else if any(&["mega64profileep", "mega64ep", "mega64profile", "mega64"]) {
                Self::Mega64Ep
            } else if any(&["megaparprofileplus", "megaparplus", "megaprofileplus"])
                || (any(&["megapar"]) && value.contains('+'))
            {
                Self::MegaParPlus
            } else if any(&["megaparprofileep", "megaparep", "megaparprofile"]) {
                Self::MegaParEp
            } else if any(&[
                "mm500",
                "ultrasonic",
                "mist",
                "seikogiken",
                "超音波",
                "ミスト",
                "星光",
            ]) {
                Self::UltrasonicMist
            } else if any(&[
                "smoke",
                "hazer",
                "fogger",
                "fogmachine",
                "スモーク",
                "ヘイズ",
                "フォグ",
            ]) {
                Self::Smoke
            } else if any(&["megabarrgba", "megabar"]) {
                Self::MegaBar
            } else if any(&["pinspot"]) {
                Self::PinSpot
            } else if any(&["4chpar"]) {
                Self::Par
            } else if any(&["saberspot", "saberquad"]) {
                Self::Saber
            } else if any(&["fr50z", "encorefr"]) {
                Self::Fresnel
            } else if any(&[
                "strongpoint",
                "960soundwaves",
                "ストロボ960",
                "960ledstrobe",
            ]) {
                Self::Strongpoint
            } else if any(&["minispot30", "minispot", "ミニスポット"]) {
                Self::MiniSpot
            } else if any(&["150wmovinghead", "150wminibeamspot"]) {
                Self::MiniBeam
            } else if any(&["minimovingheadgobo", "minigobo", "私物ムービング"]) {
                Self::MiniGobo
            } else if any(&[
                "wash7",
                "wash07",
                "7ledwash",
                "7x12w",
                "7x15w",
                "7眼ウォッシュ",
            ]) {
                Self::Wash7
            } else if any(&["tiltbar", "movingbar", "movingledbar", "チルトバー"]) {
                Self::TiltBar
            } else if any(&[
                "4lightblinder",
                "4cellblinder",
                "blinder4",
                "4灯ブラインダー",
            ]) {
                Self::Blinder4
            } else if any(&["ledmatrix", "matrixwash", "matrix84", "マトリクス"]) {
                Self::Matrix
            } else if any(&["xenon", "atomic3000", "キセノン"]) {
                Self::Xenon
            } else if any(&[
                "sharpy",
                "movingbeam",
                "beam230",
                "beam7r",
                "ビームムービング",
            ]) {
                Self::Beam
            } else if any(&[
                "ellipsoidal",
                "source4",
                "sourcefour",
                "profilespot",
                "カッターライト",
            ]) {
                Self::Profile
            } else if any(&["fresnel", "フレネル"]) {
                Self::Fresnel
            } else {
                return None;
            })
        };
        if let Some(k) = identify(&profile) {
            return k;
        }
        let name = format!("{profile} {label}");
        let has = |terms: &[&str]| terms.iter().any(|k| name.contains(k));
        if has(&["laser", "レーザー"])
            || f.geometries.iter().any(|g| {
                g.beam_type
                    .as_deref()
                    .is_some_and(|t| t.eq_ignore_ascii_case("laser"))
            })
        {
            Self::Laser
        } else if let Some(k) = identify(&label) {
            k
        } else if has(&["strobe", "ストロボ"]) {
            Self::Xenon
        } else if has(&["blinder", "ブラインダー"]) {
            Self::Blinder
        } else if has(&[
            "batten",
            "pixelbar",
            "ledbar",
            " bar",
            "strip",
            "バーライト",
        ]) || f.plan_length.is_some()
        {
            Self::Bar
        } else if has(&[
            "par can",
            "parcan",
            "パーライト",
            "led par",
            "par64",
            "par 64",
        ]) || name.starts_with("par ")
        {
            Self::Par
        } else if has(&["wash", "ウォッシュ"]) {
            Self::Wash
        } else {
            Self::Spot
        }
    }
    pub fn placement(
        self,
        f: &PatchedFixtureSummary,
        optic: Option<&FixtureGeometryNode>,
    ) -> (V, f32) {
        let pivot = optic.map_or_else(
            || vec3(f.position),
            |g| sub(vec3(g.position), mul(vec3(g.direction), self.spec().lens)),
        );
        let width = if self.bar() {
            f.plan_length
                .unwrap_or(if self == Self::MegaBar { 0.997 } else { 1. })
                .clamp(0.08, 12.)
        } else {
            1.
        };
        (pivot, width)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn patched_names() {
        use Kind::*;
        let mut f = Show::demo().patch.fixtures.remove(0);
        f.label = "Front 1".into();
        for (name, k) in [
            ("MEGA PAR Profile EP", MegaParEp),
            ("MegaPar Profile Plus", MegaParPlus),
            ("MEGA 64 Profile EP", Mega64Ep),
            ("MEGA 64 Profile Plus", Mega64Plus),
            ("1 channel smoke", Smoke),
            ("Seiko Giken MM-500S", UltrasonicMist),
            ("超音波ミスト", UltrasonicMist),
            ("Mini Spot 30W", MiniSpot),
            ("SaberSpot", Saber),
            ("Encore FR50Z", Fresnel),
            ("960 sound waves strongpoint", Strongpoint),
            ("Mini Moving Head Gobo Light", MiniGobo),
            ("F3200A", F3200),
            ("MegaBar RGBA", MegaBar),
            ("150W Moving Head Light", MiniBeam),
            ("Moving Beam", Beam),
            ("Wash 7x12w", Wash7),
            ("LED matrix", Matrix),
            ("4-cell blinder", Blinder4),
            ("Strobe", Xenon),
            ("Source Four", Profile),
            ("Tilt Bar", TiltBar),
            ("Pin-Spot", PinSpot),
        ] {
            f.profile_name = name.into();
            assert_eq!(Kind::detect(&f), k, "{name}");
        }
    }
    #[test]
    fn finite_models() {
        for k in Kind::ALL {
            let mesh = k.build();
            let n = mesh.iter().map(|b| b.0.len()).sum::<usize>();
            assert!(n > 100 && n < 320000, "{k:?}: {n}");
            for b in mesh {
                assert_eq!(b.0.len() % 3, 0);
                assert!(b.0.iter().flatten().all(|v| v.is_finite()), "{k:?}");
            }
        }
    }
}
