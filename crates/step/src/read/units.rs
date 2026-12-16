//! Resolve the common length and angle scales and any separate length
//! uncertainty. Conversion labels never select the scale.
use super::{invalid, Document, Error, Record, Result, Value};
use openkernel_math::tol;
use std::collections::{BTreeMap, BTreeSet};

fn single(d: &Document, id: u32) -> Result<&Record> {
    match d.data.get(&id).map(Vec::as_slice) {
        Some([r]) => Ok(r),
        _ => Err(invalid(id)),
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Dimension {
    Length,
    Angle,
}

fn measure(r: &Record, id: u32, kind: Dimension) -> Result<(f64, u32)> {
    let n = match r.value(id, 0)? {
        Value::Real(n) => *n,
        Value::Typed(m)
            if matches!(
                (kind, m.name.as_str()),
                (
                    Dimension::Length,
                    "LENGTH_MEASURE" | "POSITIVE_LENGTH_MEASURE"
                ) | (
                    Dimension::Angle,
                    "PLANE_ANGLE_MEASURE" | "POSITIVE_PLANE_ANGLE_MEASURE"
                )
            ) && m.args.len() == 1 =>
        {
            m.number(id, 0)?
        }
        _ => return Err(invalid(id)),
    };
    if n <= 0. || !n.is_finite() {
        return Err(invalid(id));
    }
    Ok((n, r.link(id, 1)?))
}

fn metres(r: &Record, id: u32) -> Result<f64> {
    if !matches!(r.value(id,1)?,Value::Enum(v) if v=="METRE") {
        return Err(invalid(id));
    }
    Ok(match r.value(id, 0)? {
        Value::Omitted => 1.,
        Value::Enum(s) => match s.as_str() {
            "MILLI" => 0.001,
            "CENTI" => 0.01,
            "MICRO" => 1e-6,
            "KILO" => 1e3,
            _ => return Err(invalid(id)),
        },
        _ => return Err(invalid(id)),
    })
}

fn conversion(
    kind: Dimension,
    d: &Document,
    id: u32,
    parts: &[Record],
    r: &Record,
) -> Result<(f64, u32)> {
    let named = parts
        .iter()
        .find(|p| p.name == "NAMED_UNIT")
        .ok_or_else(|| invalid(id))?;
    // NAMED_UNIT dimensions may be derived by the conversion-based subtype.
    // The conversion chain below still has to terminate in the same unit kind.
    match named.value(id, 0)? {
        Value::Derived => (),
        Value::Ref(dims) => {
            let exponents = single(d, *dims)?;
            if exponents.name != "DIMENSIONAL_EXPONENTS"
                || exponents.args.len() != 7
                || exponents.number(*dims, 0)? != if kind == Dimension::Length { 1. } else { 0. }
                || exponents.args[1..].iter().any(|x| x != &Value::Real(0.))
            {
                return Err(invalid(*dims));
            }
        }
        _ => return Err(invalid(id)),
    }
    if !matches!(r.args.as_slice(), [Value::Text(_), Value::Ref(_)]) {
        return Err(invalid(id));
    }
    let m = r.link(id, 1)?;
    let factor = single(d, m)?;
    if factor.args.len() != 2
        || !matches!(
            (kind, factor.name.as_str()),
            (_, "MEASURE_WITH_UNIT")
                | (Dimension::Length, "LENGTH_MEASURE_WITH_UNIT")
                | (Dimension::Angle, "PLANE_ANGLE_MEASURE_WITH_UNIT")
        )
    {
        return Err(invalid(m));
    }
    measure(factor, m, kind)
}

fn resolve(
    d: &Document,
    kind: Dimension,
    ids: &[u32],
    contexts: &[(u32, Vec<u32>)],
) -> Result<(f64, BTreeMap<u32, f64>)> {
    let mut factors = BTreeMap::new();
    let mut pending = BTreeMap::new();
    let mut bases = BTreeSet::new();
    for &id in ids {
        let parts = &d.data[&id];
        let mut defs = parts
            .iter()
            .filter(|r| matches!(r.name.as_str(), "SI_UNIT" | "CONVERSION_BASED_UNIT"));
        let def = defs.next().ok_or_else(|| invalid(id))?;
        if defs.next().is_some() {
            return Err(invalid(id));
        }
        if def.name == "SI_UNIT" {
            let si = match kind {
                Dimension::Length => metres(def, id)?,
                Dimension::Angle if matches!(def.args.as_slice(),[Value::Omitted,Value::Enum(s)] if s=="RADIAN") => {
                    1.
                }
                _ => return Err(invalid(id)),
            };
            factors.insert(id, si);
        } else {
            let (n, base) = conversion(kind, d, id, parts, def)?;
            bases.insert(base);
            pending.insert(id, (n, base));
        }
    }
    // Pop links as we walk to the SI base. Revisiting a popped unit
    // before its factor is known indicates a cycle.
    while let Some(&root) = pending.keys().next() {
        let mut id = root;
        let mut path = Vec::new();
        while let Some((n, base)) = pending.remove(&id) {
            path.push((id, n));
            id = base;
        }
        let mut scale = *factors.get(&id).ok_or_else(|| invalid(id))?;
        for (key, n) in path.into_iter().rev() {
            scale *= n;
            if !scale.is_finite() || scale <= 0. {
                return Err(invalid(key));
            }
            factors.insert(key, scale);
        }
    }
    let mut selected = Vec::new();
    if contexts.is_empty() {
        // Small files can omit contexts entirely. Intermediate units
        // in conversion chains are not additional geometry scales.
        selected.extend(factors.keys().filter(|i| !bases.contains(i)).copied());
    } else {
        for (id, refs) in contexts {
            let mut matches = refs.iter().copied().filter(|i| factors.contains_key(i));
            selected.push(matches.next().ok_or_else(|| invalid(*id))?);
            if matches.next().is_some() {
                return Err(invalid(*id));
            }
        }
    }
    let first = selected
        .first()
        .ok_or(Error::Unsupported("missing unit".into()))?;
    let scale = factors[first];
    if selected.iter().any(|i| factors[i] != scale) {
        return Err(Error::Unsupported("multiple unit contexts".into()));
    }
    Ok((scale, factors))
}

pub(super) fn units(d: &Document) -> Result<(f64, f64, f64)> {
    Ok(with_lengths(d)?.0)
}
type Context = ((f64, f64, f64), BTreeMap<u32, f64>);
pub(super) fn with_lengths(d: &Document) -> Result<Context> {
    // Auxiliary presentation/placement contexts need not use the units or
    // uncertainty of the actual B-rep. Select contexts of representations
    // containing supported topology; retain the context-free fallback.
    let mut active = BTreeSet::new();
    for (&id, parts) in &d.data {
        if parts.iter().any(|p| p.name == "DRAUGHTING_MODEL") {
            continue;
        }
        for r in parts {
            if !matches!(
                r.name.as_str(),
                "ADVANCED_BREP_SHAPE_REPRESENTATION"
                    | "SHAPE_REPRESENTATION"
                    | "MANIFOLD_SURFACE_SHAPE_REPRESENTATION"
            ) {
                continue;
            }
            let r = if r.args.is_empty() {
                parts
                    .iter()
                    .find(|p| p.name == "REPRESENTATION")
                    .ok_or_else(|| invalid(id))?
            } else {
                r
            };
            if r.links(id, 1)?.iter().any(|item| {
                d.data.get(item).is_some_and(|parts| {
                    parts.iter().any(|p| {
                        matches!(
                            p.name.as_str(),
                            "MANIFOLD_SOLID_BREP" | "BREP_WITH_VOIDS" | "SHELL_BASED_SURFACE_MODEL"
                        )
                    })
                })
            }) {
                active.insert(r.link(id, 2)?);
            }
        }
    }
    let mut assignments = BTreeSet::new();
    let mut contexts = Vec::new();
    let mut lengths = Vec::new();
    let mut angles = Vec::new();
    for (&id, parts) in &d.data {
        for r in parts {
            match r.name.as_str() {
                "GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT"
                    if active.is_empty() || active.contains(&id) =>
                {
                    assignments.extend(r.links(id, 0)?)
                }
                "GLOBAL_UNIT_ASSIGNED_CONTEXT" if active.is_empty() || active.contains(&id) => {
                    contexts.push((id, r.links(id, 0)?))
                }
                "PLANE_ANGLE_UNIT" => angles.push(id),
                "LENGTH_UNIT" => lengths.push(id),
                _ => (),
            }
        }
    }
    let (scale, factors) = resolve(d, Dimension::Length, &lengths, &contexts)?;
    let radians = if angles.is_empty() {
        1.
    } else {
        if angles.iter().any(|id| factors.contains_key(id)) {
            return Err(Error::Unsupported("incompatible unit types".into()));
        }
        resolve(d, Dimension::Angle, &angles, &contexts)?.0
    };
    let mut linear = None;
    for id in assignments {
        let r = single(d, id)?;
        if r.name != "UNCERTAINTY_MEASURE_WITH_UNIT" {
            return Err(invalid(id));
        }
        let (n, unit) = measure(r, id, Dimension::Length)?;
        let value = n * factors.get(&unit).ok_or_else(|| invalid(id))?;
        if !value.is_finite() || value <= 0. || linear.is_some_and(|other| other != value) {
            return Err(Error::Invalid(
                id,
                "invalid or conflicting length uncertainty",
            ));
        }
        linear = Some(value);
    }
    Ok(((scale, radians, linear.unwrap_or(tol::LINEAR)), factors))
}

pub(super) fn magnitude(d: &Document, id: u32, lengths: &BTreeMap<u32, f64>) -> Result<f64> {
    let r = single(d, id)?;
    if r.name != "LENGTH_MEASURE_WITH_UNIT" {
        return Err(invalid(id));
    }
    let (n, unit) = measure(r, id, Dimension::Length)?;
    Ok(n * lengths.get(&unit).ok_or_else(|| invalid(id))?)
}
