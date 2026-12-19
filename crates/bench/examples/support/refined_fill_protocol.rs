//! Analytic polynomial/homogeneous jets for a bicubic graph over convex polygons.
use openkernel_geom::{KnotVector, NurbsCurve};
use openkernel_math::Vec3;
use openkernel_model::{fill_sheet, rational_fill_sheet, ModelError, RationalSheetJet, SheetJet};
type Polynomial = Vec<(usize, usize, Vec3)>;
fn choose(n: usize, k: usize) -> f64 {
    (0..k.min(n - k)).fold(1., |v, i| v * (n - i) as f64 / (i + 1) as f64)
}
fn fields(rational: bool) -> (Polynomial, Polynomial) {
    let mut weight = vec![(0, 0, Vec3::X)];
    if rational {
        weight.extend([
            (1, 0, Vec3::X * 0.1),
            (0, 1, Vec3::X * 0.15),
            (1, 1, Vec3::X * 0.05),
        ]);
    }
    let mut n: Polynomial = weight
        .iter()
        .flat_map(|&(i, j, w)| [(i + 1, j, Vec3::X * w.x), (i, j + 1, Vec3::Y * w.x)])
        .collect();
    n.extend([
        (2, 0, Vec3::Z * 0.15),
        (0, 2, Vec3::Z * 0.1),
        (1, 1, Vec3::Z * 0.05),
        (3, 2, Vec3::Z * 0.02),
        (2, 3, Vec3::Z * 0.015),
    ]);
    (n, weight)
}
fn derivative(p: &Polynomial, d: [f64; 2]) -> Polynomial {
    p.iter()
        .flat_map(|&(i, j, a)| {
            let mut v = Vec::new();
            if i > 0 {
                v.push((i - 1, j, a * (i as f64 * d[0])));
            }
            if j > 0 {
                v.push((i, j - 1, a * (j as f64 * d[1])));
            }
            v
        })
        .collect()
}
fn value(p: &Polynomial, u: f64, v: f64) -> Vec3 {
    p.iter().fold(Vec3::ZERO, |s, &(i, j, c)| {
        s + c * (u.powi(i as i32) * v.powi(j as i32))
    })
}
fn curve(p: &Polynomial, a: [f64; 2], b: [f64; 2], seed: usize) -> NurbsCurve {
    let degree = p.iter().map(|&(i, j, _)| i + j).max().unwrap_or(1).max(1);
    let mut powers = vec![Vec3::ZERO; degree + 1];
    for &(i, j, c) in p {
        for k in 0..=i {
            for l in 0..=j {
                powers[k + l] += c
                    * (choose(i, k)
                        * choose(j, l)
                        * a[0].powi((i - k) as i32)
                        * (b[0] - a[0]).powi(k as i32)
                        * a[1].powi((j - l) as i32)
                        * (b[1] - a[1]).powi(l as i32));
            }
        }
    }
    let points = (0..=degree)
        .map(|i| {
            (0..=i).fold(Vec3::ZERO, |s, k| {
                s + powers[k] * (choose(i, k) / choose(degree, k))
            })
        })
        .collect();
    let mut c = NurbsCurve::new(
        degree,
        KnotVector::bezier(degree, 0., 1.).unwrap(),
        points,
        None,
    )
    .unwrap()
    .elevated(degree + seed % 2)
    .unwrap();
    for knot in [
        0.17 + 0.02 * (seed % 4) as f64,
        0.43 + 0.01 * (seed % 3) as f64,
        0.71,
    ] {
        c = c.insert_knot(knot).unwrap();
    }
    let d = [b[0] - a[0], b[1] - a[1]];
    let p1 = derivative(p, d);
    let p2 = derivative(&p1, d);
    let norm = p.iter().map(|x| x.2.norm()).sum::<f64>().max(1.);
    for i in 0..=128 {
        let t = i as f64 / 128.;
        let uv = [a[0] + d[0] * t, a[1] + d[1] * t];
        let got = c.derivs(t);
        for (x, y) in [
            (got.point, value(p, uv[0], uv[1])),
            (got.d1, value(&p1, uv[0], uv[1])),
            (got.d2, value(&p2, uv[0], uv[1])),
        ] {
            assert!(x.distance(y) / norm < 1e-9);
        }
    }
    let low = seed as f64 - 3.;
    c.over(low, low + [0.6, 2.5, 7.][seed % 3]).unwrap()
}
pub fn polygons() -> Vec<Vec<[f64; 2]>> {
    vec![
        vec![[0.12, 0.14], [0.88, 0.17], [0.45, 0.9]],
        vec![[0.1, 0.15], [0.9, 0.15], [0.9, 0.85], [0.1, 0.85]],
        vec![
            [0.15, 0.15],
            [0.75, 0.1],
            [0.9, 0.5],
            [0.65, 0.9],
            [0.1, 0.75],
        ],
    ]
}
pub fn jets(
    polygon: &[[f64; 2]],
    scale: f64,
    rational: bool,
    order: usize,
) -> Vec<RationalSheetJet> {
    let (mut n, mut w) = fields(rational);
    let gauge = if rational {
        0.03 + 2.5 * (order - 1) as f64
    } else {
        1.
    };
    for q in &mut n {
        q.2 = q.2 * (scale * gauge);
    }
    for q in &mut w {
        q.2 = q.2 * gauge;
    }
    (0..polygon.len())
        .map(|i| {
            let a = polygon[i];
            let b = polygon[(i + 1) % polygon.len()];
            let normal = [-(b[1] - a[1]), b[0] - a[0]];
            let jet = |p: &Polynomial, seed| {
                let d = derivative(p, normal);
                let dd = derivative(&d, normal);
                SheetJet {
                    position: curve(p, a, b, seed),
                    tangent: curve(&d, a, b, seed + 1),
                    curvature: (order == 2).then(|| curve(&dd, a, b, seed + 2)),
                }
            };
            RationalSheetJet {
                numerator: jet(&n, 3 * i),
                weight: jet(&w, 3 * i + 1),
            }
        })
        .collect()
}
pub fn construct(
    polygon: &[[f64; 2]],
    jets: &[RationalSheetJet],
    rational: bool,
) -> Result<openkernel_topo::Body, ModelError> {
    if rational {
        rational_fill_sheet(polygon, jets, 3)
    } else {
        fill_sheet(
            polygon,
            &jets.iter().map(|j| j.numerator.clone()).collect::<Vec<_>>(),
            3,
        )
    }
}
pub fn expected(u: f64, v: f64, scale: f64, rational: bool) -> [Vec3; 6] {
    let (n, w) = fields(rational);
    let n_u = derivative(&n, [1., 0.]);
    let n_v = derivative(&n, [0., 1.]);
    let w_u = derivative(&w, [1., 0.]);
    let w_v = derivative(&w, [0., 1.]);
    let den = value(&w, u, v).x;
    let wu = value(&w_u, u, v).x;
    let wv = value(&w_v, u, v).x;
    let p = value(&n, u, v) / den;
    let du = (value(&n_u, u, v) - p * wu) / den;
    let dv = (value(&n_v, u, v) - p * wv) / den;
    let duu = (value(&derivative(&n_u, [1., 0.]), u, v)
        - du * (2. * wu)
        - p * value(&derivative(&w_u, [1., 0.]), u, v).x)
        / den;
    let duv = (value(&derivative(&n_u, [0., 1.]), u, v)
        - du * wv
        - dv * wu
        - p * value(&derivative(&w_u, [0., 1.]), u, v).x)
        / den;
    let dvv = (value(&derivative(&n_v, [0., 1.]), u, v)
        - dv * (2. * wv)
        - p * value(&derivative(&w_v, [0., 1.]), u, v).x)
        / den;
    [p, du, dv, duu, duv, dvv].map(|x| x * scale)
}
