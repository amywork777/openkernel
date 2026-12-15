//! Schema 12006 records. Indices refer to the enclosing Part, not entity IDs.
use crate::{text::Reader, Error, Result};
use std::fmt::Write;

pub type Index = u32;
pub type Vector = [f64; 3];

pub(crate) trait Field: Sized {
    fn read(input: &mut Reader<'_>) -> Result<Self>;
    fn emit(&self, out: &mut String) -> Result<()>;
}

impl Field for u32 {
    fn read(input: &mut Reader<'_>) -> Result<Self> {
        // Null pointers and small flags dominate topology records.
        if let [digit @ b'0'..=b'9', b' ', ..] = input.0.as_bytes() {
            let n = (digit - b'0') as u32;
            input.0 = &input.0[2..];
            return Ok(n);
        }
        input.number()
    }
    fn emit(&self, out: &mut String) -> Result<()> {
        if *self < 10 {
            out.push((b'0' + *self as u8) as char);
            out.push(' ');
        } else {
            write!(out, "{self} ").unwrap();
        }
        Ok(())
    }
}

fn real(value: f64) -> Result<f64> {
    if value.is_finite() && value != -3.14158e13 {
        Ok(value)
    } else {
        Err(Error::Syntax("non-finite or reserved real"))
    }
}

impl Field for f64 {
    fn read(input: &mut Reader<'_>) -> Result<Self> {
        real(input.number()?)
    }
    fn emit(&self, out: &mut String) -> Result<()> {
        // Axis-aligned models use these components throughout.
        // The integer spellings are exact, including the sign of zero.
        match *self {
            0. if self.is_sign_negative() => out.push_str("-0 "),
            0. => out.push_str("0 "),
            1. => out.push_str("1 "),
            -1. => out.push_str("-1 "),
            x => write!(out, "{:e} ", real(x)?).unwrap(),
        }
        Ok(())
    }
}

impl Field for Vector {
    fn read(input: &mut Reader<'_>) -> Result<Self> {
        Ok([f64::read(input)?, f64::read(input)?, f64::read(input)?])
    }
    fn emit(&self, out: &mut String) -> Result<()> {
        for n in self {
            n.emit(out)?;
        }
        Ok(())
    }
}

impl Field for Option<f64> {
    fn read(input: &mut Reader<'_>) -> Result<Self> {
        if input.0.starts_with('?') {
            input.take(1)?;
            Ok(None)
        } else {
            f64::read(input).map(Some)
        }
    }
    fn emit(&self, out: &mut String) -> Result<()> {
        if let Some(n) = self {
            n.emit(out)?
        } else {
            out.push('?');
        }
        Ok(())
    }
}

macro_rules! flag {
    ($name:ident, $a:ident = $first:literal, $b:ident = $second:literal) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $name {
            $a,
            $b,
        }
        impl Field for $name {
            fn read(input: &mut Reader<'_>) -> Result<Self> {
                match input.take(1)? {
                    $first => Ok(Self::$a),
                    $second => Ok(Self::$b),
                    _ => Err(Error::Syntax(stringify!($name))),
                }
            }
            fn emit(&self, out: &mut String) -> Result<()> {
                out.push_str(match self {
                    Self::$a => $first,
                    Self::$b => $second,
                });
                Ok(())
            }
        }
    };
}

pub use openkernel_topo::Sense;

impl Field for Sense {
    fn read(input: &mut Reader<'_>) -> Result<Self> {
        Sense::from_char(input.take(1)?.as_bytes()[0] as char).ok_or(Error::Syntax("sense"))
    }
    fn emit(&self, out: &mut String) -> Result<()> {
        out.push(self.as_char());
        Ok(())
    }
}
flag!(Material, Solid = "S", Void = "V");
flag!(Logical, True = "T", False = "F");

// Original and extended B-surface domains (printed pp. 70–72).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub original: [f64; 4],
    pub extended: Option<[f64; 4]>,
}
impl Field for Bounds {
    fn read(input: &mut Reader<'_>) -> Result<Self> {
        let read = |r: &mut Reader<'_>| -> Result<_> {
            Ok([f64::read(r)?, f64::read(r)?, f64::read(r)?, f64::read(r)?])
        };
        let original = read(input)?;
        let extended = if input.0.starts_with("????") {
            input.take(4)?;
            None
        } else {
            Some(read(input)?)
        };
        Ok(Self { original, extended })
    }
    fn emit(&self, out: &mut String) -> Result<()> {
        for v in self
            .original
            .into_iter()
            .chain(self.extended.into_iter().flatten())
        {
            v.emit(out)?
        }
        if self.extended.is_none() {
            out.push_str("????")
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Boundaries {
    pub original: [u8; 4],
    pub extended: Option<[u8; 4]>,
    pub helical: bool,
}
impl Field for Boundaries {
    fn read(input: &mut Reader<'_>) -> Result<Self> {
        let read = |r: &mut Reader<'_>| -> Result<_> {
            let b = r.take(4)?.as_bytes();
            if !b.iter().all(|c| b"BPDC".contains(c)) {
                return Err(Error::Syntax("surface boundary flag"));
            }
            Ok([b[0], b[1], b[2], b[3]])
        };
        let original = read(input)?;
        let extended = if input.0.starts_with("????") {
            input.take(4)?;
            None
        } else {
            Some(read(input)?)
        };
        let helical = match input.take(4)? {
            "????" => false,
            "H???" => true,
            _ => return Err(Error::Unsupported("derived surface form")),
        };
        Ok(Self {
            original,
            extended,
            helical,
        })
    }
    fn emit(&self, out: &mut String) -> Result<()> {
        for c in self
            .original
            .into_iter()
            .chain(self.extended.unwrap_or(*b"????"))
        {
            out.push(char::from(c))
        }
        out.push_str(if self.helical { "H???" } else { "????" });
        Ok(())
    }
}

type Tolerance = Option<f64>;
type OptionalPoint = Option<Vector>;
impl Field for OptionalPoint {
    fn read(input: &mut Reader<'_>) -> Result<Self> {
        if input.0.starts_with('?') {
            input.take(1)?;
            Ok(None)
        } else {
            Vector::read(input).map(Some)
        }
    }
    fn emit(&self, out: &mut String) -> Result<()> {
        if let Some(p) = self {
            p.emit(out)?;
        } else {
            out.push('?');
        }
        Ok(())
    }
}
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum Status {
    Valid,
    Invalid,
    Unchecked,
}
impl Field for Status {
    fn read(input: &mut Reader<'_>) -> Result<Self> {
        match input.take(1)? {
            "U" => Ok(Self::Unchecked),
            "V" => Ok(Self::Valid),
            "I" => Ok(Self::Invalid),
            _ => Err(Error::Syntax("offset check status")),
        }
    }
    fn emit(&self, out: &mut String) -> Result<()> {
        out.push(match self {
            Self::Unchecked => 'U',
            Self::Valid => 'V',
            Self::Invalid => 'I',
        });
        Ok(())
    }
}
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum LimitKind {
    Help,
    Arbitrary,
    Terminator,
}
impl Field for LimitKind {
    fn read(input: &mut Reader<'_>) -> Result<Self> {
        match input.take(1)? {
            "H" => Ok(Self::Help),
            "L" => Ok(Self::Arbitrary),
            "T" => Ok(Self::Terminator),
            _ => Err(Error::Syntax("intersection limit")),
        }
    }
    fn emit(&self, out: &mut String) -> Result<()> {
        out.push(match self {
            Self::Help => 'H',
            Self::Arbitrary => 'L',
            Self::Terminator => 'T',
        });
        Ok(())
    }
}
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct Rolling;
impl Field for Rolling {
    fn read(input: &mut Reader<'_>) -> Result<Self> {
        match input.take(1)? {
            "R" => Ok(Self),
            "E" => Err(Error::Unsupported("cliff-edge blend")),
            _ => Err(Error::Syntax("blend type")),
        }
    }
    fn emit(&self, out: &mut String) -> Result<()> {
        out.push('R');
        Ok(())
    }
}
type Entries = [Index; 20];
type Actions = [u32; 8];
type Owners = [Logical; 14];
// Only pointer fields use the file index space. Entity IDs and counts must
// survive even when no record has the same numerical index.
macro_rules! resolve_field {
    ($field:ident, Index, $resolve:ident) => {
        $resolve($field)
    };
    ($field:ident, Entries, $resolve:ident) => {
        $field.iter_mut().for_each(&mut $resolve)
    };
    ($field:ident, $ty:ident, $resolve:ident) => {
        let _ = $field;
    };
}

// The worked 12006 stream (p. 12) goes straight from actions to owner
// flags. Accept the catalogue's field-name link (p. 103) as well.
macro_rules! read_field {
    (edge, Index, $r:ident, $isolated:ident) => {{
        let edge = Index::read($r)?;
        $isolated = edge == 0;
        edge
    }};
    (sense, Sense, $r:ident, $isolated:ident) => {
        if $isolated && $r.0.starts_with('?') {
            // A vertex loop has no directed edge. The in-memory placeholder
            // is never used for traversal and older files spelled it '+'.
            $r.take(1)?;
            Sense::Positive
        } else {
            Sense::read($r)?
        }
    };
    (fields, Index, $r:ident, $isolated:ident) => {
        if $r.0.starts_with(['T', 'F']) {
            0
        } else {
            Index::read($r)?
        }
    };
    ($name:ident, $ty:ident, $r:ident, $isolated:ident) => {
        <$ty>::read($r)?
    };
}

macro_rules! emit_field {
    (sense, $out:ident, $value:ident, $node:ident) => {
        if matches!($node, Node::Fin { edge: 0, .. }) {
            $out.push('?')
        } else {
            $value.emit($out)?
        }
    };
    (fields, $out:ident, $value:ident, $node:ident) => {
        if *$value != 0 {
            $value.emit($out)?;
        }
    };
    ($name:ident, $out:ident, $value:ident, $node:ident) => {
        $value.emit($out)?
    };
}

// Define each field order once for both directions.
macro_rules! records {
    ($($tag:literal => $kind:ident { $($name:ident : $ty:ident),* $(,)? }),* $(,)?) => {
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub enum Node {
            $($kind { $($name: $ty),* }),+
        }
        impl Node {
            pub(crate) fn read(tag: u32, input: &mut Reader<'_>) -> Result<Self> {
                let mut isolated = false;
                match tag {
                    $($tag => Ok(Self::$kind { $($name: read_field!($name, $ty, input, isolated)),* })),+,
                    _ => Err(Error::Unsupported("node type")),
                }
            }
            pub(crate) fn resolve_pointers(&mut self, mut resolve:impl FnMut(&mut Index)) {
                match self {
                    $(Self::$kind { $($name),* } => {
                        $(resolve_field!($name, $ty, resolve);)*
                    }),+
                }
            }
            pub(crate) fn emit(&self, index: Index, tail:Option<&crate::attribute::Payload>, out: &mut String) -> Result<()> {
                match self {
                    $(Self::$kind { $($name),* } => {
                        out.push_str(concat!(stringify!($tag)," "));
                        if $tag==74 {out.push_str("20 ");}else if let Some(payload)=tail{write!(out,"{} ",payload.len()).unwrap();}
                        index.emit(out)?;
                        $(emit_field!($name, out, $name, self);)*
                        if let Some(payload)=tail{payload.emit(out)?;}
                    }),+
                }
                Ok(())
            }
        }
    };
}

records! {
    10 => Assembly {highest_id:u32,attributes:Index,lists:Index,list:Index,surfaces:Index,curves:Index,points:Index,key:Index,size:f64,resolution:f64,instance:Index,next:Index,previous:Index,state:u32,owner:Index,kind:u32,first:Index},
    11 => Instance {id:u32,attributes:Index,kind:u32,part:Index,transform:Index,assembly:Index,next:Index,previous:Index,next_use:Index,previous_use:Index},
    100 => Transform {id:u32,owner:Index,next:Index,previous:Index,x:Vector,y:Vector,z:Vector,translation:Vector,scale:f64,flags:u32,perspective:OptionalPoint},
    12 => Body {
        highest_id:u32, attributes:Index, lists:Index, construction_surfaces:Index,
        construction_curves:Index, construction_points:Index, key:Index,
        size:f64, resolution:f64, instance:Index, next:Index, previous:Index,
        state:u32, owner:Index, kind:u32, nominal:u32, shell:Index, surfaces:Index,
        curves:Index, points:Index, regions:Index, edges:Index, vertices:Index,
    },
    13 => Shell { id:u32, attributes:Index, body:Index, next:Index, back:Index,
        wires:Index, vertex:Index, region:Index, front:Index },
    14 => Face { id:u32, attributes:Index, tolerance:Tolerance, next:Index,
        previous:Index, loops:Index, back:Index, surface:Index, sense:Sense,
        next_on_surface:Index, previous_on_surface:Index, next_front:Index,
        previous_front:Index, front:Index },
    15 => Loop { id:u32, attributes:Index, fin:Index, face:Index, next:Index },
    16 => Edge { id:u32, attributes:Index, tolerance:Tolerance, fin:Index,
        previous:Index, next:Index, curve:Index, next_on_curve:Index,
        previous_on_curve:Index, body:Index },
    17 => Fin { attributes:Index, parent_loop:Index, next:Index, previous:Index,
        vertex:Index, other:Index, edge:Index, curve:Index, next_at_vertex:Index, sense:Sense },
    18 => Vertex { id:u32, attributes:Index, fin:Index, previous:Index, next:Index,
        point:Index, tolerance:Tolerance, body:Index },
    19 => Region { id:u32, attributes:Index, body:Index, next:Index, previous:Index,
        shell:Index, material:Material },
    29 => Point { id:u32, attributes:Index, owner:Index, next:Index, previous:Index, position:Vector },
    38 => Intersection {id:u32,attributes:Index,owner:Index,next:Index,previous:Index,dependent:Index,sense:Sense,first:Index,second:Index,chart:Index,start:Index,end:Index},
    40 => Chart {base:f64,scale:f64,count:u32,chord:Tolerance,angle:Tolerance,error_u:Tolerance,error_v:Tolerance},
    41 => Limit{kind:LimitKind},
    30 => Line { id:u32, attributes:Index, owner:Index, next:Index, previous:Index,
        dependent:Index, sense:Sense, origin:Vector, direction:Vector },
    31 => Circle { id:u32, attributes:Index, owner:Index, next:Index, previous:Index,
        dependent:Index, sense:Sense, center:Vector, normal:Vector, x_axis:Vector, radius:f64 },
    32 => Ellipse { id:u32, attributes:Index, owner:Index, next:Index, previous:Index,
        dependent:Index, center:Vector, sense:Sense, normal:Vector, x_axis:Vector, major_radius:f64, minor_radius:f64 },
    50 => Plane { id:u32, attributes:Index, owner:Index, next:Index, previous:Index,
        dependent:Index, sense:Sense, origin:Vector, normal:Vector, x_axis:Vector },
    51 => Cylinder { id:u32, attributes:Index, owner:Index, next:Index, previous:Index,
        dependent:Index, sense:Sense, origin:Vector, axis:Vector, radius:f64, x_axis:Vector },
    52 => Cone { id:u32, attributes:Index, owner:Index, next:Index, previous:Index,
        dependent:Index, sense:Sense, origin:Vector, axis:Vector, radius:f64, sin_half_angle:f64, cos_half_angle:f64, x_axis:Vector },
    53 => Sphere { id:u32, attributes:Index, owner:Index, next:Index, previous:Index,
        dependent:Index, sense:Sense, center:Vector, radius:f64, axis:Vector, x_axis:Vector },
    54 => Torus { id:u32, attributes:Index, owner:Index, next:Index, previous:Index,
        dependent:Index, sense:Sense, center:Vector, axis:Vector, major_radius:f64, minor_radius:f64, x_axis:Vector },
    56 => Blend {id:u32,attributes:Index,owner:Index,next:Index,previous:Index,dependent:Index,sense:Sense,
        kind:Rolling,first:Index,second:Index,spine:Index,a:f64,b:f64,weight_a:f64,weight_b:f64,
        boundary_a:Index,boundary_b:Index,start:Index,end:Index},
    59 => BlendBoundary {id:u32,attributes:Index,owner:Index,next:Index,previous:Index,dependent:Index,sense:Sense,side:u32,blend:Index},
    60 => Offset{id:u32,attributes:Index,owner:Index,next:Index,previous:Index,dependent:Index,sense:Sense,check:Status,exact:Logical,basis:Index,distance:f64,scale:Tolerance},
    67 => Sweep{id:u32,attributes:Index,owner:Index,next:Index,previous:Index,dependent:Index,sense:Sense,profile:Index,direction:Vector,scale:Tolerance},
    68 => Spin{id:u32,attributes:Index,owner:Index,next:Index,previous:Index,dependent:Index,sense:Sense,profile:Index,base:Vector,axis:Vector,start:OptionalPoint,end:OptionalPoint,start_param:Tolerance,end_param:Tolerance,x_axis:OptionalPoint,scale:Tolerance},
    70 => List { id:u32, owner:Index, next:Index, previous:Index, kind:u32,
        length:u32, capacity:u32, stride:u32, block:Index, finger:Index,
        position:u32, transient:Logical },
    79 => Name {},
    80 => Definition {next:Index,name:Index,token:u32,actions:Actions,fields:Index,owners:Owners},
    81 => Attribute {id:u32,definition:Index,owner:Index,next:Index,previous:Index,next_type:Index,previous_type:Index},
    82 => Integers {}, 83 => Reals {}, 84 => Characters {}, 85 => Positions {},
    86 => Vectors {}, 87 => Axes {}, 88 => Tags {}, 89 => Directions {},
    98 => Unicode {}, 99 => FieldNames {},
    90 => Group {id:u32,attributes:Index,owner:Index,next:Index,previous:Index,kind:u32,first:Index},
    91 => Member {label:u32,group:Index,owner:Index,next:Index,previous:Index,next_member:Index,previous_member:Index},
    102 => Key {},
    124 => BSurface {id:u32,attributes:Index,owner:Index,next:Index,previous:Index,dependent:Index,sense:Sense,nurbs:Index,data:Index},
    125 => SurfaceData { bounds:Bounds, check:u32, boundaries:Boundaries, analytic:Index, swept:Index, spun:Index, blend:Index },
    126 => SurfaceNet {pu:Logical,pv:Logical,du:u32,dv:u32,nu:u32,nv:u32,ku:u32,kv:u32,lu:u32,lv:u32,rational:Logical,cu:Logical,cv:Logical,form:u32,dim:u32,coords:Index,mu:Index,mv:Index,u:Index,v:Index},
    133 => Trim {id:u32,attributes:Index,owner:Index,next:Index,previous:Index,dependent:Index,sense:Sense,basis:Index,start:Vector,end:Vector,t0:f64,t1:f64},
    137 => SurfaceCurve {id:u32,attributes:Index,owner:Index,next:Index,previous:Index,dependent:Index,sense:Sense,surface:Index,uv:Index,original:Index,tolerance:Tolerance},
    141 => GeometricOwner {owner:Index,next:Index,previous:Index,shared:Index},
    134 => BCurve {id:u32,attributes:Index,owner:Index,next:Index,previous:Index,dependent:Index,sense:Sense,nurbs:Index,data:Index},
    163 => HelixCurve {origin:Vector,axis:Vector,point:Vector,hand:Sense,low:f64,high:f64,pitch:f64,tolerance:f64},
    184 => HelixSurface {origin:Vector,axis:Vector,hand:Sense,low:f64,high:f64,pitch:f64,gap:f64,tolerance:f64},
    135 => CurveData { check:u32, analytic:Index },
    136 => CurveNet {degree:u32,count:u32,dim:u32,len:u32,kind:u32,periodic:Logical,closed:Logical,rational:Logical,form:u32,coords:Index,mult:Index,knots:Index},
    74 => PointerBlock { used:u32, next:Index, entries:Entries },
}

macro_rules! array_field {
    ($name:ident,$default:expr,$len:literal) => {
        impl Field for $name {
            fn read(input: &mut Reader<'_>) -> Result<Self> {
                let mut result: Self = [$default; $len];
                for value in &mut result {
                    *value = Field::read(input)?;
                }
                Ok(result)
            }
            fn emit(&self, out: &mut String) -> Result<()> {
                for value in self {
                    value.emit(out)?;
                }
                Ok(())
            }
        }
    };
}
array_field!(Actions, 0, 8);
array_field!(Owners, Logical::False, 14);
array_field!(Entries, 0, 20);
