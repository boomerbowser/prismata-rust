//! A board: the shapes `gen.mjs` wrote, as the shader's uniforms.
use serde_json::Value;

pub type V4 = [f32; 4];
pub const SLOTS: usize = 96;

pub struct Glass {
    pub sigma: f32,
    pub resin: bool,
}
pub struct Text {
    pub text: String,
    pub size: f32,
    pub line: f32,
    pub kerning: f32,
    pub weight: f32,
    pub centre: bool,
    pub colour: V4,
}
pub struct Op {
    pub name: String,
    pub rect: V4,
    pub radius: f32,
    pub clip: Option<(V4, f32)>,
    pub glass: Option<Glass>,
    pub text: Option<Text>,
    /// Whether `v[10]` is a middle that nothing at the edge reaches.
    pub split: bool,
    pub v: Box<[V4; SLOTS]>,
}
pub struct Board {
    pub name: String,
    pub size: [f32; 2],
    pub ops: Vec<Op>,
}

fn n(v: &Value) -> f32 {
    v.as_f64().unwrap_or(0.0) as f32
}
fn v4(v: &Value) -> V4 {
    std::array::from_fn(|i| n(&v[i]))
}

pub fn boards(path: &std::path::Path) -> Vec<Board> {
    let v: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    v.as_array().unwrap().iter().map(board).collect()
}

fn board(b: &Value) -> Board {
    let size = [n(&b["size"][0]), n(&b["size"][1])];
    Board {
        name: b["name"].as_str().unwrap().to_owned(),
        size,
        ops: b["ops"]
            .as_array()
            .unwrap()
            .iter()
            .map(|o| op(o, size))
            .collect(),
    }
}

fn op(o: &Value, size: [f32; 2]) -> Op {
    let rect = v4(&o["rect"]);
    let mut v = Box::new([[0.0; 4]; SLOTS]);
    let clip = (!o["clip"].is_null()).then(|| (v4(&o["clip"]["rect"]), n(&o["clip"]["radius"])));
    v[0] = rect;
    if let Some((r, radius)) = clip {
        v[2] = r;
        v[3][0] = radius;
        v[3][1] = 1.0;
    }
    let mut out = Op {
        name: o["name"].as_str().unwrap_or("text").to_owned(),
        rect,
        radius: n(&o["radius"]),
        clip,
        glass: None,
        text: None,
        split: false,
        v,
    };
    let v = &mut out.v;
    if o["op"] == "text" {
        v[3][3] = 1.0;
        out.text = Some(Text {
            text: o["text"].as_str().unwrap().to_owned(),
            size: n(&o["size"]),
            line: n(&o["line"]),
            kerning: n(&o["kerning"]),
            weight: n(&o["weight"]),
            centre: o["align"] == "center",
            colour: v4(&o["colour"]),
        });
        v[8] = rect;
        return out;
    }
    let feather = n(&o["feather"]);
    let fills = o["fills"].as_array().unwrap();
    // for timing only: what a frame costs when its outer shadows are free
    let bare = std::env::var_os("S04_NO_OUTER").is_some();
    let shadows: Vec<&Value> = o["shadows"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| !bare || s["inner"] == true)
        .collect();
    assert!(fills.len() <= 5 && shadows.len() <= 16);
    v[1] = [out.radius, feather, n(&o["opacity"]), fills.len() as f32];
    v[3][2] = shadows.len() as f32;
    for (i, f) in fills.iter().enumerate() {
        let at = 12 + i * 10;
        match f["kind"].as_str().unwrap() {
            "solid" => v[at + 2] = v4(&f["colour"]),
            "grain" => v[at] = [3.0, 0.0, 0.0, 160.0],
            kind => {
                let stops = f["stops"].as_array().unwrap();
                assert!(stops.len() <= 6);
                v[at] = [
                    if kind == "linear" { 1.0 } else { 2.0 },
                    stops.len() as f32,
                    n(&f["aspect"]),
                    0.0,
                ];
                v[at + 1] = [
                    n(&f["from"][0]),
                    n(&f["from"][1]),
                    n(&f["to"][0]),
                    n(&f["to"][1]),
                ];
                for (j, s) in stops.iter().enumerate() {
                    v[at + 2 + j] = v4(&s["colour"]);
                    v[at + 8 + j / 4][j % 4] = n(&s["at"]);
                }
            }
        }
    }
    let mut deep = 3.3 * feather + n(&o["border"]["width"]) + 1.0;
    let mut reach = 3.2 * feather + 1.0;
    for (i, s) in shadows.iter().enumerate() {
        let (x, y, sigma, spread) = (n(&s["x"]), n(&s["y"]), n(&s["sigma"]), n(&s["spread"]));
        let inner = s["inner"] == true;
        // the sign says inner; the sliver keeps a sigma of zero from losing it
        v[62 + i * 2] = [
            x,
            y,
            if inner {
                -(sigma + 0.001)
            } else {
                sigma + 0.001
            },
            spread,
        ];
        v[63 + i * 2] = v4(&s["colour"]);
        if inner {
            deep = deep.max(
                x.abs().max(y.abs())
                    + spread
                    + 3.3 * (sigma * sigma + feather * feather).sqrt()
                    + 1.0,
            );
        } else {
            reach = reach.max(
                x.abs().max(y.abs())
                    + spread
                    + 3.2 * (sigma * sigma + feather * feather).sqrt()
                    + 1.0,
            );
        }
    }
    if !o["border"].is_null() {
        v[4] = v4(&o["border"]["colour"]);
        v[5][0] = n(&o["border"]["width"]);
    }
    let g = &o["glass"];
    if !g.is_null() {
        v[5][1] = 1.0;
        v[5][2] = n(&g["saturation"]);
        v[5][3] = n(&g["brightness"]);
        v[6] = v4(&g["bend"]);
        deep = deep.max(v[6][1] + 3.0 * v[6][3] + 1.0);
        out.glass = Some(Glass {
            sigma: n(&g["sigma"]),
            resin: g["material"] == "resin",
        });
    }
    let (x0, y0) = ((rect[0] - reach).max(0.0), (rect[1] - reach).max(0.0));
    let (x1, y1) = (
        (rect[0] + rect[2] + reach).min(size[0]),
        (rect[1] + rect[3] + reach).min(size[1]),
    );
    v[8] = [x0, y0, x1 - x0, y1 - y0];
    // at a corner the inset grows so that the middle's own corner is as deep
    let r = out.radius;
    let inset = if deep < r {
        r - (r - deep) * std::f32::consts::FRAC_1_SQRT_2
    } else {
        deep
    };
    let (mw, mh) = (rect[2] - 2.0 * inset, rect[3] - 2.0 * inset);
    if mw > 8.0 && mh > 8.0 {
        // whole points, so that both halves cover whole pixels at 1x and 2x
        let (x0, y0) = ((rect[0] + inset).ceil(), (rect[1] + inset).ceil());
        let (x1, y1) = (
            (rect[0] + rect[2] - inset).floor(),
            (rect[1] + rect[3] - inset).floor(),
        );
        v[10] = [x0, y0, x1 - x0, y1 - y0];
        out.split = true;
    }
    out
}
