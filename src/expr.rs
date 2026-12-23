// Compile once into postfix instructions. No parsing or allocation during draw.
use crate::eel::{Buffer, Global, VARS};
use anyhow::{bail, ensure, Context, Result};
pub const BUILTINS: &[&str] = &[
    "time",
    "dt",
    "bass",
    "mid",
    "treble",
    "pi",
    "beat",
    "frame",
    "bass_att",
    "mid_att",
    "treb_att",
    "vol",
    "vol_att",
    "aspectx",
    "aspecty",
    "fps",
    "progress",
    "time_of_day",
    "weekday",
    "month_day",
    "song_position",
    "song_duration",
    "song_playing",
    "level_left",
    "level_right",
    "wave_start",
];

// MilkDrop rand(n) returns an integer in [0,n). A separate generator per
// render thread avoids locking in the point loop.
fn random_index(limit: f32) -> f32 {
    if let Some(value) = crate::milk_seed::random(limit as u32) {
        return value as f32;
    }
    thread_local! { static SEED: std::cell::Cell<u32> = const { std::cell::Cell::new(0x91e10da5) }; }
    SEED.with(|seed| {
        let mut x = seed.get();
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        seed.set(x);
        (x % (limit as u32).max(1)) as f32
    })
}

#[derive(Clone, Copy)]
enum Op {
    Constant(f32),
    Input(usize),
    Variable(usize),
    SlotConst(u16, f32, fn(f32, f32) -> f32),
    Spectrum,
    Register(usize),
    Memory(bool),
    Random,
    If,
    SkipFalse(usize),
    Jump(usize),
    Unary(fn(f32) -> f32),
    Binary(fn(f32, f32) -> f32),
    Ternary(fn(f32, f32, f32) -> f32),
}
#[derive(Clone, Default)]
pub struct Expr(Vec<Op>, bool);

// Reduce pure constant subexpressions once. Each fragment leaves one value on
// the stack. Relative jumps remain valid when fragments are concatenated.
fn optimize(code: Vec<Op>) -> Vec<Op> {
    let mut parts: Vec<Vec<Op>> = Vec::new();
    for op in code {
        let arity = match op {
            Op::Register(_)
            | Op::Constant(_)
            | Op::Input(_)
            | Op::Variable(_)
            | Op::SlotConst(..) => {
                parts.push(vec![op]);
                continue;
            }
            Op::Binary(_) => 2,
            Op::Ternary(_) | Op::If => 3,
            Op::SkipFalse(_) | Op::Jump(_) => unreachable!(),
            _ => 1,
        };
        let start = parts.len() - arity;
        let mut constants = [0.; 3];
        let constant = parts[start..].iter().enumerate().all(|(i, part)| {
            if let [Op::Constant(v)] = part.as_slice() {
                constants[i] = *v;
                true
            } else {
                false
            }
        });
        if constant {
            let [a, b, c] = constants;
            let value = match op {
                Op::Unary(f) => f(a),
                Op::Binary(f) => f(a, b),
                Op::Ternary(f) => f(a, b, c),
                _ => f32::NAN,
            };
            if value.is_finite() {
                parts.truncate(start);
                parts.push(vec![Op::Constant(value)]);
                continue;
            }
        }
        if matches!(op, Op::If) {
            let no = parts.pop().unwrap();
            let yes = parts.pop().unwrap();
            let cond = parts.last_mut().unwrap();
            if let [Op::Constant(v)] = cond.as_slice() {
                *cond = if truth(*v) { yes } else { no };
            } else {
                cond.push(Op::SkipFalse(yes.len() + 1));
                cond.extend(yes);
                cond.push(Op::Jump(no.len()));
                cond.extend(no);
            }
        } else {
            let args = parts.split_off(start + 1);
            let dst = &mut parts[start];
            dst.extend(args.into_iter().flatten());
            dst.push(op);
        }
    }
    parts.pop().unwrap()
}

fn finite(v: f32) -> f32 {
    if v.is_finite() {
        v
    } else {
        0.
    }
}
fn truth(v: f32) -> bool {
    v.abs() > 0.00001
}

pub struct Inputs<'a> {
    values: [f32; 26],
    pub vars: [f32; VARS],
    bands: &'a [f32; 64],
}
impl<'a> Inputs<'a> {
    pub fn set_clock(&mut self, fps: f32, progress: f32) {
        self.values[15] = fps;
        self.values[16] = progress;
    }
    /// The time on the wall: seconds since midnight, the weekday (Sunday is 0) and the day of the month.
    pub fn set_now(&mut self, now: [f32; 3]) {
        self.values[17..20].copy_from_slice(&now);
    }
    /// Seconds into the song playing and its length, 0 when unknown.
    pub fn set_song(&mut self, song: [f32; 2]) {
        self.values[20..22].copy_from_slice(&song);
    }
    /// Whether the song plays, and how loud its left and right channels are just now (RMS, 0 to 1).
    pub fn set_playing(&mut self, playing: bool, [left, right]: [f32; 2]) {
        self.values[22..25].copy_from_slice(&[playing as u8 as f32, left, right]);
    }
    /// Where a picture of `wave()` starts to stand still; see `wave_start` in lib.rs.
    pub fn set_wave_start(&mut self, sample: f32) {
        self.values[25] = sample;
    }
    /// The last one holds the weekday and, eight to a day, the day of the month.
    pub fn clock(&self) -> [f32; 4] {
        let v = &self.values;
        [v[15], v[16], v[17], v[18] + 8. * v[19]]
    }
    pub fn set_size(&mut self, size: [u32; 2]) {
        let (w, h) = (size[0].max(1) as f32, size[1].max(1) as f32);
        self.values[13] = (h / w).max(1.);
        self.values[14] = (w / h).max(1.);
    }
    pub fn set_levels(&mut self, levels: crate::milk_audio::Levels) {
        self.values[2..5].copy_from_slice(&levels[..3]);
        self.values[8..13].copy_from_slice(&levels[3..]);
    }
    pub fn attenuation(&self) -> [f32; 4] {
        [
            self.values[8],
            self.values[9],
            self.values[10],
            self.values[12],
        ]
    }
    pub fn volume(&self) -> f32 {
        self.values[11]
    }
    pub fn bass(&self) -> f32 {
        self.values[2]
    }
    pub fn pixel_inputs(&self) -> [f32; 4] {
        [
            self.values[3],
            self.values[4],
            self.values[6],
            self.values[7],
        ]
    }
    pub fn dt(&self) -> f32 {
        self.values[1]
    }
    pub fn beat(&self) -> bool {
        self.values[6] != 0.
    }
    pub fn tick(&mut self, beat: bool, frame: u64) {
        self.values[6] = beat as u8 as f32;
        self.values[7] = frame as f32;
    }
    pub fn new(time: f32, dt: f32, bass: f32, bands: &'a [f32; 64]) -> Self {
        let peak = |s: &[f32]| s.iter().copied().fold(0., f32::max);
        let mid = peak(&bands[16..44]);
        let high = peak(&bands[44..]);
        let vol = (bass + mid + high) * 0.333;
        Self {
            values: [
                time,
                dt,
                bass,
                mid,
                high,
                std::f32::consts::PI,
                0.,
                0.,
                bass,
                mid,
                high,
                vol,
                vol,
                1.,
                1.,
                60.,
                0.,
                0.,
                0.,
                1.,
                0.,
                0.,
                1.,
                0.,
                0.,
                0.,
            ],
            vars: [0.; VARS],
            bands,
        }
    }
}

const LIMIT: usize = 128;
const EEL_LIMIT: usize = 256;
impl Expr {
    pub fn number(x: f32) -> Self {
        Self(vec![Op::Constant(x)], true)
    }
    pub fn compile(source: &str, names: &[String]) -> Result<Self> {
        let code = Self::parse(source, names, false, false, false)?.code;
        let literal = matches!(code.as_slice(), [Op::Constant(_)]);
        Ok(Self(optimize(code), literal))
    }
    #[cfg(test)]
    pub fn eel(source: &str, names: &[String]) -> Result<Self> {
        Self::script_expr(source, names, false)
    }
    pub fn script_expr(source: &str, names: &[String], projectm: bool) -> Result<Self> {
        let expanded;
        let source = if source.contains('$') {
            expanded = source.replace("$pi", "pi").replace("$e", "2.718281828");
            &expanded
        } else {
            source
        };
        Ok(Self(
            optimize(Self::parse(source, names, false, true, projectm)?.code),
            false,
        ))
    }
    // Fuse common point expressions such as equal(it, 23). Restrict this
    // pass to straight-line code so relative branch destinations stay valid.
    pub fn compact_point(&mut self) {
        if self
            .0
            .iter()
            .any(|op| matches!(op, Op::Jump(_) | Op::SkipFalse(_)))
        {
            return;
        }
        let mut written = 0;
        for i in 0..self.0.len() {
            let op = self.0[i];
            if let Op::Binary(f) = op {
                if let [.., Op::Variable(slot), Op::Constant(rhs)] = self.0[..written] {
                    if let Ok(slot) = u16::try_from(slot) {
                        written -= 1;
                        self.0[written - 1] = Op::SlotConst(slot, rhs, f);
                        continue;
                    }
                }
            }
            self.0[written] = op;
            written += 1;
        }
        self.0.truncate(written);
    }
    pub fn cost(&self) -> usize {
        self.0.len()
    }
    fn parse<'a>(
        source: &'a str,
        names: &'a [String],
        gpu: bool,
        eel: bool,
        projectm: bool,
    ) -> Result<Parser<'a>> {
        ensure!(source.len() <= 1024, "formula too long");
        let mut p = Parser {
            rest: source,
            projectm,
            eel,
            names,
            code: Vec::new(),
            operators: gpu.then(Vec::new),
        };
        p.parse(0, 0)?;
        ensure!(p.rest.trim().is_empty(), "unexpected text: {}", p.rest);
        ensure!(
            p.code.len() <= if eel { EEL_LIMIT } else { LIMIT },
            "too many instructions"
        );
        Ok(p)
    }
    pub fn validate(&self, name: &str, min: f32, max: f32) -> Result<()> {
        if let (true, [Op::Constant(x)]) = (self.1, self.0.as_slice()) {
            ensure!((min..=max).contains(x), "{name} must be in [{min},{max}]");
        }
        Ok(())
    }
    pub fn eval(&self, input: &Inputs) -> f32 {
        self.eval_slots(input, &input.vars)
    }
    pub fn eval_slots(&self, input: &Inputs, slots: &[f32]) -> f32 {
        self.evaluate(input, slots, None)
    }
    pub fn eval_eel(&self, input: &Inputs, slots: &[f32], local: &Buffer, g: &Global) -> f32 {
        self.evaluate(input, slots, Some((local, g)))
    }
    fn evaluate(&self, input: &Inputs, slots: &[f32], memory: Option<(&Buffer, &Global)>) -> f32 {
        match self.0.as_slice() {
            [Op::Constant(v)] => *v,
            [Op::Input(i)] => finite(input.values[*i]),
            [Op::Variable(i)] => finite(slots[*i]),
            code if code.len() <= 16 => self.execute::<16>(input, slots, memory),
            code if code.len() <= LIMIT => self.execute::<LIMIT>(input, slots, memory),
            _ => self.execute::<EEL_LIMIT>(input, slots, memory),
        }
    }
    fn execute<const SIZE: usize>(
        &self,
        input: &Inputs,
        slots: &[f32],
        memory: Option<(&Buffer, &Global)>,
    ) -> f32 {
        let mut stack = [0f32; SIZE];
        let mut n = 0;
        let mut pc = 0;
        while pc < self.0.len() {
            let op = self.0[pc];
            pc += 1;
            let v = match op {
                Op::Constant(x) => x,
                Op::Input(i) => input.values[i],
                Op::Variable(i) => slots[i],
                Op::SlotConst(i, rhs, f) => {
                    let lhs = slots[usize::from(i)];
                    if !lhs.is_finite() {
                        return 0.;
                    }
                    f(lhs, rhs)
                }
                Op::Register(i) => memory.unwrap().1.reg(i),
                Op::Memory(shared) => {
                    n -= 1;
                    let (local, g) = memory.unwrap();
                    g.read(local, shared, stack[n])
                }
                Op::If => unreachable!(),
                Op::SkipFalse(offset) => {
                    n -= 1;
                    if !truth(stack[n]) {
                        pc += offset;
                    }
                    continue;
                }
                Op::Jump(offset) => {
                    pc += offset;
                    continue;
                }
                Op::Random => {
                    n -= 1;
                    random_index(stack[n])
                }
                Op::Spectrum => {
                    n -= 1;
                    input.bands[(stack[n] as usize).min(63)]
                }
                Op::Unary(f) => {
                    n -= 1;
                    f(stack[n])
                }
                Op::Binary(f) => {
                    n -= 2;
                    f(stack[n], stack[n + 1])
                }
                Op::Ternary(f) => {
                    n -= 3;
                    f(stack[n], stack[n + 1], stack[n + 2])
                }
            };
            if !v.is_finite() {
                return 0.;
            }
            stack[n] = v;
            n += 1;
        }
        stack[0]
    }
}
struct Parser<'a> {
    projectm: bool,
    eel: bool,
    rest: &'a str,
    names: &'a [String],
    code: Vec<Op>,
    operators: Option<Vec<&'a str>>,
}
impl Parser<'_> {
    fn eat(&mut self, c: char) -> bool {
        self.rest = self.rest.trim_start();
        if let Some(tail) = self.rest.strip_prefix(c) {
            self.rest = tail;
            true
        } else {
            false
        }
    }
    fn parse(&mut self, min_prec: u8, depth: u8) -> Result<()> {
        ensure!(depth < 32, "formula nested too deeply");
        if self.eat('(') {
            self.parse(0, depth + 1)?;
            ensure!(self.eat(')'), "expected )");
        } else if self.projectm && self.eat('!') {
            self.parse(13, depth + 1)?;
            self.code.push(Op::Unary(|x| (!truth(x)) as u8 as f32));
            if let Some(ops) = &mut self.operators {
                ops.push("bnot");
            }
        } else if self.eat('+') {
            self.parse(15, depth + 1)?;
        } else if self.eat('-') {
            self.parse(15, depth + 1)?;
            self.code.push(Op::Unary(|x| -x));
            if let Some(ops) = &mut self.operators {
                ops.push("neg");
            }
        } else {
            let s = self.rest;
            if s.starts_with(|c: char| c.is_ascii_digit() || c == '.') {
                let len = s
                    .bytes()
                    .enumerate()
                    .take_while(|&(i, c)| {
                        c.is_ascii_digit()
                            || matches!(c, b'.' | b'e' | b'E')
                            || (i > 0
                                && matches!(c, b'+' | b'-')
                                && matches!(s.as_bytes()[i - 1], b'e' | b'E'))
                    })
                    .count();
                let x = s[..len].parse::<f32>()?;
                ensure!(x.is_finite(), "invalid number");
                self.code.push(Op::Constant(x));
                self.rest = &s[len..];
            } else {
                let len = s
                    .bytes()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == b'_')
                    .count();
                ensure!(len > 0, "expected expression near {s}");
                let name = &s[..len];
                self.rest = &s[len..];
                if let Some(i) = crate::eel::register(name).filter(|_| self.eel) {
                    self.code.push(Op::Register(i));
                } else if let Some(i) = self.names.iter().position(|v| v == name) {
                    // A preset may assign to pi, as projectM allows.
                    self.code.push(Op::Variable(i));
                } else if name == "pi" {
                    self.code.push(Op::Constant(std::f32::consts::PI));
                } else if let Some(i) = BUILTINS.iter().position(|v| *v == name).filter(|i| {
                    if self.projectm {
                        *i < 17
                    } else {
                        *i < 15 || *i >= 17
                    }
                }) {
                    self.code.push(Op::Input(i));
                } else if self.operators.is_some()
                    && !self.rest.trim_start().starts_with('(')
                    && crate::eel::register(name).is_none()
                    && !matches!(name, "meshx" | "meshy" | "pixelsx" | "pixelsy" | "progress")
                {
                    // Only the MilkDrop pixel translator records operators.
                    // EEL creates a zero-valued local on first read.
                    self.code.push(Op::Constant(0.));
                } else {
                    let op = match name {
                        "megabuf" | "gmegabuf" if self.eel => Op::Memory(name.starts_with('g')),
                        "if" => Op::If,
                        "band" => Op::Binary(|a, b| (truth(a) && truth(b)) as u8 as f32),
                        "bor" => Op::Binary(|a, b| (truth(a) || truth(b)) as u8 as f32),
                        "bnot" => Op::Unary(|x| (!truth(x)) as u8 as f32),
                        "sigmoid" => Op::Binary(|x, k| 1. / (1. + (-x * k).exp())),
                        "floor" => Op::Unary(f32::floor),
                        "ceil" => Op::Unary(f32::ceil),
                        "rand" if self.operators.is_none() => Op::Random,
                        "above" => Op::Binary(|a, b| (a > b) as u8 as f32),
                        "below" => Op::Binary(|a, b| (a < b) as u8 as f32),
                        "equal" => Op::Binary(|a, b| ((a - b).abs() < 0.00001) as u8 as f32),
                        "sqr" => Op::Unary(|x| x * x),
                        "int" => Op::Unary(f32::trunc),
                        "sign" => Op::Unary(|x| if x == 0. { 0. } else { x.signum() }),
                        "atan2" => Op::Binary(f32::atan2),
                        "atan" => Op::Unary(f32::atan),
                        "tan" => Op::Unary(f32::tan),
                        "asin" => Op::Unary(f32::asin),
                        "acos" => Op::Unary(f32::acos),
                        "exp" => Op::Unary(f32::exp),
                        "log" => Op::Unary(f32::ln),
                        "log10" => Op::Unary(f32::log10),
                        "sin" => Op::Unary(f32::sin),
                        "cos" => Op::Unary(f32::cos),
                        "abs" => Op::Unary(f32::abs),
                        "sqrt" if self.projectm => Op::Unary(|x| x.abs().sqrt()),
                        "invsqrt" if self.projectm => Op::Unary(|x| {
                            // projectm-eval TreeFunctions.c, double precision, one Newton step.
                            let x = x as f64;
                            let y = f64::from_bits(
                                0x5fe6eb50c7b537a9u64.wrapping_sub(x.to_bits() >> 1),
                            );
                            (y * (1.5 - 0.5 * x * y * y)) as f32
                        }),
                        "sqrt" => Op::Unary(f32::sqrt),
                        "min" => Op::Binary(f32::min),
                        "max" => Op::Binary(f32::max),
                        "pow" => Op::Binary(f32::powf),
                        "spectrum" => Op::Spectrum,
                        "lerp" => Op::Ternary(|a, b, t| a + (b - a) * t),
                        "clamp" => Op::Ternary(|x, a, b| x.max(a).min(b)),
                        _ => bail!("unknown name: {name}"),
                    };
                    let arity = match op {
                        Op::Binary(_) => 2,
                        Op::Ternary(_) | Op::If => 3,
                        _ => 1,
                    };
                    ensure!(self.eat('('), "expected ( after {name}");
                    for i in 0..arity {
                        ensure!(i == 0 || self.eat(','), "missing argument for {name}");
                        self.parse(0, depth + 1)?;
                    }
                    ensure!(self.eat(')'), "expected ) after {name}");
                    self.code.push(op);
                    if let Some(ops) = &mut self.operators {
                        ops.push(name);
                    }
                }
            }
        }
        loop {
            self.rest = self.rest.trim_start();
            let symbol = ["==", "!=", ">=", "<=", "&&", "||", "<<", ">>"]
                .into_iter()
                .find(|op| self.rest.starts_with(op))
                .unwrap_or_else(|| self.rest.get(..1).unwrap_or(""));
            let (prec, op): (u8, fn(f32, f32) -> f32) = match symbol {
                "||" => (0, |a, b| (truth(a) || truth(b)) as u8 as f32),
                "&&" => (1, |a, b| (truth(a) && truth(b)) as u8 as f32),
                "==" => (2, |a, b| ((a - b).abs() < 0.00001) as u8 as f32),
                "!=" => (2, |a, b| ((a - b).abs() >= 0.00001) as u8 as f32),
                "<" => (3, |a, b| (a < b) as u8 as f32),
                ">" => (3, |a, b| (a > b) as u8 as f32),
                "<=" => (3, |a, b| (a <= b) as u8 as f32),
                ">=" => (3, |a, b| (a >= b) as u8 as f32),
                // EEL2 bitwise operators work on integers.
                "&" => (4, |a, b| ((a as i32) & (b as i32)) as f32),
                "|" => (4, |a, b| ((a as i32) | (b as i32)) as f32),
                "<<" => (5, |a, b| {
                    ((a as i32).wrapping_shl((b as i32).clamp(0, 31) as u32)) as f32
                }),
                ">>" => (5, |a, b| ((a as i32) >> (b as i32).clamp(0, 31)) as f32),
                "+" => (6, |a, b| a + b),
                "-" => (6, |a, b| a - b),
                "*" => (7, |a, b| a * b),
                "/" => (7, |a, b| a / b),
                "%" if self.projectm => (7, |a, b| {
                    (a as i64).checked_rem(b as i64).unwrap_or(0) as f32
                }),
                "%" => (7, |a, b| a.trunc().abs() % b.trunc().abs().max(1.)),
                "^" => (8, f32::powf),
                _ => break,
            };
            // Compiler.y uses distinct tiers for &, |, equality and comparisons.
            // Keep the original BelViz precedence for native formulas.
            let prec = if self.projectm {
                match symbol {
                    "||" => 1,
                    "&&" => 2,
                    "|" => 3,
                    "&" => 4,
                    "==" | "!=" => 5,
                    ">" | ">=" => 6,
                    "<" | "<=" => 7,
                    "<<" | ">>" => 8,
                    "+" | "-" => 9,
                    "*" | "/" => 10,
                    "%" => 11,
                    "^" => 14,
                    _ => unreachable!(),
                }
            } else {
                prec
            };
            if prec < min_prec {
                break;
            }
            self.rest = &self.rest[symbol.len()..];
            self.parse(prec + 1, depth + 1)?;
            self.code.push(Op::Binary(op));
            if let Some(ops) = &mut self.operators {
                ops.push(symbol);
            }
        }
        if self.projectm && min_prec == 0 && self.eat('?') {
            self.parse(0, depth + 1)?;
            ensure!(self.eat(':'), "missing : in conditional");
            self.parse(0, depth + 1)?;
            self.code.push(Op::If);
            if let Some(ops) = &mut self.operators {
                ops.push("if");
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compact_point_preserves_results_and_branches() {
        let input = Inputs::new(0., 0., 0., &[0.; 64]);
        for src in ["above(it,1)+equal(it,23)", "if(it,it*2,it+3)"] {
            let expr = Expr::eel(src, &["it".into()]).unwrap();
            let mut compact = expr.clone();
            compact.compact_point();
            assert_eq!(
                compact.cost(),
                if src.starts_with("if") {
                    expr.cost()
                } else {
                    3
                }
            );
            for it in [0., 1., 23., f32::INFINITY] {
                assert_eq!(
                    expr.eval_slots(&input, &[it]),
                    compact.eval_slots(&input, &[it])
                );
            }
        }
    }
    #[test]
    fn comparison_random_sequence() {
        let input = Inputs::new(0., 0., 0., &[0.; 64]);
        let rand = Expr::eel("rand(100)", &[]).unwrap();
        let mut stream = crate::milk_seed::Stream::new(1, "eel");
        let _scope = crate::milk_seed::Scope::enter(&mut stream);
        assert_eq!(
            std::array::from_fn(|_| rand.eval(&input)),
            [15., 7., 94., 93., 50., 0.]
        );
    }
    #[test]
    fn projectm_grammar_against_eval_22fb0cf() {
        let input = Inputs::new(0., 0., 0., &[0.; 64]);
        for (src, want) in [
            ("8*5%3", 16.),
            ("-5%3", -2.),
            ("1|2&4", 1.),
            ("1&3==1", 0.),
            ("1>2<3", 0.),
            ("!2^0", 0.),
            ("2^3^2", 64.),
            ("sqrt(-9)", 3.),
            ("0?1:1?2:3", 2.),
            ("invsqrt(4)", 0.4991540713559_f64 as f32),
        ] {
            assert_eq!(
                Expr::script_expr(src, &[], true).unwrap().eval(&input),
                want,
                "{src}"
            );
        }
        assert_eq!(Expr::compile("8*5%3", &[]).unwrap().eval(&input), 1.);
        assert_eq!(Expr::compile("-5%3", &[]).unwrap().eval(&input), 2.);
    }
    #[test]
    fn formulas() {
        let mut bands = [0.; 64];
        bands[20] = 0.5;
        bands[63] = 0.25;
        let mut input = Inputs::new(1., 0.01, 0.75, &bands);
        input.set_size([640, 360]);
        let eval = |s| Expr::compile(s, &[]).unwrap().eval(&input);
        assert_eq!(eval("if(bass,if(beat,1/0,7),sqrt(-1))"), 7.);
        assert_eq!(eval("2+if(beat,1/0,if(mid,3,4))*2"), 8.);
        assert_eq!(eval("band(bnot(0),bor(-1,0))"), 1.);
        assert_eq!(eval("sigmoid(0,3)+ceil(.1)+floor(-.1)"), 0.5);
        assert_eq!(Expr::compile("time+sin(2*pi)", &[]).unwrap().0.len(), 3);
        assert!(matches!(
            Expr::compile("rand(2)", &[]).unwrap().0.last(),
            Some(Op::Random)
        ));
        assert_eq!(eval("if(+bass>=0.5,2*3^2,0) == 18"), 1.);
        assert_eq!(eval("1!=1.000001"), 0.);
        assert_eq!(eval("(0&(3*2-0.5))+0.5"), 0.5);
        assert_eq!(eval("(6&3)+(4|1)+(1<<3)"), 15.);
        assert_eq!(eval("1&&0||1"), 1.);
        assert_eq!(eval("rand(0)"), 0.);
        let n = eval("rand(100)");
        assert!(n.fract() == 0. && (0.0..100.0).contains(&n));
        assert_eq!(eval("1 - 2*3 + 4/2"), -3.);
        assert_eq!(eval("-(bass + mid) * 2 + treble"), -2.25);
        assert_eq!(eval("clamp(lerp(0, 2, spectrum(20)),0,.9)"), 0.9);
        assert_eq!(eval("sin(time*pi/2) + 1e-2 - dt"), 1.);
        assert_eq!(eval("1/0"), 0.);
        assert_eq!(eval("sqrt(-1)"), 0.);
        assert_eq!(eval("aspectx"), 1.);
        assert!((eval("aspecty") - 640. / 360.).abs() < 0.00001);
    }
    #[test]
    fn invalid() {
        for s in [
            "",
            "bass +",
            "xyz",
            "1 + )",
            "max(1)",
            "cos(2,3)",
            "1 2",
            "π",
            &"-".repeat(40),
            &"1+".repeat(600),
        ] {
            assert!(Expr::compile(s, &[]).is_err(), "{s}");
        }
    }
}

// Emit only parsed numeric operations and compiler-owned symbols. Each operation
// has one temporary so repeated subexpressions never expand exponentially.
impl Expr {
    pub fn wgsl(
        source: &str,
        names: &[String],
        symbols: &[String],
        statement: usize,
    ) -> Result<(String, String)> {
        use std::fmt::Write;
        let parsed = Self::parse(source, names, true, false, true)?;
        let mut operators = parsed.operators.unwrap().into_iter();
        let mut stack = Vec::<String>::new();
        let mut code = String::new();
        for (i, op) in parsed.code.into_iter().enumerate() {
            let arity = match op {
                Op::Constant(n) => {
                    stack.push(format!("{n:?}f"));
                    continue;
                }
                Op::Variable(index) => {
                    stack.push(symbols[index].clone());
                    continue;
                }
                Op::Input(index) => {
                    stack.push(
                        [
                            "frame.time",
                            "frame.motion.x",
                            "frame.bass",
                            "frame.audio.x",
                            "frame.audio.y",
                            "3.14159265f",
                            "frame.audio.z",
                            "frame.audio.w",
                            "frame.attenuated.x",
                            "frame.attenuated.y",
                            "frame.attenuated.z",
                            "((frame.bass+frame.audio.x+frame.audio.y)*0.333)",
                            "frame.attenuated.w",
                            "max(frame.size.y/frame.size.x,1.)",
                            "max(frame.size.x/frame.size.y,1.)",
                            "frame.clock.x",
                            "frame.clock.y",
                            "frame.clock.z",
                            "(frame.clock.w%8.)",
                            "floor(frame.clock.w*0.125)",
                        ][index]
                            .into(),
                    );
                    continue;
                }
                Op::SlotConst(..)
                | Op::Register(_)
                | Op::Memory(_)
                | Op::Random
                | Op::Jump(_)
                | Op::SkipFalse(_) => {
                    bail!("CPU-only operation")
                }
                Op::Spectrum | Op::Unary(_) => 1,
                Op::Binary(_) => 2,
                Op::Ternary(_) | Op::If => 3,
            };
            let args = stack.split_off(stack.len() - arity);
            let name = operators.next().context("missing operator")?;
            let a = &args[0];
            let b = args.get(1).map(String::as_str).unwrap_or("");
            let c = args.get(2).map(String::as_str).unwrap_or("");
            let rhs = match name {
                "band" => format!("select(0.,1.,abs({a})>0.00001 && abs({b})>0.00001)"),
                "bor" => format!("select(0.,1.,abs({a})>0.00001 || abs({b})>0.00001)"),
                "bnot" => format!("select(0.,1.,abs({a})<=0.00001)"),
                "sigmoid" => format!("1./(1.+exp(-({a})*{b}))"),
                "floor" | "ceil" => format!("{name}({a})"),
                "neg" => format!("-({a})"),
                "+" | "-" | "*" => format!("{a} {name} {b}"),
                "%" => format!("trunc({a}) % max(1.,abs(trunc({b})))"),
                "invsqrt" => format!("inverseSqrt(max(1e-30,{a}))"),
                "&&" => format!("select(0.,1.,abs({a})>0.00001 && abs({b})>0.00001)"),
                "||" => format!("select(0.,1.,abs({a})>0.00001 || abs({b})>0.00001)"),
                "&" => format!("f32(i32(clamp({a},-2147483000.,2147483000.)) & i32(clamp({b},-2147483000.,2147483000.)))"),
                "|" => format!("f32(i32(clamp({a},-2147483000.,2147483000.)) | i32(clamp({b},-2147483000.,2147483000.)))"),
                "<<" => format!("f32(i32(clamp({a},-2147483000.,2147483000.)) << u32(clamp({b},0.,31.)))"),
                ">>" => format!("f32(i32(clamp({a},-2147483000.,2147483000.)) >> u32(clamp({b},0.,31.)))"),
                "/" => format!("md_div({a},{b})"),
                "if" => format!("select({c},{b},abs({a})>0.00001)"),
                "above" => format!("select(0.,1.,{a}>{b})"),
                "below" => format!("select(0.,1.,{a}<{b})"),
                "<" | ">" | "<=" | ">=" => format!("select(0.,1.,{a} {name} {b})"),
                "!=" => format!("select(0.,1.,abs({a}-{b})>=0.00001)"),
                "==" | "equal" => format!("select(0.,1.,abs({a}-{b})<0.00001)"),
                "sqr" => format!("{a}*{a}"),
                "int" => format!("trunc({a})"),
                "lerp" => format!("mix({a},{b},{c})"),
                "clamp" => format!("min(max({a},{b}),{c})"),
                "spectrum" => format!("spectrum(u32(clamp({a},0.,63.)))"),
                "log10" => format!("log(max({a},1e-20))/2.3025851"),
                "log" => format!("log(max({a},1e-20))"),
                "^" | "pow" => format!("md_pow({a},{b})"),
                "sqrt" => format!("sqrt(abs({a}))"),
                "asin" | "acos" => format!("{name}(clamp({a},-1.,1.))"),
                "sin" | "cos" | "tan" | "atan" | "atan2" | "exp" | "abs" | "sign" | "min"
                | "max" => format!("{name}({})", args.join(",")),
                _ => bail!("unsupported GPU operation {name}"),
            };
            let id = format!("md_t{statement}_{i}");
            writeln!(code, "    let {id}:f32 = {rhs};")?;
            stack.push(id);
        }
        Ok((code, stack.pop().context("missing result")?))
    }
}
