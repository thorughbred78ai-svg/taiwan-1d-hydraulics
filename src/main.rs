// Taiwan 1D open-channel hydraulics checker.
//
// Methods (textbook open-channel hydraulics, implemented from first
// principles -- concepts only; no code copied from HEC-RAS, TELEMAC or any
// other model):
//   * Section geometry: trapezoidal, compound (main channel + floodplains)
//     and irregular (station/elevation points) sections are all converted
//     to a station/elevation polyline. Area, wetted perimeter and top width
//     at a given water-surface elevation come from clipping that polyline.
//     End segments are extrapolated upward when the water surface is above
//     the surveyed / defined bank points.
//   * Manning equation Q = (1/n) * A * R^(2/3) * sqrt(S) for normal depth.
//   * Critical depth from Fr = 1, i.e. Q^2 * T / (g * A^3) = 1.
//   * Standard-step water-surface profile from the energy equation
//     E = WSE + alpha * V^2 / (2g), with friction loss hf = L * Sf_avg
//     (arithmetic mean of the two end friction slopes) and
//     expansion/contraction loss he = C * |delta(alpha * V^2 / (2g))|.
//     Subcritical profiles march upstream from the downstream boundary;
//     supercritical profiles march downstream from the upstream boundary.
//
// This is an auxiliary checking tool. It does not replace formal models
// such as HEC-RAS, nor a licensed professional engineer's design judgement
// and certification.

// Global allocator: mimalloc (feature `mimalloc`, on by default;
// build with --no-default-features to fall back to the system allocator).
#[cfg(feature = "mimalloc")]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

use axum::{
    http::StatusCode,
    response::{Html, IntoResponse, Json},
    routing::{get, post},
    Router,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::net::SocketAddr;

const INDEX: &str = include_str!("index.html");
const G: f64 = 9.81;
/// Upper bound of the depth search (m above the section bed).
const MAX_DEPTH: f64 = 80.0;

fn err(msg: String) -> axum::response::Response {
    (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response()
}

// ---------- Input model ----------

#[derive(Clone, Debug, Deserialize, Serialize)]
struct SectionInput {
    #[serde(default)]
    name: String,
    chainage_m: f64,
    /// Bed (thalweg) elevation. For irregular sections the bed is the lowest
    /// point elevation and this field is ignored (may be omitted).
    #[serde(default)]
    bed_elev_m: Option<f64>,
    #[serde(default)]
    levee_elev_m: Option<f64>,
    manning_n: f64,
    /// "trapezoidal" | "compound" | "irregular"
    kind: String,
    // trapezoidal
    #[serde(default)]
    bottom_width_m: Option<f64>,
    #[serde(default)]
    side_slope: Option<f64>,
    // compound
    #[serde(default)]
    main_bottom_width_m: Option<f64>,
    #[serde(default)]
    main_side_slope: Option<f64>,
    #[serde(default)]
    bankfull_depth_m: Option<f64>,
    #[serde(default)]
    floodplain_width_each_m: Option<f64>,
    #[serde(default)]
    floodplain_side_slope: Option<f64>,
    /// Defined bank height above bed (trapezoidal / compound). Geometry
    /// above this height extrapolates the end slopes.
    #[serde(default)]
    height_m: Option<f64>,
    /// Irregular section: [station_m, elevation_m] pairs, station increasing.
    #[serde(default)]
    points: Option<Vec<[f64; 2]>>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct Boundary {
    /// "normal_depth" | "critical_depth" | "depth" | "wse"
    kind: String,
    #[serde(default)]
    value: Option<f64>,
    /// Slope for normal_depth; defaults to the local bed slope at the
    /// boundary section.
    #[serde(default)]
    slope: Option<f64>,
}

fn one() -> f64 {
    1.0
}
fn default_freeboard() -> f64 {
    0.6
}
fn default_contraction() -> f64 {
    0.1
}
fn default_expansion() -> f64 {
    0.3
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct ProfileReq {
    discharge_m3_s: f64,
    /// "subcritical" (march upstream from downstream boundary) or
    /// "supercritical" (march downstream from upstream boundary).
    regime: String,
    boundary: Boundary,
    sections: Vec<SectionInput>,
    #[serde(default = "default_freeboard")]
    freeboard_m: f64,
    #[serde(default = "one")]
    alpha: f64,
    #[serde(default = "default_contraction")]
    contraction_coeff: f64,
    #[serde(default = "default_expansion")]
    expansion_coeff: f64,
    #[serde(default)]
    allowable_velocity_m_s: Option<f64>,
}

#[derive(Deserialize)]
struct SectionReq {
    discharge_m3_s: f64,
    slope: f64,
    #[serde(default = "one")]
    alpha: f64,
    section: SectionInput,
}

// ---------- Section geometry ----------

#[derive(Clone, Debug)]
struct Geom {
    /// Original (un-extended) polyline, for drawing / echo.
    points: Vec<(f64, f64)>,
    /// Polyline with end segments extrapolated far upward, for hydraulics.
    extended: Vec<(f64, f64)>,
    bed: f64,
}

fn need(v: Option<f64>, field: &str, sec: &str) -> Result<f64, String> {
    v.ok_or_else(|| format!("section {sec}: missing {field}"))
}

fn positive(v: f64, field: &str, sec: &str) -> Result<f64, String> {
    if !v.is_finite() || v <= 0.0 {
        return Err(format!("section {sec}: {field} must be a positive number"));
    }
    Ok(v)
}

fn non_negative(v: f64, field: &str, sec: &str) -> Result<f64, String> {
    if !v.is_finite() || v < 0.0 {
        return Err(format!("section {sec}: {field} must be a non-negative number"));
    }
    Ok(v)
}

fn build_geom(s: &SectionInput) -> Result<Geom, String> {
    let sec = if s.name.is_empty() { "(unnamed)" } else { &s.name };
    let points: Vec<(f64, f64)> = match s.kind.as_str() {
        "trapezoidal" => {
            let bed = need(s.bed_elev_m, "bed_elev_m", sec)?;
            if !bed.is_finite() {
                return Err(format!("section {sec}: bed_elev_m must be finite"));
            }
            let b = positive(need(s.bottom_width_m, "bottom_width_m", sec)?, "bottom_width_m", sec)?;
            let m = non_negative(need(s.side_slope, "side_slope", sec)?, "side_slope", sec)?;
            let h = positive(s.height_m.unwrap_or(5.0), "height_m", sec)?;
            vec![
                (-b / 2.0 - m * h, bed + h),
                (-b / 2.0, bed),
                (b / 2.0, bed),
                (b / 2.0 + m * h, bed + h),
            ]
        }
        "compound" => {
            let bed = need(s.bed_elev_m, "bed_elev_m", sec)?;
            if !bed.is_finite() {
                return Err(format!("section {sec}: bed_elev_m must be finite"));
            }
            let b = positive(
                need(s.main_bottom_width_m, "main_bottom_width_m", sec)?,
                "main_bottom_width_m",
                sec,
            )?;
            let m = non_negative(need(s.main_side_slope, "main_side_slope", sec)?, "main_side_slope", sec)?;
            let ybf = positive(need(s.bankfull_depth_m, "bankfull_depth_m", sec)?, "bankfull_depth_m", sec)?;
            let fp = non_negative(
                need(s.floodplain_width_each_m, "floodplain_width_each_m", sec)?,
                "floodplain_width_each_m",
                sec,
            )?;
            let mfp = non_negative(
                s.floodplain_side_slope.unwrap_or(0.0),
                "floodplain_side_slope",
                sec,
            )?;
            let h = positive(s.height_m.unwrap_or(ybf + 3.0), "height_m", sec)?;
            if h <= ybf {
                return Err(format!("section {sec}: height_m must exceed bankfull_depth_m"));
            }
            let half_bf = b / 2.0 + m * ybf; // half top width at bankfull
            let over = h - ybf;
            vec![
                (-half_bf - fp - mfp * over, bed + h),
                (-half_bf - fp, bed + ybf),
                (-half_bf, bed + ybf),
                (-b / 2.0, bed),
                (b / 2.0, bed),
                (half_bf, bed + ybf),
                (half_bf + fp, bed + ybf),
                (half_bf + fp + mfp * over, bed + h),
            ]
        }
        "irregular" => {
            let pts = s
                .points
                .as_ref()
                .ok_or_else(|| format!("section {sec}: missing points"))?;
            if pts.len() < 3 || pts.len() > 500 {
                return Err(format!("section {sec}: points must contain 3..=500 pairs"));
            }
            let mut out = Vec::with_capacity(pts.len());
            for p in pts {
                if !p[0].is_finite() || !p[1].is_finite() {
                    return Err(format!("section {sec}: point values must be finite"));
                }
                if let Some(&(px, _)) = out.last() {
                    if p[0] <= px {
                        return Err(format!(
                            "section {sec}: point stations must be strictly increasing"
                        ));
                    }
                }
                out.push((p[0], p[1]));
            }
            out
        }
        other => {
            return Err(format!(
                "section {sec}: kind must be trapezoidal, compound or irregular (got {other})"
            ))
        }
    };
    let bed = points.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    // Extrapolate end segments upward so depths above the bank points still
    // have geometry. If an end segment does not rise outward, extend
    // vertically from the end point.
    let top = bed + MAX_DEPTH + 10.0;
    let extend = |p_end: (f64, f64), p_next: (f64, f64)| -> (f64, f64) {
        let dx = p_end.0 - p_next.0;
        let dz = p_end.1 - p_next.1;
        if dz > 1e-12 {
            let t = (top - p_end.1) / dz;
            (p_end.0 + dx * t, top)
        } else {
            (p_end.0, top)
        }
    };
    let mut extended = Vec::with_capacity(points.len() + 2);
    extended.push(extend(points[0], points[1]));
    extended.extend_from_slice(&points);
    let n = points.len();
    extended.push(extend(points[n - 1], points[n - 2]));
    Ok(Geom { points, extended, bed })
}

#[derive(Clone, Copy, Debug, Serialize)]
struct Props {
    depth_m: f64,
    wse_m: f64,
    area_m2: f64,
    wetted_perimeter_m: f64,
    top_width_m: f64,
    hydraulic_radius_m: f64,
    hydraulic_depth_m: f64,
    velocity_m_s: f64,
    velocity_head_m: f64,
    froude: f64,
    specific_energy_m: f64,
    energy_grade_m: f64,
    friction_slope: f64,
}

/// Area / wetted perimeter / top width below `wse` by polyline clipping.
fn area_perimeter_topwidth(g: &Geom, wse: f64) -> (f64, f64, f64) {
    let (mut area, mut perim, mut top) = (0.0, 0.0, 0.0);
    for w in g.extended.windows(2) {
        let (x1, z1) = w[0];
        let (x2, z2) = w[1];
        let d1 = wse - z1;
        let d2 = wse - z2;
        if d1 <= 0.0 && d2 <= 0.0 {
            continue;
        }
        // Wet sub-segment [xa, xb] with depths da, db (>= 0).
        let (xa, da, xb, db) = if d1 >= 0.0 && d2 >= 0.0 {
            (x1, d1, x2, d2)
        } else if d1 > 0.0 {
            let t = d1 / (d1 - d2);
            (x1, d1, x1 + (x2 - x1) * t, 0.0)
        } else {
            let t = d1 / (d1 - d2);
            (x1 + (x2 - x1) * t, 0.0, x2, d2)
        };
        let dx = (xb - xa).abs();
        area += 0.5 * (da + db) * dx;
        perim += (dx * dx + (db - da) * (db - da)).sqrt();
        top += dx;
    }
    (area, perim, top)
}

fn props_at_depth(g: &Geom, depth: f64, q: f64, n: f64, alpha: f64) -> Option<Props> {
    if depth <= 0.0 || !depth.is_finite() {
        return None;
    }
    let wse = g.bed + depth;
    let (area, perim, top) = area_perimeter_topwidth(g, wse);
    if area <= 0.0 || perim <= 0.0 || top <= 0.0 {
        return None;
    }
    let r = area / perim;
    let v = q / area;
    let vh = alpha * v * v / (2.0 * G);
    let hyd_depth = area / top;
    Some(Props {
        depth_m: depth,
        wse_m: wse,
        area_m2: area,
        wetted_perimeter_m: perim,
        top_width_m: top,
        hydraulic_radius_m: r,
        hydraulic_depth_m: hyd_depth,
        velocity_m_s: v,
        velocity_head_m: vh,
        froude: v / (G * hyd_depth).sqrt(),
        specific_energy_m: depth + vh,
        energy_grade_m: wse + vh,
        friction_slope: (q * n / (area * r.powf(2.0 / 3.0))).powi(2),
    })
}

/// Depth grid for root scanning: dense near the bed, coarser above.
fn depth_grid() -> Vec<f64> {
    let mut ys = Vec::with_capacity(1600);
    let (mut y, mut step) = (0.001_f64, 0.001_f64);
    while y < MAX_DEPTH {
        ys.push(y);
        y += step;
        if y > 0.1 {
            step = 0.005;
        }
        if y > 2.0 {
            step = 0.02;
        }
        if y > 10.0 {
            step = 0.1;
        }
    }
    ys
}

/// Find the first root (smallest depth) of f(depth) by scanning + bisection.
/// Scanning matters for compound sections, where conveyance and Fr can be
/// non-monotonic at bankfull (wetted perimeter / top width jump), so more
/// than one normal / critical depth may exist; the lowest is reported.
fn first_root<F: Fn(f64) -> Option<f64>>(f: F) -> Option<f64> {
    let grid = depth_grid();
    let mut prev: Option<(f64, f64)> = None;
    for &y in &grid {
        let Some(fy) = f(y) else { continue };
        if fy == 0.0 {
            return Some(y);
        }
        if let Some((py, pf)) = prev {
            if (pf < 0.0) != (fy < 0.0) {
                let (mut lo, mut hi, mut flo) = (py, y, pf);
                for _ in 0..100 {
                    let mid = 0.5 * (lo + hi);
                    let Some(fm) = f(mid) else { break };
                    if (flo < 0.0) == (fm < 0.0) {
                        lo = mid;
                        flo = fm;
                    } else {
                        hi = mid;
                    }
                }
                return Some(0.5 * (lo + hi));
            }
        }
        prev = Some((y, fy));
    }
    None
}

/// Manning normal depth for discharge q on slope s.
fn normal_depth(g: &Geom, q: f64, n: f64, s: f64) -> Option<f64> {
    if s <= 0.0 {
        return None;
    }
    let sqrt_s = s.sqrt();
    first_root(|y| {
        let (a, p, _t) = area_perimeter_topwidth(g, g.bed + y);
        if a <= 0.0 || p <= 0.0 {
            return None;
        }
        Some((1.0 / n) * a * (a / p).powf(2.0 / 3.0) * sqrt_s - q)
    })
}

/// Critical depth: Fr = 1.
fn critical_depth(g: &Geom, q: f64) -> Option<f64> {
    first_root(|y| {
        let (a, _p, t) = area_perimeter_topwidth(g, g.bed + y);
        if a <= 0.0 || t <= 0.0 {
            return None;
        }
        Some(q * q * t / (G * a.powi(3)) - 1.0)
    })
}

// ---------- Standard-step profile ----------

#[derive(Serialize)]
struct SectionResult {
    name: String,
    chainage_m: f64,
    kind: String,
    bed_elev_m: f64,
    levee_elev_m: Option<f64>,
    manning_n: f64,
    points: Vec<[f64; 2]>,
    #[serde(flatten)]
    props: Props,
    normal_depth_m: Option<f64>,
    critical_depth_m: Option<f64>,
    local_bed_slope: f64,
    /// "subcritical" | "critical" | "supercritical" by Froude number.
    flow_regime: String,
    /// WSE + required freeboard.
    required_levee_elev_m: f64,
    /// levee - (WSE + freeboard); negative means insufficient.
    levee_margin_m: Option<f64>,
    levee_ok: Option<bool>,
    warnings: Vec<String>,
}

fn validate_profile(req: &ProfileReq) -> Result<Vec<Geom>, String> {
    if !req.discharge_m3_s.is_finite() || req.discharge_m3_s <= 0.0 || req.discharge_m3_s > 100_000.0 {
        return Err("discharge_m3_s must be in (0, 100000]".into());
    }
    if req.regime != "subcritical" && req.regime != "supercritical" {
        return Err("regime must be subcritical or supercritical".into());
    }
    if req.sections.len() < 2 || req.sections.len() > 200 {
        return Err("sections must contain 2..=200 entries (downstream to upstream)".into());
    }
    if !req.freeboard_m.is_finite() || !(0.0..=10.0).contains(&req.freeboard_m) {
        return Err("freeboard_m must be in [0, 10]".into());
    }
    if !req.alpha.is_finite() || !(1.0..=2.0).contains(&req.alpha) {
        return Err("alpha must be in [1, 2]".into());
    }
    for (v, name) in [
        (req.contraction_coeff, "contraction_coeff"),
        (req.expansion_coeff, "expansion_coeff"),
    ] {
        if !v.is_finite() || !(0.0..=1.0).contains(&v) {
            return Err(format!("{name} must be in [0, 1]"));
        }
    }
    if let Some(v) = req.allowable_velocity_m_s {
        if !v.is_finite() || v <= 0.0 {
            return Err("allowable_velocity_m_s must be positive".into());
        }
    }
    let mut geoms = Vec::with_capacity(req.sections.len());
    for (i, s) in req.sections.iter().enumerate() {
        if !s.chainage_m.is_finite() {
            return Err(format!("section {}: chainage_m must be finite", i + 1));
        }
        if i > 0 && s.chainage_m <= req.sections[i - 1].chainage_m {
            return Err(
                "sections must be ordered downstream to upstream with strictly increasing chainage_m"
                    .into(),
            );
        }
        if !s.manning_n.is_finite() || !(0.001..=0.5).contains(&s.manning_n) {
            return Err(format!("section {}: manning_n must be in [0.001, 0.5]", i + 1));
        }
        if let Some(l) = s.levee_elev_m {
            if !l.is_finite() {
                return Err(format!("section {}: levee_elev_m must be finite", i + 1));
            }
        }
        geoms.push(build_geom(s)?);
    }
    Ok(geoms)
}

fn local_slope(geoms: &[Geom], secs: &[SectionInput], i: usize) -> f64 {
    let n = geoms.len();
    let (a, b) = if i == 0 {
        (0, 1)
    } else if i == n - 1 {
        (n - 2, n - 1)
    } else {
        (i - 1, i + 1)
    };
    (geoms[b].bed - geoms[a].bed) / (secs[b].chainage_m - secs[a].chainage_m)
}

/// Solve the unknown section depth from the energy equation against a known
/// neighbouring section. `unknown_is_upstream` selects the march direction.
/// Among the roots of the energy equation, the one matching the requested
/// regime (Fr < 1 subcritical, Fr > 1 supercritical) with smallest depth is
/// chosen; the alternate-depth root is rejected.
#[allow(clippy::too_many_arguments)]
fn solve_step(
    req: &ProfileReq,
    g_unknown: &Geom,
    n_unknown: f64,
    known: &Props,
    length_m: f64,
    unknown_is_upstream: bool,
) -> Result<Props, String> {
    let q = req.discharge_m3_s;
    let residual = |y: f64| -> Option<f64> {
        let p = props_at_depth(g_unknown, y, q, n_unknown, req.alpha)?;
        let hf = length_m * 0.5 * (p.friction_slope + known.friction_slope);
        // Velocity head increasing in the flow direction = contraction.
        let (hv_up, hv_down) = if unknown_is_upstream {
            (p.velocity_head_m, known.velocity_head_m)
        } else {
            (known.velocity_head_m, p.velocity_head_m)
        };
        let c = if hv_down > hv_up {
            req.contraction_coeff
        } else {
            req.expansion_coeff
        };
        let he = c * (hv_down - hv_up).abs();
        let loss = hf + he;
        Some(if unknown_is_upstream {
            p.energy_grade_m - loss - known.energy_grade_m
        } else {
            p.energy_grade_m + loss - known.energy_grade_m
        })
    };
    // Collect every bracketed root, then pick by regime.
    let grid = depth_grid();
    let mut roots: Vec<f64> = Vec::new();
    let mut prev: Option<(f64, f64)> = None;
    for &y in &grid {
        let Some(fy) = residual(y) else { continue };
        if let Some((py, pf)) = prev {
            if pf == 0.0 {
                roots.push(py);
            } else if (pf < 0.0) != (fy < 0.0) {
                let (mut lo, mut hi, mut flo) = (py, y, pf);
                for _ in 0..100 {
                    let mid = 0.5 * (lo + hi);
                    let Some(fm) = residual(mid) else { break };
                    if (flo < 0.0) == (fm < 0.0) {
                        lo = mid;
                        flo = fm;
                    } else {
                        hi = mid;
                    }
                }
                roots.push(0.5 * (lo + hi));
            }
        }
        prev = Some((y, fy));
    }
    let want_sub = req.regime == "subcritical";
    let mut alternate: Option<Props> = None;
    for y in roots {
        if let Some(p) = props_at_depth(g_unknown, y, q, n_unknown, req.alpha) {
            let is_sub = p.froude < 1.0;
            if is_sub == want_sub {
                return Ok(p);
            }
            if alternate.is_none() {
                alternate = Some(p);
            }
        }
    }
    match alternate {
        Some(p) => Err(format!(
            "energy equation only has an alternate-depth root here (depth {:.3} m, Fr {:.2}), \
             which does not match the {} regime; check the boundary condition, discharge and \
             section geometry (a hydraulic jump / regime transition is not modelled)",
            p.depth_m, p.froude, req.regime
        )),
        None => Err(
            "no depth satisfies the energy equation for this step; check the boundary \
             condition, discharge, spacing and section geometry"
                .into(),
        ),
    }
}

fn compute_profile(req: &ProfileReq) -> Result<serde_json::Value, String> {
    let geoms = validate_profile(req)?;
    let secs = &req.sections;
    let n = secs.len();
    let q = req.discharge_m3_s;
    let sub = req.regime == "subcritical";
    // Boundary section: downstream end for subcritical, upstream end for
    // supercritical. March order follows from there.
    let bnd = if sub { 0 } else { n - 1 };
    let boundary_depth = match req.boundary.kind.as_str() {
        "depth" => {
            let v = req.boundary.value.ok_or("boundary.value (depth m) is required")?;
            if !v.is_finite() || v <= 0.0 || v > MAX_DEPTH {
                return Err("boundary depth must be in (0, 80] m".into());
            }
            v
        }
        "wse" => {
            let v = req.boundary.value.ok_or("boundary.value (WSE m) is required")?;
            let d = v - geoms[bnd].bed;
            if !v.is_finite() || d <= 0.0 || d > MAX_DEPTH {
                return Err("boundary WSE must be above the boundary section bed (depth <= 80 m)".into());
            }
            d
        }
        "critical_depth" => critical_depth(&geoms[bnd], q)
            .ok_or("could not solve critical depth at the boundary section")?,
        "normal_depth" => {
            let slope = req.boundary.slope.unwrap_or_else(|| local_slope(&geoms, secs, bnd));
            if !slope.is_finite() || slope <= 0.0 {
                return Err(
                    "normal-depth boundary needs a positive slope: the local bed slope at the \
                     boundary section is not positive, so provide boundary.slope"
                        .into(),
                );
            }
            normal_depth(&geoms[bnd], q, secs[bnd].manning_n, slope)
                .ok_or("could not solve normal depth at the boundary section")?
        }
        other => {
            return Err(format!(
                "boundary.kind must be normal_depth, critical_depth, depth or wse (got {other})"
            ))
        }
    };
    let mut solved: Vec<Option<Props>> = vec![None; n];
    solved[bnd] = Some(
        props_at_depth(&geoms[bnd], boundary_depth, q, secs[bnd].manning_n, req.alpha)
            .ok_or("boundary depth gives no flow area at the boundary section")?,
    );
    // March: subcritical 0 -> n-1 is downstream->upstream in list order;
    // supercritical n-1 -> 0 is upstream->downstream.
    let order: Vec<usize> = if sub {
        (1..n).collect()
    } else {
        (0..n - 1).rev().collect()
    };
    for i in order {
        let known_idx = if sub { i - 1 } else { i + 1 };
        let known = solved[known_idx].unwrap();
        let length = (secs[i].chainage_m - secs[known_idx].chainage_m).abs();
        let name = if secs[i].name.is_empty() {
            format!("#{}", i + 1)
        } else {
            secs[i].name.clone()
        };
        solved[i] = Some(
            solve_step(req, &geoms[i], secs[i].manning_n, &known, length, sub)
                .map_err(|m| format!("section {name}: {m}"))?,
        );
    }

    let mut results = Vec::with_capacity(n);
    for i in 0..n {
        let p = solved[i].unwrap();
        let slope = local_slope(&geoms, secs, i);
        let yn = if slope > 0.0 {
            normal_depth(&geoms[i], q, secs[i].manning_n, slope)
        } else {
            None
        };
        let yc = critical_depth(&geoms[i], q);
        let required = p.wse_m + req.freeboard_m;
        let margin = secs[i].levee_elev_m.map(|l| l - required);
        let mut warnings: Vec<String> = Vec::new();
        if (0.9..=1.1).contains(&p.froude) {
            warnings.push("near_critical".into());
        }
        if sub && p.froude >= 1.0 {
            warnings.push("supercritical_in_subcritical_profile".into());
        }
        if !sub && p.froude <= 1.0 {
            warnings.push("subcritical_in_supercritical_profile".into());
        }
        if let Some(l) = secs[i].levee_elev_m {
            if p.wse_m > l {
                warnings.push("wse_above_levee".into());
            } else if margin.map(|m| m < 0.0).unwrap_or(false) {
                warnings.push("freeboard_insufficient".into());
            }
        }
        if let Some(vmax) = req.allowable_velocity_m_s {
            if p.velocity_m_s > vmax {
                warnings.push("velocity_above_allowable".into());
            }
        }
        results.push(SectionResult {
            name: if secs[i].name.is_empty() {
                format!("S{}", i + 1)
            } else {
                secs[i].name.clone()
            },
            chainage_m: secs[i].chainage_m,
            kind: secs[i].kind.clone(),
            bed_elev_m: geoms[i].bed,
            levee_elev_m: secs[i].levee_elev_m,
            manning_n: secs[i].manning_n,
            points: geoms[i].points.iter().map(|&(x, z)| [x, z]).collect(),
            props: p,
            normal_depth_m: yn,
            critical_depth_m: yc,
            local_bed_slope: slope,
            flow_regime: if p.froude < 0.99 {
                "subcritical".into()
            } else if p.froude > 1.01 {
                "supercritical".into()
            } else {
                "critical".into()
            },
            required_levee_elev_m: required,
            levee_margin_m: margin,
            levee_ok: margin.map(|m| m >= 0.0),
            warnings,
        });
    }
    let levee_checked: Vec<&SectionResult> =
        results.iter().filter(|r| r.levee_ok.is_some()).collect();
    Ok(json!({
        "discharge_m3_s": q,
        "regime": req.regime,
        "march_direction": if sub { "downstream_to_upstream" } else { "upstream_to_downstream" },
        "boundary_section_index": bnd,
        "boundary_depth_m": boundary_depth,
        "freeboard_m": req.freeboard_m,
        "alpha": req.alpha,
        "summary": {
            "section_count": n,
            "max_velocity_m_s": results.iter().map(|r| r.props.velocity_m_s).fold(0.0, f64::max),
            "max_froude": results.iter().map(|r| r.props.froude).fold(0.0, f64::max),
            "min_levee_margin_m": levee_checked.iter().filter_map(|r| r.levee_margin_m).fold(f64::INFINITY, f64::min),
            "levee_checked_count": levee_checked.len(),
            "levee_pass_count": levee_checked.iter().filter(|r| r.levee_ok == Some(true)).count(),
            "warning_count": results.iter().map(|r| r.warnings.len()).sum::<usize>(),
        },
        "sections": results,
        "note": "Auxiliary check only: standard-step energy equation with Manning friction. \
                 Does not replace formal models such as HEC-RAS or a licensed engineer's certification.",
    }))
}

async fn api_profile(Json(req): Json<ProfileReq>) -> impl IntoResponse {
    match compute_profile(&req) {
        Ok(v) => Json(v).into_response(),
        Err(m) => err(m),
    }
}

async fn api_section(Json(req): Json<SectionReq>) -> impl IntoResponse {
    let run = || -> Result<serde_json::Value, String> {
        if !req.discharge_m3_s.is_finite() || req.discharge_m3_s <= 0.0 {
            return Err("discharge_m3_s must be positive".into());
        }
        if !req.slope.is_finite() || req.slope <= 0.0 {
            return Err("slope must be positive".into());
        }
        if !(0.001..=0.5).contains(&req.section.manning_n) {
            return Err("section.manning_n must be in [0.001, 0.5]".into());
        }
        if !(1.0..=2.0).contains(&req.alpha) {
            return Err("alpha must be in [1, 2]".into());
        }
        let g = build_geom(&req.section)?;
        let yn = normal_depth(&g, req.discharge_m3_s, req.section.manning_n, req.slope)
            .ok_or("could not solve normal depth")?;
        let yc = critical_depth(&g, req.discharge_m3_s).ok_or("could not solve critical depth")?;
        let pn = props_at_depth(&g, yn, req.discharge_m3_s, req.section.manning_n, req.alpha)
            .ok_or("normal depth gives no flow area")?;
        let pc = props_at_depth(&g, yc, req.discharge_m3_s, req.section.manning_n, req.alpha)
            .ok_or("critical depth gives no flow area")?;
        Ok(json!({
            "discharge_m3_s": req.discharge_m3_s,
            "slope": req.slope,
            "bed_elev_m": g.bed,
            "points": g.points.iter().map(|&(x, z)| [x, z]).collect::<Vec<_>>(),
            "normal_depth_m": yn,
            "critical_depth_m": yc,
            "critical_slope": pc.friction_slope,
            "regime_at_normal_depth": if yn > yc { "subcritical (mild)" } else if yn < yc { "supercritical (steep)" } else { "critical" },
            "at_normal_depth": pn,
            "at_critical_depth": pc,
        }))
    };
    match run() {
        Ok(v) => Json(v).into_response(),
        Err(m) => err(m),
    }
}

// ---------- Built-in example reaches (synthetic, for learning / checking) ----------

fn trap_section(name: &str, chainage: f64, bed: f64, levee: f64, n: f64, b: f64, m: f64, h: f64) -> SectionInput {
    SectionInput {
        name: name.into(),
        chainage_m: chainage,
        bed_elev_m: Some(bed),
        levee_elev_m: Some(levee),
        manning_n: n,
        kind: "trapezoidal".into(),
        bottom_width_m: Some(b),
        side_slope: Some(m),
        main_bottom_width_m: None,
        main_side_slope: None,
        bankfull_depth_m: None,
        floodplain_width_each_m: None,
        floodplain_side_slope: None,
        height_m: Some(h),
        points: None,
    }
}

fn examples() -> serde_json::Value {
    // 1) Mild trapezoidal channel, subcritical, downstream normal-depth
    //    boundary: prismatic, so the profile is (near-)uniform flow.
    let mild: Vec<SectionInput> = (0..6)
        .map(|i| {
            let ch = i as f64 * 200.0;
            let bed = 10.0 + 0.001 * ch;
            trap_section(&format!("S{}", i + 1), ch, bed, bed + 3.5, 0.030, 10.0, 1.5, 3.5)
        })
        .collect();
    // 2) Steep trapezoidal chute, supercritical, upstream normal-depth
    //    boundary.
    let steep: Vec<SectionInput> = (0..5)
        .map(|i| {
            let ch = i as f64 * 100.0;
            let bed = 20.0 + 0.02 * ch;
            trap_section(&format!("S{}", i + 1), ch, bed, bed + 2.0, 0.014, 4.0, 1.0, 2.0)
        })
        .collect();
    // 3) Compound channel with floodplains, flood above bankfull.
    let compound: Vec<SectionInput> = (0..6)
        .map(|i| {
            let ch = i as f64 * 200.0;
            let bed = 10.0 + 0.0008 * ch;
            SectionInput {
                name: format!("S{}", i + 1),
                chainage_m: ch,
                bed_elev_m: Some(bed),
                levee_elev_m: Some(bed + 4.5),
                manning_n: 0.035,
                kind: "compound".into(),
                bottom_width_m: None,
                side_slope: None,
                main_bottom_width_m: Some(8.0),
                main_side_slope: Some(1.5),
                bankfull_depth_m: Some(2.0),
                floodplain_width_each_m: Some(12.0),
                floodplain_side_slope: Some(2.0),
                height_m: Some(4.5),
                points: None,
            }
        })
        .collect();
    // 4) Irregular natural section (survey-style points), subcritical with a
    //    downstream water-surface boundary above normal depth (backwater).
    let irregular: Vec<SectionInput> = (0..5)
        .map(|i| {
            let ch = i as f64 * 150.0;
            let bed = 5.0 + 0.0012 * ch;
            let offsets = [
                (-25.0, 4.0),
                (-12.0, 2.2),
                (-6.0, 0.8),
                (0.0, 0.0),
                (5.0, 0.6),
                (11.0, 1.8),
                (24.0, 3.8),
            ];
            SectionInput {
                name: format!("S{}", i + 1),
                chainage_m: ch,
                bed_elev_m: None,
                levee_elev_m: Some(bed + 3.8),
                manning_n: 0.040,
                kind: "irregular".into(),
                bottom_width_m: None,
                side_slope: None,
                main_bottom_width_m: None,
                main_side_slope: None,
                bankfull_depth_m: None,
                floodplain_width_each_m: None,
                floodplain_side_slope: None,
                height_m: None,
                points: Some(offsets.iter().map(|&(x, dz)| [x, bed + dz]).collect()),
            }
        })
        .collect();

    let mk = |q: f64, regime: &str, kind: &str, value: Option<f64>, sections: Vec<SectionInput>, vmax: f64| {
        json!({
            "discharge_m3_s": q,
            "regime": regime,
            "boundary": { "kind": kind, "value": value, "slope": null },
            "sections": sections,
            "freeboard_m": 0.6,
            "alpha": 1.0,
            "contraction_coeff": 0.1,
            "expansion_coeff": 0.3,
            "allowable_velocity_m_s": vmax,
        })
    };
    json!({
        "note": "Synthetic example reaches for learning and checking only; not survey data for any real river.",
        "examples": [
            {
                "id": "mild-trapezoidal",
                "name_zh": "緩坡梯形渠道（亞臨界，範例）",
                "name_en": "Mild trapezoidal channel (subcritical, example)",
                "request": mk(50.0, "subcritical", "normal_depth", None, mild, 5.0),
            },
            {
                "id": "steep-chute",
                "name_zh": "陡坡梯形渠道（超臨界，範例）",
                "name_en": "Steep trapezoidal chute (supercritical, example)",
                "request": mk(15.0, "supercritical", "normal_depth", None, steep, 8.0),
            },
            {
                "id": "compound-floodplain",
                "name_zh": "複式斷面含高灘地（範例）",
                "name_en": "Compound section with floodplains (example)",
                "request": mk(80.0, "subcritical", "normal_depth", None, compound, 5.0),
            },
            {
                "id": "irregular-backwater",
                "name_zh": "不規則天然斷面＋下游壅水（範例）",
                "name_en": "Irregular natural sections with downstream backwater (example)",
                "request": mk(60.0, "subcritical", "wse", Some(8.0), irregular, 5.0),
            },
        ]
    })
}

async fn api_examples() -> impl IntoResponse {
    Json(examples())
}

async fn health() -> impl IntoResponse {
    Json(json!({"status": "ok", "service": "taiwan-1d-hydraulics", "version": env!("CARGO_PKG_VERSION")}))
}

// systemd socket activation + idle auto-exit (no extra dependencies).
static LAST_ACTIVITY: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn idle_now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

async fn track_activity(
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    LAST_ACTIVITY.store(idle_now_secs(), std::sync::atomic::Ordering::Relaxed);
    next.run(req).await
}

fn spawn_idle_exit() {
    LAST_ACTIVITY.store(idle_now_secs(), std::sync::atomic::Ordering::Relaxed);
    let timeout: u64 = std::env::var("IDLE_TIMEOUT_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(600);
    if timeout == 0 {
        return;
    }
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(timeout.min(5).max(1)));
        let last = LAST_ACTIVITY.load(std::sync::atomic::Ordering::Relaxed);
        if idle_now_secs().saturating_sub(last) >= timeout {
            println!("idle timeout ({timeout}s) reached, exiting");
            std::process::exit(0);
        }
    });
}

async fn make_listener(addr: &str) -> std::io::Result<tokio::net::TcpListener> {
    let listen_fds: i32 = std::env::var("LISTEN_FDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    #[cfg(unix)]
    return if listen_fds >= 1 {
        use std::os::unix::io::FromRawFd;
        // systemd passes the listening socket as fd 3.
        let std_listener = unsafe { std::net::TcpListener::from_raw_fd(3) };
        std_listener.set_nonblocking(true)?;
        tokio::net::TcpListener::from_std(std_listener)
    } else {
        tokio::net::TcpListener::bind(&addr).await
    };
    #[cfg(not(unix))]
    {
        let _ = listen_fds;
        tokio::net::TcpListener::bind(&addr).await
    }
}

#[tokio::main]
async fn main() {
    let app = Router::new()
        .route("/", get(|| async { Html(INDEX) }))
        .route("/api/health", get(health))
        .route("/api/examples", get(api_examples))
        .route("/api/profile", post(api_profile))
        .route("/api/section", post(api_section));
    let addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| format!("127.0.0.1:{}", std::env::var("PORT").ok().and_then(|v| v.parse::<u16>().ok()).unwrap_or(8904)));
    println!("taiwan-1d-hydraulics listening on http://{addr}");
    let listener = match make_listener(&addr).await {
        Ok(v) => v,
        Err(e) => { eprintln!("error: cannot bind {addr}: {e} (address already in use or invalid; set PORT or BIND_ADDR to a free address)"); std::process::exit(1); }
    };
    spawn_idle_exit();
    let app = app.layer(axum::middleware::from_fn(track_activity));
    if let Err(e) = axum::serve(listener, app).await { eprintln!("error: server failed: {e}"); std::process::exit(1); }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(got: f64, want: f64, tol: f64) {
        assert!((got - want).abs() <= tol, "got {got}, want {want} (tol {tol})");
    }

    fn trap(b: f64, m: f64) -> Geom {
        build_geom(&trap_section("T", 0.0, 0.0, 10.0, 0.03, b, m, 10.0)).unwrap()
    }

    #[test]
    fn rectangular_critical_depth_textbook() {
        // Rectangular channel b = 5 m, Q = 10 m3/s: q = 2 m2/s,
        // yc = (q^2 / g)^(1/3) = (4 / 9.81)^(1/3) = 0.7415 m.
        // Vc = q / yc = 2.697 m/s, Ec = yc + Vc^2/(2g) = 1.5 * yc = 1.1123 m.
        let g = trap(5.0, 0.0);
        let yc = critical_depth(&g, 10.0).unwrap();
        approx(yc, 0.741533, 0.001);
        let p = props_at_depth(&g, yc, 10.0, 0.013, 1.0).unwrap();
        approx(p.froude, 1.0, 0.002);
        approx(p.velocity_m_s, 2.6971, 0.002);
        approx(p.specific_energy_m, 1.1123, 0.002);
        approx(p.area_m2, 3.7077, 0.005);
        approx(p.top_width_m, 5.0, 1e-9);
    }

    #[test]
    fn rectangular_normal_depth_hand_calc() {
        // b = 5 m, Q = 10 m3/s, n = 0.013, S = 0.001.
        // Manning trial: y = 1.0195 m gives A = 5.098, P = 7.039,
        // R = 0.724, Q = (1/0.013)*5.098*0.724^(2/3)*sqrt(0.001) = 10.0.
        let g = trap(5.0, 0.0);
        let yn = normal_depth(&g, 10.0, 0.013, 0.001).unwrap();
        approx(yn, 1.019535, 0.002);
        let p = props_at_depth(&g, yn, 10.0, 0.013, 1.0).unwrap();
        approx(p.velocity_m_s, 1.9617, 0.002);
        approx(p.froude, 0.6203, 0.002);
        approx(p.specific_energy_m, 1.2157, 0.002);
        // At normal depth the friction slope equals the bed slope.
        approx(p.friction_slope, 0.001, 1e-6);
        assert!(yn > critical_depth(&g, 10.0).unwrap(), "mild slope: yn > yc");
    }

    #[test]
    fn trapezoidal_normal_and_critical_hand_calc() {
        // b = 3 m, m = 1.5, Q = 20 m3/s, n = 0.025, S = 0.0005.
        // Independent trial solution: yn = 2.5664 m
        // (A = (3+1.5*2.5664)*2.5664 = 17.579, P = 3+2*2.5664*sqrt(3.25)
        //  = 12.253, R = 1.435, Q = 40*17.579*1.435^(2/3)*sqrt(0.0005) = 20).
        // Critical: yc = 1.3197 m (A = 6.571, T = 6.959,
        // Q^2*T/(g*A^3) = 400*6.959/(9.81*283.7) = 1.000).
        let g = trap(3.0, 1.5);
        let yn = normal_depth(&g, 20.0, 0.025, 0.0005).unwrap();
        approx(yn, 2.566412, 0.003);
        let yc = critical_depth(&g, 20.0).unwrap();
        approx(yc, 1.319656, 0.003);
        let pc = props_at_depth(&g, yc, 20.0, 0.025, 1.0).unwrap();
        approx(pc.froude, 1.0, 0.002);
        approx(pc.specific_energy_m, 1.7918, 0.003);
    }

    #[test]
    fn compound_geometry_hand_calc() {
        // Main b = 8, m = 1.5, bankfull depth 2 (top width 14, area 22),
        // floodplain 12 m each side, floodplain side slope 2.
        // At y = 3: upper layer bottom width 14+24 = 38, top width
        // 38 + 2*2*1 = 42, area = 22 + (38+42)/2*1 = 62.
        // P = (8 + 2*2*sqrt(3.25)) + 24 + 2*1*sqrt(5) = 15.211 + 24 + 4.472.
        let s = SectionInput {
            name: "C".into(),
            chainage_m: 0.0,
            bed_elev_m: Some(0.0),
            levee_elev_m: None,
            manning_n: 0.035,
            kind: "compound".into(),
            bottom_width_m: None,
            side_slope: None,
            main_bottom_width_m: Some(8.0),
            main_side_slope: Some(1.5),
            bankfull_depth_m: Some(2.0),
            floodplain_width_each_m: Some(12.0),
            floodplain_side_slope: Some(2.0),
            height_m: Some(5.0),
            points: None,
        };
        let g = build_geom(&s).unwrap();
        let (a, p, t) = area_perimeter_topwidth(&g, 3.0);
        approx(a, 62.0, 1e-9);
        approx(t, 42.0, 1e-9);
        approx(p, 43.683, 0.01);
        // Below bankfull it is a plain trapezoid: y = 1, A = (8+1.5)*1.
        let (a1, _p1, t1) = area_perimeter_topwidth(&g, 1.0);
        approx(a1, 9.5, 1e-9);
        approx(t1, 11.0, 1e-9);
    }

    #[test]
    fn irregular_geometry_hand_calc() {
        // V-valley points (-10,2), (0,0), (10,2). At WSE = 1 the wet width
        // is 10 (from -5 to 5), area = 0.5*10*1 = 5,
        // P = 2*sqrt(5^2+1^2) = 2*sqrt(26) = 10.198.
        let s = SectionInput {
            name: "I".into(),
            chainage_m: 0.0,
            bed_elev_m: None,
            levee_elev_m: None,
            manning_n: 0.04,
            kind: "irregular".into(),
            bottom_width_m: None,
            side_slope: None,
            main_bottom_width_m: None,
            main_side_slope: None,
            bankfull_depth_m: None,
            floodplain_width_each_m: None,
            floodplain_side_slope: None,
            height_m: None,
            points: Some(vec![[-10.0, 2.0], [0.0, 0.0], [10.0, 2.0]]),
        };
        let g = build_geom(&s).unwrap();
        approx(g.bed, 0.0, 1e-12);
        let (a, p, t) = area_perimeter_topwidth(&g, 1.0);
        approx(a, 5.0, 1e-9);
        approx(t, 10.0, 1e-9);
        approx(p, 10.198039, 1e-6);
    }

    fn profile_req(
        q: f64,
        regime: &str,
        kind: &str,
        value: Option<f64>,
        sections: Vec<SectionInput>,
    ) -> ProfileReq {
        ProfileReq {
            discharge_m3_s: q,
            regime: regime.into(),
            boundary: Boundary { kind: kind.into(), value, slope: None },
            sections,
            freeboard_m: 0.6,
            alpha: 1.0,
            contraction_coeff: 0.1,
            expansion_coeff: 0.3,
            allowable_velocity_m_s: Some(5.0),
        }
    }

    #[test]
    fn standard_step_uniform_flow_subcritical() {
        // Prismatic mild channel (b=10, m=1.5, n=0.03, S=0.001, Q=50):
        // yn = 2.4011 m (hand trial). With a normal-depth downstream
        // boundary the standard-step profile must stay at yn everywhere
        // (uniform flow: energy slope = bed slope, no velocity-head change).
        let secs: Vec<SectionInput> = (0..6)
            .map(|i| {
                let ch = i as f64 * 200.0;
                let bed = 10.0 + 0.001 * ch;
                trap_section(&format!("S{}", i + 1), ch, bed, bed + 3.5, 0.030, 10.0, 1.5, 3.5)
            })
            .collect();
        let v = compute_profile(&profile_req(50.0, "subcritical", "normal_depth", None, secs)).unwrap();
        let arr = v["sections"].as_array().unwrap();
        for s in arr {
            approx(s["depth_m"].as_f64().unwrap(), 2.401061, 0.005);
            approx(s["froude"].as_f64().unwrap(), 0.3548, 0.005);
            approx(s["velocity_m_s"].as_f64().unwrap(), 1.5310, 0.005);
            assert_eq!(s["levee_ok"].as_bool(), Some(true));
        }
        // WSE rises with the bed: downstream 12.401, upstream 13.401.
        approx(arr[0]["wse_m"].as_f64().unwrap(), 12.401, 0.01);
        approx(arr[5]["wse_m"].as_f64().unwrap(), 13.401, 0.01);
    }

    #[test]
    fn standard_step_backwater_m1() {
        // Same channel, downstream depth forced to 3.2 m (> yn = 2.401):
        // M1 backwater -- depth decreases upstream towards yn, WSE still
        // rises upstream, energy grade line falls downstream.
        let secs: Vec<SectionInput> = (0..6)
            .map(|i| {
                let ch = i as f64 * 200.0;
                let bed = 10.0 + 0.001 * ch;
                trap_section(&format!("S{}", i + 1), ch, bed, bed + 4.5, 0.030, 10.0, 1.5, 4.5)
            })
            .collect();
        let v = compute_profile(&profile_req(50.0, "subcritical", "depth", Some(3.2), secs)).unwrap();
        let arr = v["sections"].as_array().unwrap();
        let depths: Vec<f64> = arr.iter().map(|s| s["depth_m"].as_f64().unwrap()).collect();
        approx(depths[0], 3.2, 1e-9);
        for w in depths.windows(2) {
            assert!(w[1] < w[0], "M1 depth must decrease upstream: {depths:?}");
            assert!(w[1] > 2.401, "M1 depth stays above yn: {depths:?}");
        }
        // Energy check on the first step, recomputed independently:
        // E2 = E1 + L*(Sf1+Sf2)/2 + 0.3*|hv2-hv1| (expansion downstream
        // because velocity head grows in the flow direction? No: depth
        // falls upstream, so velocity rises upstream and falls downstream
        // => expansion, C = 0.3.)
        let e = |i: usize| arr[i]["energy_grade_m"].as_f64().unwrap();
        let sf = |i: usize| arr[i]["friction_slope"].as_f64().unwrap();
        let hv = |i: usize| arr[i]["velocity_head_m"].as_f64().unwrap();
        let rhs = e(0) + 200.0 * 0.5 * (sf(0) + sf(1)) + 0.3 * (hv(1) - hv(0)).abs();
        approx(e(1), rhs, 1e-6);
    }

    #[test]
    fn standard_step_supercritical_uniform() {
        // Steep prismatic channel (b=4, m=1, n=0.014, S=0.02, Q=15):
        // yn = 0.5532 m < yc = 1.0298 m, Fr = 2.71. Upstream normal-depth
        // boundary, marching downstream, profile stays uniform.
        let secs: Vec<SectionInput> = (0..5)
            .map(|i| {
                let ch = i as f64 * 100.0;
                let bed = 20.0 + 0.02 * ch;
                trap_section(&format!("S{}", i + 1), ch, bed, bed + 2.0, 0.014, 4.0, 1.0, 2.0)
            })
            .collect();
        let v = compute_profile(&profile_req(15.0, "supercritical", "normal_depth", None, secs)).unwrap();
        assert_eq!(v["march_direction"], "upstream_to_downstream");
        for s in v["sections"].as_array().unwrap() {
            approx(s["depth_m"].as_f64().unwrap(), 0.553200, 0.005);
            approx(s["froude"].as_f64().unwrap(), 2.7072, 0.01);
            approx(s["critical_depth_m"].as_f64().unwrap(), 1.029834, 0.005);
            assert_eq!(s["flow_regime"], "supercritical");
        }
    }

    #[test]
    fn examples_all_solve_and_levee_checks() {
        let ex = examples();
        for e in ex["examples"].as_array().unwrap() {
            let req: ProfileReq = serde_json::from_value(e["request"].clone()).unwrap();
            let v = compute_profile(&req)
                .unwrap_or_else(|m| panic!("example {} failed: {m}", e["id"]));
            assert!(v["summary"]["section_count"].as_u64().unwrap() >= 5);
        }
        // Levee check arithmetic: mild example, levee = bed+3.5,
        // WSE = bed+2.401, freeboard 0.6 => margin = 3.5-2.401-0.6 = 0.499.
        let req: ProfileReq =
            serde_json::from_value(ex["examples"][0]["request"].clone()).unwrap();
        let v = compute_profile(&req).unwrap();
        approx(
            v["sections"][0]["levee_margin_m"].as_f64().unwrap(),
            0.499,
            0.01,
        );
    }

    #[test]
    fn validation_rejects_bad_input() {
        let two = || {
            vec![
                trap_section("A", 0.0, 10.0, 14.0, 0.03, 10.0, 1.5, 4.0),
                trap_section("B", 100.0, 10.1, 14.1, 0.03, 10.0, 1.5, 4.0),
            ]
        };
        // Chainage must increase downstream -> upstream.
        let mut bad = two();
        bad[1].chainage_m = -5.0;
        assert!(compute_profile(&profile_req(50.0, "subcritical", "normal_depth", None, bad)).is_err());
        // Unknown regime / boundary kind.
        assert!(compute_profile(&profile_req(50.0, "mixed", "normal_depth", None, two())).is_err());
        assert!(compute_profile(&profile_req(50.0, "subcritical", "rating_curve", None, two())).is_err());
        // Boundary WSE below bed.
        assert!(compute_profile(&profile_req(50.0, "subcritical", "wse", Some(9.0), two())).is_err());
        // Non-positive discharge.
        assert!(compute_profile(&profile_req(0.0, "subcritical", "normal_depth", None, two())).is_err());
        // Irregular stations must increase.
        let mut irr = two();
        irr[0].kind = "irregular".into();
        irr[0].points = Some(vec![[0.0, 12.0], [-5.0, 10.0], [5.0, 12.0]]);
        assert!(compute_profile(&profile_req(50.0, "subcritical", "normal_depth", None, irr)).is_err());
    }
}
