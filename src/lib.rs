use ff::Field;
use halo2_proofs::{
    circuit::{Layouter, SimpleFloorPlanner, Value},
    pasta::{EqAffine, Fp},
    plonk::{
        verify_proof, Advice, Circuit, Column, ConstraintSystem, Error, Expression, Fixed,
        SingleVerifier, VerifyingKey,
    },
    poly::{commitment::Params, Rotation},
    transcript::{Blake2bRead, Challenge255},
};

pub const K: u32 = 13;
pub const POINTS: usize = 5461;
pub const LINES: usize = 1490853;
pub const DOMAIN: usize = 8192;
pub fn points() -> impl Iterator<Item = usize> {
    (0..7).flat_map(|i| (1usize << (2 * i))..(2usize << (2 * i)))
}

// Two bits per coordinate, high digit first. a^2 = a+1.
fn alpha(x: usize) -> usize {
    let lo = x & 0x1555;
    let hi = (x >> 1) & 0x1555;
    hi | ((lo ^ hi) << 1)
}
pub fn lines(mut f: impl FnMut([usize; 5]) -> Result<(), Error>) -> Result<(), Error> {
    let mut n = 0;
    for i in 1..7 {
        for j in 0..i {
            let (a, b) = (1usize << (2 * i), 1usize << (2 * j));
            for x in a..2 * a {
                if x & (3 * b) != 0 {
                    continue;
                }
                for y in b..2 * b {
                    let t = alpha(y);
                    f([x, y, x ^ y, x ^ t, x ^ y ^ t])?;
                    n += 1;
                }
            }
        }
    }
    assert_eq!(n, LINES);
    Ok(())
}

// A fixed vector subspace of dimension D-2 is the centre of the cover.
// For each quotient line take its full inverse image and test all its lines.
const D: usize = 4;
const B: usize = 1 << (2 * (D - 2));
const WIDTH: usize = (16 * B - 1) / 3;
const LOCAL: usize = WIDTH * (WIDTH - 1) / 20;
const GROUP: usize = 3;
const Z: usize = LOCAL / GROUP;
const LEAD: usize = 3;
const START: usize = (POINTS + LEAD - 1) / LEAD;
const Q: usize = ((16384 / B) - 1) / 3;
const BLOCKS: usize = Q * (Q - 1) / 20;
fn vecs(n: usize) -> impl Iterator<Item = usize> {
    (0..n).flat_map(|i| (1usize << (2 * i))..(2usize << (2 * i)))
}
fn bases(n: usize) -> impl Iterator<Item = (usize, usize)> {
    (1..n).flat_map(|i| {
        (0..i).flat_map(move |j| {
            let (u, v) = (1usize << (2 * i), 1usize << (2 * j));
            (u..2 * u)
                .filter(move |x| x & (3 * v) == 0)
                .flat_map(move |x| (v..2 * v).map(move |y| (x, y)))
        })
    })
}
fn lift(p: usize, x: usize, y: usize) -> usize {
    let hi = match p / B {
        0 => 0,
        1 => y,
        4 => x,
        5 => x ^ y,
        6 => x ^ alpha(y),
        7 => x ^ y ^ alpha(y),
        _ => unreachable!(),
    };
    hi * B + (p % B)
}
fn local_lines() -> Vec<[usize; 5]> {
    let mut ix = [usize::MAX; DOMAIN];
    for (k, p) in vecs(D).enumerate() {
        ix[p] = k;
    }
    let out: Vec<_> = bases(D)
        .map(|(x, y)| [x, y, x ^ y, x ^ alpha(y), x ^ y ^ alpha(y)].map(|p| ix[p]))
        .collect();
    assert_eq!(out.len(), LOCAL);
    out
}
#[derive(Clone, Default)]
pub struct Colouring(pub Option<Vec<u8>>);
#[derive(Clone, Debug)]
pub struct Config {
    c: [Column<Advice>; WIDTH],
    inv: [Column<Advice>; Z],
    point: Column<Fixed>,
    block: Column<Fixed>,
}
impl Circuit<Fp> for Colouring {
    type Config = Config;
    type FloorPlanner = SimpleFloorPlanner;
    fn without_witnesses(&self) -> Self {
        Self::default()
    }
    fn configure(meta: &mut ConstraintSystem<Fp>) -> Config {
        assert_eq!(LOCAL % GROUP, 0);
        let c = std::array::from_fn(|_| meta.advice_column());
        for col in c {
            meta.enable_equality(col);
        }
        let inv = std::array::from_fn(|_| meta.advice_column());
        let point = meta.fixed_column();
        let block = meta.fixed_column();
        meta.create_gate("point colour", |m| {
            let q = m.query_fixed(point);
            c[..LEAD]
                .iter()
                .map(|&col| {
                    let x = m.query_advice(col, Rotation::cur());
                    q.clone()
                        * x.clone()
                        * (x.clone() - Expression::Constant(Fp::ONE))
                        * (x - Expression::Constant(Fp::from(6)))
                })
                .collect::<Vec<_>>()
        });
        let local = local_lines();
        meta.create_gate("whole projective subspace", |m| {
            let q = m.query_fixed(block);
            let u = c.map(|a| m.query_advice(a, Rotation::cur()));
            local
                .chunks_exact(GROUP)
                .enumerate()
                .map(|(k, chunk)| {
                    let mut product = m.query_advice(inv[k], Rotation::cur());
                    for &[a, b, c, d, e] in chunk {
                        let delta = u[b].clone() + u[c].clone() + u[d].clone() + u[e].clone()
                            - u[a].clone() * Fp::from(4);
                        product = product * delta;
                    }
                    q.clone() * (product - Expression::Constant(Fp::ONE))
                })
                .collect::<Vec<_>>()
        });
        Config {
            c,
            inv,
            point,
            block,
        }
    }
    fn synthesize(&self, conf: Config, mut lay: impl Layouter<Fp>) -> Result<(), Error> {
        let local = local_lines();
        let vp: Vec<_> = vecs(D).collect();
        assert_eq!(vp.len(), WIDTH);
        let inverse: Vec<_> = (0..49u64)
            .map(|n| (Fp::from(n) - Fp::from(24)).invert().unwrap_or(Fp::ZERO))
            .collect();
        lay.assign_region(
            || "public cover",
            |mut reg| {
                let mut cells = vec![None; DOMAIN];
                let val = |p: usize| {
                    self.0
                        .as_ref()
                        .map_or(Value::unknown(), |v| Value::known(Fp::from(v[p] as u64)))
                };
                for (i, p) in points().enumerate() {
                    if i % LEAD == 0 {
                        reg.assign_fixed(
                            || "point",
                            conf.point,
                            i / LEAD,
                            || Value::known(Fp::ONE),
                        )?;
                    }
                    cells[p] = Some(
                        reg.assign_advice(|| "label", conf.c[i % LEAD], i / LEAD, || val(p))?
                            .cell(),
                    );
                }
                for i in POINTS..START * LEAD {
                    reg.assign_advice(
                        || "padding",
                        conf.c[i % LEAD],
                        i / LEAD,
                        || Value::known(Fp::ZERO),
                    )?;
                }
                let mut row = START;
                for (x, y) in bases(9 - D) {
                    reg.assign_fixed(|| "block", conf.block, row, || Value::known(Fp::ONE))?;
                    let mut labels = [0i32; WIDTH];
                    for (i, &p) in vp.iter().enumerate() {
                        let v = lift(p, x, y);
                        let a =
                            reg.assign_advice(|| "point in block", conf.c[i], row, || val(v))?;
                        reg.constrain_equal(cells[v].unwrap(), a.cell())?;
                        if let Some(f) = &self.0 {
                            labels[i] = f[v] as i32;
                        }
                    }
                    for (k, chunk) in local.chunks_exact(GROUP).enumerate() {
                        reg.assign_advice(
                            || "certificate",
                            conf.inv[k],
                            row,
                            || {
                                self.0.as_ref().map_or(Value::unknown(), |_| {
                                    let mut z = Fp::ONE;
                                    for &[a, b, c, d, e] in chunk {
                                        let v = 24 + labels[b] + labels[c] + labels[d] + labels[e]
                                            - 4 * labels[a];
                                        z *= inverse.get(v as usize).copied().unwrap_or(Fp::ZERO);
                                    }
                                    Value::known(z)
                                })
                            },
                        )?;
                    }
                    row += 1;
                }
                assert_eq!(row, START + BLOCKS);
                Ok(())
            },
        )
    }
}
#[cfg(test)]
mod cover_tests {
    use super::*;
    fn code(mut t: [usize; 5]) -> u64 {
        t.sort_unstable();
        ((t[0] as u64) << 52)
            | ((t[1] as u64) << 39)
            | ((t[2] as u64) << 26)
            | ((t[3] as u64) << 13)
            | (t[4] as u64)
    }
    #[test]
    fn complete_cover() {
        let mut reference = Vec::with_capacity(LINES);
        lines(|p| {
            reference.push(code(p));
            Ok(())
        })
        .unwrap();
        reference.sort_unstable();
        let local = local_lines();
        let mut actual = Vec::with_capacity(BLOCKS * LOCAL);
        for (x, y) in bases(9 - D) {
            let row: Vec<_> = vecs(D).map(|p| lift(p, x, y)).collect();
            for &line in &local {
                actual.push(code(line.map(|i| row[i])));
            }
        }
        assert_eq!(actual.len(), BLOCKS * LOCAL);
        actual.sort_unstable();
        actual.dedup();
        assert_eq!(actual.len(), LINES);
        assert!(actual == reference);
        println!(
            "blocks={BLOCKS} local={LOCAL} distinct={LINES} width={WIDTH} z={Z} rows={} K={K}",
            START + BLOCKS
        );
    }
    #[test]
    fn anchor() {
        for mut n in 0..243 {
            let v: [i32; 5] = std::array::from_fn(|_| {
                let a = [0, 1, 6][n % 3];
                n /= 3;
                a
            });
            assert_eq!(
                4 * v[0] == v[1..].iter().sum::<i32>(),
                v.iter().all(|x| *x == v[0])
            );
        }
    }
}

pub fn check(params: &Params<EqAffine>, vk: &VerifyingKey<EqAffine>, proof: &[u8]) -> bool {
    let mut input = proof;
    let mut tr = Blake2bRead::<_, _, Challenge255<_>>::init(&mut input);
    verify_proof(params, vk, SingleVerifier::new(params), &[&[]], &mut tr).is_ok()
        && input.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pair_coverage() {
        let mut ids = [usize::MAX; DOMAIN];
        for (i, p) in points().enumerate() {
            ids[p] = i;
        }
        let mut seen = vec![false; POINTS * POINTS];
        let mut n = 0;
        lines(|ps| {
            for i in 0..5 {
                for j in 0..i {
                    let (a, b) = (ids[ps[i]], ids[ps[j]]);
                    assert!(a < POINTS && b < POINTS && a != b);
                    let k = a.min(b) * POINTS + a.max(b);
                    assert!(!seen[k]);
                    seen[k] = true;
                    n += 1;
                }
            }
            Ok(())
        })
        .unwrap();
        assert_eq!(n, POINTS * (POINTS - 1) / 2);
    }
    #[test]
    fn alphabet() {
        for mut n in 0..243 {
            let a: [u64; 5] = std::array::from_fn(|_| {
                let c = [0, 1, 6][n % 3];
                n /= 3;
                c
            });
            assert_eq!(
                [0, 5, 30].contains(&a.into_iter().sum()),
                a.iter().all(|x| *x == a[0])
            );
        }
    }
}
