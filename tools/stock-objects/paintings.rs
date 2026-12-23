//! Paintings to hang on walls: landscapes, portraits and still lifes, each in its frame. The
//! picture's colours keep their places in the palette, since the picture names them by place.
//! Each keeps its old size, and is walked through and seen past as before.

use crate::kit::*;
use serde_json::json;

/// How a painting is framed.
#[derive(Clone, Copy)]
enum Frame {
    /// Plain wood with a dark lip.
    Plain,
    /// Gilt with a darker gilt slip.
    Gilt,
    /// Dark wood with a gilt slip.
    DarkGilt,
    /// Gilt with a slip and rosettes on its corners.
    Ornate,
    /// Painted teal with a cream slip.
    Painted,
    /// Black wood with a grey slip.
    Black,
}

impl Frame {
    /// Its frame's paint and its trim's.
    fn paints(self) -> [Paint; 2] {
        match self {
            Frame::Plain => [Paint::Wood, Paint::DarkWood],
            Frame::Gilt | Frame::Ornate => [Paint::Gold, Paint::Bronze],
            Frame::DarkGilt => [Paint::DarkWood, Paint::Gold],
            Frame::Painted => [Paint::Teal, Paint::Cloth],
            Frame::Black => [Paint::Char, Paint::Ash],
        }
    }
}

/// One painting: its frame, its canvas's size and how far back it sits, the frame's outside
/// size, its bars' width and depth and how far out its sides stand, its picture, and the
/// picture's twelve colours.
struct Painting {
    name: &'static str,
    frame: Frame,
    canvas: [f64; 2],
    back: f64,
    outer: [f64; 2],
    bar: [f64; 3],
    image: &'static str,
    colors: [&'static str; 12],
}

pub fn build() -> Vec<Made> {
    PAINTINGS.iter().map(painting).collect()
}

/// A painting in its frame: four moulded bars with a rounded bead on their face, a slip round
/// the canvas, rosettes on an ornate frame's corners, the canvas with its picture.
fn painting(p: &Painting) -> Made {
    let [frame, trim] = p.frame.paints();
    let [w, h] = p.canvas;
    let [ow, oh] = p.outer;
    let [t, depth, sx] = p.bar;
    let y = 5.4;
    let inner = oh - 2. * t;
    let front = depth / 2.;
    let bead = (t * 0.45).max(0.1);
    let beading = if matches!(p.frame, Frame::Painted | Frame::Black) {
        frame
    } else {
        trim
    };
    let mut pieces = vec![
        cuboid([ow, t, depth], [0., y - oh / 2. + t / 2., 0.], frame).wearing(Material::Grain, 1.),
        cuboid([ow, t, depth], [0., y + oh / 2. - t / 2., 0.], frame).wearing(Material::Grain, 1.),
        cuboid([t, inner, depth], [-sx, y, 0.], frame).wearing(Material::Grain, 1.),
        cuboid([t, inner, depth], [sx, y, 0.], frame).wearing(Material::Grain, 1.),
        rod(bead, ow - t, [0., y - oh / 2. + t / 2., front], beading, 0., 0.),
        rod(bead, ow - t, [0., y + oh / 2. - t / 2., front], beading, 0., 0.),
        post(bead, oh - t, [-sx, y, front], beading),
        post(bead, oh - t, [sx, y, front], beading),
    ];
    if !matches!(p.frame, Frame::Plain | Frame::Black) || t > 0.15 {
        let slip = 0.1;
        let z = p.back + 0.06;
        pieces.extend([
            cuboid([w + 0.1, slip, 0.14], [0., y - h / 2. + slip / 2., z], trim),
            cuboid([w + 0.1, slip, 0.14], [0., y + h / 2. - slip / 2., z], trim),
            cuboid([slip, h, 0.14], [-w / 2. + slip / 2., y, z], trim),
            cuboid([slip, h, 0.14], [w / 2. - slip / 2., y, z], trim),
        ]);
    }
    if matches!(p.frame, Frame::Ornate) {
        for x in [-sx, sx] {
            for dy in [-1., 1.] {
                let at = [x, y + dy * (oh / 2. - t / 2.), front];
                pieces.push(cuboid([t * 1.8, t * 1.8, depth * 1.2], [at[0], at[1], 0.], frame));
                pieces.push(sphere([t * 1.2, t * 1.2, 0.2], [at[0], at[1], depth * 0.6], trim));
            }
        }
    }
    let canvas = Paint::Fixed(p.colors[0]);
    pieces.push(cuboid([w, h, 0.1], [0., y, p.back], canvas).with(
        "decals",
        json!([{"image": p.image, "face": "0,0,1", "at": [0.5, 0.5], "size": [w, h], "turn": 0}]),
    ));
    let mut first = vec![frame, trim];
    first.extend(p.colors.iter().map(|&c| Paint::Fixed(c)));
    made(p.name, pieces).first(&first).walk_through().see_through()
}

const PAINTINGS: [Painting; 42] = [
    Painting {
        name: "flowers and a potted plant",
        frame: Frame::Plain,
        canvas: [2.4, 1.8],
        back: -0.03,
        outer: [2.72, 2.12],
        bar: [0.16, 0.16, 1.28],
        image: "bina25ol",
        colors: [
            "#10200a", "#2a241f", "#233a13", "#373028", "#443d35", "#364921", "#523d2d", "#4f493f",
            "#3e5e22", "#7f512c", "#626167", "#67707d",
        ],
    },
    Painting {
        name: "flowers in a vase",
        frame: Frame::Gilt,
        canvas: [1.6, 2.2],
        back: -0.11,
        outer: [2.42, 3.02],
        bar: [0.34, 0.32, 1.04],
        image: "bimb2la3",
        colors: [
            "#2c2620", "#3b362c", "#543c2a", "#464235", "#50493f", "#5b5246", "#7a4d2b", "#7c6552",
            "#957a23", "#998373", "#ba9424", "#b2a79c",
        ],
    },
    Painting {
        name: "painting of a cliff above blossom trees",
        frame: Frame::Gilt,
        canvas: [4.8, 3.2],
        back: -0.11,
        outer: [5.62, 4.02],
        bar: [0.34, 0.32, 2.64],
        image: "bif1over",
        colors: [
            "#492f3a", "#514b4e", "#785064", "#72754f", "#a65a7f", "#94737f", "#6a8ab6", "#879b56",
            "#b39698", "#92aac6", "#bac8d5", "#e8e7e0",
        ],
    },
    Painting {
        name: "painting of a dark wood",
        frame: Frame::Black,
        canvas: [3.2, 2.2],
        back: -0.04,
        outer: [3.48, 2.48],
        bar: [0.14, 0.18, 1.67],
        image: "bii6cyeh",
        colors: [
            "#0f100b", "#181a12", "#23241a", "#352e23", "#4b3a2d", "#434170", "#5a4f70", "#78606d",
            "#9b7470", "#b98378", "#d08e7e", "#da9d74",
        ],
    },
    Painting {
        name: "painting of a deep forest",
        frame: Frame::DarkGilt,
        canvas: [3.2, 2.2],
        back: -0.08,
        outer: [3.88, 2.88],
        bar: [0.28, 0.26, 1.8],
        image: "bimdhe8z",
        colors: [
            "#0d1b09", "#0e2017", "#10220d", "#262017", "#152a12", "#1c3418", "#37311f", "#294120",
            "#4f4d2d", "#506738", "#8a9298", "#cbcdcb",
        ],
    },
    Painting {
        name: "painting of a forest's edge",
        frame: Frame::Plain,
        canvas: [2.0, 1.5],
        back: -0.03,
        outer: [2.32, 1.82],
        bar: [0.16, 0.16, 1.08],
        image: "bi94sl9k",
        colors: [
            "#0b1706", "#101f0a", "#172913", "#2b2317", "#193224", "#223817", "#3d2f1f", "#334e21",
            "#4c4226", "#6c5732", "#5e6733", "#5d7637",
        ],
    },
    Painting {
        name: "painting of a marsh wood",
        frame: Frame::DarkGilt,
        canvas: [3.2, 2.2],
        back: -0.08,
        outer: [3.88, 2.88],
        bar: [0.28, 0.26, 1.8],
        image: "bippqtx8",
        colors: [
            "#312e1a", "#3a401b", "#4b3925", "#444b20", "#454270", "#4c5324", "#555c2b", "#5e5171",
            "#6f5f4d", "#8e6c70", "#b07d79", "#ca8a7e",
        ],
    },
    Painting {
        name: "painting of a meadow with lone trees",
        frame: Frame::Painted,
        canvas: [2.0, 1.5],
        back: -0.05,
        outer: [2.5, 2.0],
        bar: [0.2, 0.2, 1.15],
        image: "bi0lpqm0",
        colors: [
            "#13240e", "#1e311b", "#394725", "#665537", "#62733a", "#6c9039", "#857c6e", "#6687b3",
            "#7f973f", "#8ba3c1", "#b4c3d1", "#e3e4df",
        ],
    },
    Painting {
        name: "painting of a pine forest",
        frame: Frame::Ornate,
        canvas: [6.4, 4.2],
        back: -0.14,
        outer: [7.4, 5.2],
        bar: [0.42, 0.38, 3.49],
        image: "bifr1woj",
        colors: [
            "#0d251f", "#2a241a", "#213a30", "#505236", "#4f666c", "#72858d", "#6587b5", "#859eb9",
            "#9ab0c6", "#b2c2d1", "#cdd4d9", "#e5e5e0",
        ],
    },
    Painting {
        name: "painting of a shore under autumn trees",
        frame: Frame::DarkGilt,
        canvas: [3.2, 2.2],
        back: -0.08,
        outer: [3.88, 2.88],
        bar: [0.28, 0.26, 1.8],
        image: "bi9yliiq",
        colors: [
            "#341b07", "#523313", "#414070", "#4f516a", "#825733", "#715e70", "#8e6d70", "#b18657",
            "#b28077", "#ce8a81", "#c4966c", "#d1a174",
        ],
    },
    Painting {
        name: "painting of a snowfield",
        frame: Frame::Painted,
        canvas: [4.8, 3.2],
        back: -0.05,
        outer: [5.3, 3.7],
        bar: [0.2, 0.2, 2.55],
        image: "bifbptbp",
        colors: [
            "#5e5d61", "#626148", "#6b6e75", "#75765e", "#7f8387", "#6789b6", "#809cc0", "#959a9f",
            "#a6b2c0", "#c4ccd7", "#d5dbe4", "#e4e6eb",
        ],
    },
    Painting {
        name: "painting of an island across the water",
        frame: Frame::Plain,
        canvas: [6.0, 2.6],
        back: -0.03,
        outer: [6.32, 2.92],
        bar: [0.16, 0.16, 3.08],
        image: "bitmey5g",
        colors: [
            "#1e2915", "#585a44", "#427781", "#467a84", "#6285b4", "#828b77", "#7a97bd", "#94acc7",
            "#b7ae8c", "#b5c6d3", "#d6c499", "#e6e6e0",
        ],
    },
    Painting {
        name: "painting of bluebells",
        frame: Frame::Plain,
        canvas: [1.6, 1.6],
        back: -0.03,
        outer: [1.92, 1.92],
        bar: [0.16, 0.16, 0.88],
        image: "bil715wd",
        colors: [
            "#1b2911", "#384457", "#414c2d", "#416426", "#4f7138", "#5a6857", "#71896e", "#879b8e",
            "#9cb0a6", "#97b0c8", "#a4b9c7", "#b3c3c7",
        ],
    },
    Painting {
        name: "painting of late snow on the moors",
        frame: Frame::Gilt,
        canvas: [4.8, 3.2],
        back: -0.11,
        outer: [5.62, 4.02],
        bar: [0.34, 0.32, 2.64],
        image: "biama4qk",
        colors: [
            "#182e22", "#665c59", "#6d6c6b", "#6f7642", "#747d44", "#7f837d", "#6d8db8", "#999d9e",
            "#98aec8", "#b0b7bb", "#c2ccd6", "#e0e2e5",
        ],
    },
    Painting {
        name: "painting of open grassland",
        frame: Frame::Plain,
        canvas: [6.0, 2.6],
        back: -0.03,
        outer: [6.32, 2.92],
        bar: [0.16, 0.16, 3.08],
        image: "bi6ho0e6",
        colors: [
            "#223117", "#444f2b", "#606d48", "#678d37", "#6d943a", "#6789b6", "#7d973f", "#858f8a",
            "#91a7be", "#afc0cf", "#cbd3d8", "#eeebe3",
        ],
    },
    Painting {
        name: "painting of pines on a bare slope",
        frame: Frame::Black,
        canvas: [2.0, 1.5],
        back: -0.04,
        outer: [2.28, 1.78],
        bar: [0.14, 0.18, 1.07],
        image: "bi4vezrp",
        colors: [
            "#0a1a14", "#222f29", "#42473c", "#5e5b51", "#4e656f", "#696a45", "#777067", "#658291",
            "#867e74", "#958d83", "#84a6be", "#9cc4e4",
        ],
    },
    Painting {
        name: "painting of poppies",
        frame: Frame::Painted,
        canvas: [1.6, 1.6],
        back: -0.05,
        outer: [2.1, 2.1],
        bar: [0.2, 0.2, 0.95],
        image: "binau5rz",
        colors: [
            "#34381c", "#6c2c1e", "#434d2c", "#9a2b21", "#8b574c", "#787160", "#7e8b7b", "#968f89",
            "#a79494", "#a2a3a3", "#9cb4c8", "#afc0c8",
        ],
    },
    Painting {
        name: "painting of stony hills",
        frame: Frame::Plain,
        canvas: [3.2, 2.2],
        back: -0.03,
        outer: [3.52, 2.52],
        bar: [0.16, 0.16, 1.68],
        image: "bi9egw3y",
        colors: [
            "#0d2018", "#162b20", "#323d37", "#4c524c", "#66645f", "#74726e", "#817e7a", "#858c96",
            "#959ca1", "#a9adb1", "#bdbfc0", "#d3d4d1",
        ],
    },
    Painting {
        name: "painting of the moors",
        frame: Frame::DarkGilt,
        canvas: [6.0, 2.6],
        back: -0.08,
        outer: [6.68, 3.28],
        bar: [0.28, 0.26, 3.2],
        image: "bikii3o2",
        colors: [
            "#2b2c28", "#44473f", "#5e4e56", "#5f5e4a", "#646e3e", "#848c96", "#9a9fa6", "#abafb3",
            "#b8bcbc", "#c6c8c7", "#d1d2cf", "#dbdbd7",
        ],
    },
    Painting {
        name: "painting of the sea at dusk",
        frame: Frame::Gilt,
        canvas: [6.0, 2.6],
        back: -0.11,
        outer: [6.82, 3.42],
        bar: [0.34, 0.32, 3.24],
        image: "bi66oxo9",
        colors: [
            "#474370", "#355f66", "#3e5d5a", "#4c6460", "#705a74", "#706e5f", "#926f4a", "#8d6b75",
            "#a77d73", "#b98677", "#d38b83", "#d09873",
        ],
    },
    Painting {
        name: "painting of trees in blossom",
        frame: Frame::Painted,
        canvas: [3.2, 2.2],
        back: -0.05,
        outer: [3.7, 2.7],
        bar: [0.2, 0.2, 1.75],
        image: "bic5dj5k",
        colors: [
            "#4c333b", "#5f4552", "#814f64", "#6b6161", "#985c73", "#ad6b85", "#7590b6", "#8b975a",
            "#b99b9f", "#9eb0c6", "#bdc7d1", "#ebe9e2",
        ],
    },
    Painting {
        name: "portrait of a bearded smith",
        frame: Frame::Plain,
        canvas: [1.4, 1.8],
        back: -0.03,
        outer: [1.72, 2.12],
        bar: [0.16, 0.16, 0.78],
        image: "bi5lof5t",
        colors: [
            "#19110b", "#301d14", "#3d2519", "#462f23", "#613022", "#513c2e", "#614a3a", "#6a5547",
            "#7f5841", "#816355", "#996b4d", "#b28061",
        ],
    },
    Painting {
        name: "portrait of a grey-bearded elder",
        frame: Frame::DarkGilt,
        canvas: [2.0, 2.6],
        back: -0.08,
        outer: [2.68, 3.28],
        bar: [0.28, 0.26, 1.2],
        image: "bipkyphu",
        colors: [
            "#1a162b", "#2c2443", "#332c26", "#423a34", "#3f3558", "#554b42", "#5c545e", "#846a4b",
            "#776f68", "#9b7a5f", "#93897f", "#afa598",
        ],
    },
    Painting {
        name: "portrait of a horned sage",
        frame: Frame::DarkGilt,
        canvas: [2.0, 2.6],
        back: -0.08,
        outer: [2.68, 3.28],
        bar: [0.28, 0.26, 1.2],
        image: "bib94t9p",
        colors: [
            "#100d0f", "#1c1819", "#262226", "#401a19", "#312d35", "#631b19", "#413b3f", "#753b30",
            "#504a4e", "#756a62", "#9c8f7a", "#b9aa93",
        ],
    },
    Painting {
        name: "portrait of a knight",
        frame: Frame::Ornate,
        canvas: [3.0, 4.0],
        back: -0.14,
        outer: [4.0, 5.0],
        bar: [0.42, 0.38, 1.79],
        image: "bi7osnre",
        colors: [
            "#271610", "#3d2520", "#512f2d", "#3d3d43", "#65433d", "#68504a", "#715724", "#6b6869",
            "#8d6d54", "#95732e", "#878380", "#af8a44",
        ],
    },
    Painting {
        name: "portrait of a lady in black",
        frame: Frame::Gilt,
        canvas: [3.0, 4.0],
        back: -0.11,
        outer: [3.82, 4.82],
        bar: [0.34, 0.32, 1.74],
        image: "biy876m5",
        colors: [
            "#131112", "#201e1e", "#342e2a", "#3b393a", "#493c32", "#4e4844", "#5f5247", "#615a55",
            "#79706c", "#938376", "#a28f80", "#b49f8d",
        ],
    },
    Painting {
        name: "portrait of a lady in blue",
        frame: Frame::Gilt,
        canvas: [2.0, 2.6],
        back: -0.11,
        outer: [2.82, 3.42],
        bar: [0.34, 0.32, 1.24],
        image: "bipfi2ma",
        colors: [
            "#131b30", "#392212", "#1a2d53", "#2b2e35", "#293c64", "#3c3c40", "#573723", "#4e4d4e",
            "#5a6074", "#776253", "#907968", "#a58f7a",
        ],
    },
    Painting {
        name: "portrait of a merchant",
        frame: Frame::DarkGilt,
        canvas: [1.4, 1.8],
        back: -0.08,
        outer: [2.08, 2.48],
        bar: [0.28, 0.26, 0.9],
        image: "bidhc1sj",
        colors: [
            "#0f1e1a", "#1f2b23", "#1c392d", "#3f382c", "#284638", "#405146", "#565026", "#564d3e",
            "#645b4b", "#846728", "#937458", "#b78f6d",
        ],
    },
    Painting {
        name: "portrait of a painted hunter",
        frame: Frame::Plain,
        canvas: [2.0, 2.6],
        back: -0.03,
        outer: [2.32, 2.92],
        bar: [0.16, 0.16, 1.08],
        image: "bilru1te",
        colors: [
            "#120d0a", "#201712", "#29231b", "#2a3227", "#402c1b", "#333c2f", "#4a3522", "#593d29",
            "#42483b", "#4d5344", "#624c3b", "#6f6053",
        ],
    },
    Painting {
        name: "portrait of a priestess",
        frame: Frame::Ornate,
        canvas: [2.0, 2.6],
        back: -0.14,
        outer: [3.0, 3.6],
        bar: [0.42, 0.38, 1.29],
        image: "bie18ett",
        colors: [
            "#261e1d", "#3b333c", "#553723", "#524a4e", "#724e2f", "#635a58", "#8c6d39", "#7b7165",
            "#93887a", "#9f8963", "#a69988", "#c0b19e",
        ],
    },
    Painting {
        name: "portrait of a red-haired woman",
        frame: Frame::Painted,
        canvas: [2.0, 2.6],
        back: -0.05,
        outer: [2.5, 3.1],
        bar: [0.2, 0.2, 1.15],
        image: "bigzw1xi",
        colors: [
            "#161a10", "#242f1c", "#4f2314", "#38372a", "#2c4122", "#464839", "#8c3d21", "#585544",
            "#706859", "#9e5c48", "#927c6b", "#aa947f",
        ],
    },
    Painting {
        name: "portrait of a scarred sellsword",
        frame: Frame::Black,
        canvas: [1.4, 1.8],
        back: -0.04,
        outer: [1.68, 2.08],
        bar: [0.14, 0.18, 0.77],
        image: "bivgq1q4",
        colors: [
            "#1c1817", "#292624", "#33312e", "#4f2f23", "#3e3a36", "#47433f", "#524b43", "#57534e",
            "#7b5944", "#66615f", "#8d6b55", "#947e6d",
        ],
    },
    Painting {
        name: "portrait of a scholar with long ears",
        frame: Frame::Plain,
        canvas: [1.4, 1.8],
        back: -0.03,
        outer: [1.72, 2.12],
        bar: [0.16, 0.16, 0.78],
        image: "biofxmvu",
        colors: [
            "#141e11", "#232f1c", "#2f3a26", "#3f4233", "#515043", "#5e5b4d", "#655d37", "#806e52",
            "#978166", "#af9555", "#af9477", "#c2a869",
        ],
    },
    Painting {
        name: "portrait of a tusked chieftain",
        frame: Frame::Black,
        canvas: [2.0, 2.6],
        back: -0.04,
        outer: [2.28, 2.88],
        bar: [0.14, 0.18, 1.07],
        image: "bi1ieboe",
        colors: [
            "#160f0a", "#211610", "#2e1c12", "#372419", "#363126", "#5b2f23", "#453e32", "#445230",
            "#574e41", "#59693e", "#685f51", "#78805e",
        ],
    },
    Painting {
        name: "portrait of a young noble",
        frame: Frame::Gilt,
        canvas: [3.0, 4.0],
        back: -0.11,
        outer: [3.82, 4.82],
        bar: [0.34, 0.32, 1.74],
        image: "bi5pl5xp",
        colors: [
            "#2a0f0f", "#26242d", "#4e1917", "#312f39", "#622621", "#4c392f", "#48444a", "#59504f",
            "#6f4c31", "#876a54", "#8f6d2f", "#a7835d",
        ],
    },
    Painting {
        name: "portrait of an old woman",
        frame: Frame::Painted,
        canvas: [1.4, 1.8],
        back: -0.05,
        outer: [1.9, 2.3],
        bar: [0.2, 0.2, 0.85],
        image: "biyaidem",
        colors: [
            "#211911", "#31281d", "#3c3329", "#484039", "#4f4028", "#574d42", "#695c4f", "#8a6e5d",
            "#7b736f", "#a5836d", "#a4988d", "#b8ada0",
        ],
    },
    Painting {
        name: "still life with a ham",
        frame: Frame::Black,
        canvas: [1.6, 1.6],
        back: -0.04,
        outer: [1.88, 1.88],
        bar: [0.14, 0.18, 0.87],
        image: "bicd5ojf",
        colors: [
            "#321c14", "#2b2521", "#3c342d", "#542f1d", "#464038", "#503e30", "#653b28", "#50493f",
            "#595148", "#824931", "#6c655f", "#797878",
        ],
    },
    Painting {
        name: "still life with a lamp and scroll",
        frame: Frame::DarkGilt,
        canvas: [1.6, 1.6],
        back: -0.08,
        outer: [2.28, 2.28],
        bar: [0.28, 0.26, 1.0],
        image: "bic6kkeh",
        colors: [
            "#1b1713", "#27231d", "#342f28", "#4e2c2c", "#3e382f", "#4b4036", "#61422d", "#775834",
            "#816e57", "#937533", "#99876c", "#b09d7d",
        ],
    },
    Painting {
        name: "still life with books and a candle",
        frame: Frame::Painted,
        canvas: [2.4, 1.8],
        back: -0.05,
        outer: [2.9, 2.3],
        bar: [0.2, 0.2, 1.35],
        image: "bicwobcv",
        colors: [
            "#1b1815", "#441313", "#192c3c", "#2e2b25", "#5d2220", "#413a33", "#2f462d", "#503e31",
            "#4c453c", "#595147", "#7f7670", "#9b9184",
        ],
    },
    Painting {
        name: "still life with bread and cheese",
        frame: Frame::DarkGilt,
        canvas: [2.4, 1.8],
        back: -0.08,
        outer: [3.08, 2.48],
        bar: [0.28, 0.26, 1.4],
        image: "bi6aooby",
        colors: [
            "#332014", "#2c2621", "#3d352e", "#4a321e", "#503e30", "#494139", "#60422a", "#554e44",
            "#7e512f", "#8c6736", "#a68741", "#b99a4d",
        ],
    },
    Painting {
        name: "still life with fish",
        frame: Frame::Plain,
        canvas: [2.4, 1.8],
        back: -0.03,
        outer: [2.72, 2.12],
        bar: [0.16, 0.16, 1.28],
        image: "bihqgk08",
        colors: [
            "#2d2721", "#3c352e", "#474038", "#523f30", "#504840", "#5a5045", "#735845", "#686464",
            "#686e76", "#906739", "#777575", "#828388",
        ],
    },
    Painting {
        name: "still life with fruit",
        frame: Frame::Gilt,
        canvas: [2.4, 1.8],
        back: -0.11,
        outer: [3.22, 2.62],
        bar: [0.34, 0.32, 1.44],
        image: "biqsy6es",
        colors: [
            "#2f2a24", "#582c15", "#483f36", "#892a21", "#545144", "#705230", "#8e6b29", "#7c705a",
            "#a17d35", "#968975", "#a99d8f", "#b9b1a9",
        ],
    },
];
