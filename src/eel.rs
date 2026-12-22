//! CPU EEL statements. Memory is owned by a renderer, never by the process.
use crate::expr::{Expr, Inputs};
use anyhow::{ensure, Context, Result};

pub const VARS: usize = 256;
pub const STATEMENTS: usize = 512;
const CELLS: usize = 1 << 20;
const PAGE: usize = 1024;
const FUEL: usize = 2_000_000;
const ITERATIONS: usize = 4096;

#[derive(Default)]
pub struct Buffer(Vec<Option<Box<[f32; PAGE]>>>);
impl Buffer {
    fn get(&self, i: usize) -> f32 {
        self.0
            .get(i / PAGE)
            .and_then(Option::as_ref)
            .map_or(0., |p| p[i % PAGE])
    }
    fn put(&mut self, i: usize, v: f32) {
        if i >= CELLS {
            return;
        }
        if self.0.is_empty() {
            self.0.resize_with(CELLS / PAGE, || None);
        }
        self.0[i / PAGE].get_or_insert_with(|| Box::new([0.; PAGE]))[i % PAGE] = v;
    }
}
pub struct Global {
    regs: [f32; 100],
    shared: Buffer,
    fuel: usize,
    pub limited: bool,
}
impl Default for Global {
    fn default() -> Self {
        Self {
            regs: [0.; 100],
            shared: Buffer::default(),
            fuel: FUEL,
            limited: false,
        }
    }
}
impl Global {
    pub fn reset_budget(&mut self) {
        self.fuel = FUEL;
        self.limited = false;
    }
    fn charge(&mut self, n: usize) -> Option<()> {
        if self.fuel < n {
            self.fuel = 0;
            self.limited = true;
            return None;
        }
        self.fuel -= n;
        Some(())
    }
    pub fn reg(&self, i: usize) -> f32 {
        self.regs[i]
    }
    pub fn read(&self, local: &Buffer, shared: bool, index: f32) -> f32 {
        if index < 0. {
            return 0.;
        }
        (if shared { &self.shared } else { local }).get(index as usize)
    }
}
pub fn register(s: &str) -> Option<usize> {
    let digits = s.strip_prefix("reg")?;
    (digits.len() == 2 && digits.bytes().all(|c| c.is_ascii_digit()))
        .then(|| digits.parse().unwrap())
}
pub fn statements(s: &str) -> impl Iterator<Item = &str> {
    let mut depth = 0i32;
    s.split(move |c| {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        depth == 0 && matches!(c, ';' | '\n')
    })
    .map(str::trim)
    .filter(|s| !s.is_empty())
}
fn args(s: &str) -> Option<(&str, &str)> {
    let mut d = 0;
    for (i, c) in s.char_indices() {
        match c {
            '(' => d += 1,
            ')' => d -= 1,
            ',' if d == 0 => return Some((&s[..i], &s[i + 1..])),
            _ => {}
        }
    }
    None
}
fn call<'a>(s: &'a str, name: &str) -> Option<&'a str> {
    s.strip_prefix(name)?
        .trim_start()
        .strip_prefix('(')?
        .strip_suffix(')')
}
#[derive(Clone)]
enum Target {
    Slot(usize),
    Reg(usize),
    Cell(bool, Expr),
}
#[derive(Clone)]
pub struct Statement(Kind);
#[derive(Clone)]
enum Kind {
    Store(Target, Expr),
    StoreResult(Target, Box<Statement>),
    Sequence(Block),
    Memory { copy: bool, args: Box<[Expr; 3]> },
    Loop(Expr, Vec<Statement>),
    While(Option<Expr>, Vec<Statement>),
    Value(Expr),
}
pub type Block = Vec<Statement>;
impl Statement {
    pub fn compact_point(&mut self) {
        if let Kind::Store(Target::Slot(_), expr) = &mut self.0 {
            expr.compact_point();
        }
    }
}
pub(crate) fn eel_assignment(stmt: &str) -> Option<(&str, String)> {
    let (left, right) = stmt.split_once('=')?;
    let left = left.trim();
    let right = right.replace("$pi", "pi").replace("$e", "2.718281828");
    if let Some(op @ ('+' | '-' | '*' | '/' | '%' | '^')) = left.chars().last() {
        let name = left[..left.len() - 1].trim();
        return Some((name, format!("{name}{op}({right})")));
    }
    Some((left, right))
}

pub fn compile(
    s: &str,
    names: &mut Vec<String>,
    declare: Declare,
    projectm: bool,
) -> Result<Statement> {
    ensure!(s.len() <= 8192, "statement too long");
    let mut remaining = STATEMENTS;
    parse(s.trim(), names, declare, 0, &mut remaining, false, projectm)
}
type Declare = fn(&str, &mut Vec<String>) -> Result<(usize, usize)>;
fn parse(
    s: &str,
    names: &mut Vec<String>,
    declare: Declare,
    depth: usize,
    left: &mut usize,
    value: bool,
    projectm: bool,
) -> Result<Statement> {
    ensure!(depth < 12 && *left > 0, "EEL nesting or statement limit");
    *left -= 1;
    let s = s.trim();
    if projectm {
        if let Some(inner) = call(s, "assign") {
            let (dst, src) = args(inner).context("assign needs two arguments")?;
            return parse(
                &format!("{}={}", dst.trim(), src.trim()),
                names,
                declare,
                depth + 1,
                left,
                true,
                true,
            );
        }
        if let Some(inner) = call(s, "exec2").or_else(|| call(s, "exec3")) {
            let (first, rest) = args(inner).context("missing exec argument")?;
            let mut parts = vec![first];
            if s.starts_with("exec3") {
                let (second, last) = args(rest).context("missing third argument")?;
                parts.extend([second, last]);
            } else {
                parts.push(rest);
            }
            let block = parts
                .into_iter()
                .map(|part| parse(part, names, declare, depth + 1, left, true, true))
                .collect::<Result<_>>()?;
            return Ok(Statement(Kind::Sequence(block)));
        }
        if let Some(inner) = call(s, "freembuf") {
            // MemoryBuffer.c intentionally leaves the memory in place.
            return Ok(Statement(Kind::Value(Expr::script_expr(
                inner, names, true,
            )?)));
        }
        if let Some(inner) = call(s, "memcpy").or_else(|| call(s, "memset")) {
            let (dest, rest) = args(inner).context("missing memory arguments")?;
            let (source, count) = args(rest).context("missing memory count")?;
            let expr = |v: &str| Expr::script_expr(v, names, true);
            return Ok(Statement(Kind::Memory {
                copy: s.starts_with("memcpy"),
                args: Box::new([expr(dest)?, expr(source)?, expr(count)?]),
            }));
        }
    }
    let counted = call(s, "loop");
    if let Some(inner) = counted.or_else(|| call(s, "while")) {
        let mut condition = None;
        let (count, body) = if counted.is_some() {
            let (n, body) = args(inner).context("loop requires count and body")?;
            (Some(Expr::script_expr(n, names, projectm)?), body)
        } else {
            // The outer parentheses have already been removed. A closing
            // parenthesis at depth zero separates while(test)(body).
            let mut depth = 0;
            let split = inner.char_indices().find_map(|(i, c)| {
                match c {
                    '(' => depth += 1,
                    ')' if depth == 0 => return Some(i),
                    ')' => depth -= 1,
                    _ => {}
                }
                None
            });
            if let Some(i) = split {
                condition = Some(Expr::script_expr(&inner[..i], names, projectm)?);
                (
                    None,
                    inner[i + 1..]
                        .trim_start()
                        .strip_prefix('(')
                        .context("expected while body")?,
                )
            } else {
                (None, inner)
            }
        };
        let body = body.trim();
        let body = body
            .strip_prefix('(')
            .and_then(|b| b.strip_suffix(')'))
            .unwrap_or(body);
        let block = statements(body)
            .map(|line| parse(line, names, declare, depth + 1, left, true, projectm))
            .collect::<Result<Vec<_>>>()?;
        ensure!(!block.is_empty(), "empty loop");
        return Ok(Statement(match count {
            Some(n) => Kind::Loop(n, block),
            None => Kind::While(condition, block),
        }));
    }
    if value
        && (!s.contains('=')
            || s.split_once('=')
                .is_some_and(|(l, r)| l.ends_with(['<', '>', '!']) || r.starts_with('=')))
    {
        return Ok(Statement(Kind::Value(Expr::script_expr(
            s, names, projectm,
        )?)));
    }
    let (lhs, rhs) = eel_assignment(s).context("expected assignment")?;
    let mut visible = names.len();
    let target = if let Some(i) = register(lhs) {
        Target::Reg(i)
    } else if let Some(index) = call(lhs, "megabuf").or_else(|| call(lhs, "gmegabuf")) {
        Target::Cell(
            lhs.starts_with('g'),
            Expr::script_expr(index, names, projectm)?,
        )
    } else {
        let (slot, count) = declare(lhs, names)?;
        visible = count;
        Target::Slot(slot)
    };
    if projectm
        && ["assign", "memcpy", "memset", "freembuf", "exec2", "exec3"]
            .iter()
            .any(|op| call(rhs.trim(), op).is_some())
    {
        let stmt = parse(&rhs, names, declare, depth + 1, left, true, true)?;
        return Ok(Statement(Kind::StoreResult(target, Box::new(stmt))));
    }
    Ok(Statement(Kind::Store(
        target,
        Expr::script_expr(&rhs, &names[..visible], projectm)?,
    )))
}

// projectm-eval MemoryBuffer.c copies forward in 65536-cell blocks, with
// memmove semantics within each block. Keep BelViz's own cell and fuel caps.
fn memory_op(
    local: &mut Buffer,
    g: &mut Global,
    copy: bool,
    [dst, src, len]: [f32; 3],
) -> Option<f32> {
    let offset = |v: f32| ((v as f64 + 0.0001) as i32) as i64;
    let (mut d, mut s, mut count) = (offset(dst), if copy { offset(src) } else { 0 }, offset(len));
    if s < 0 {
        count += s;
        d -= s;
        s = 0;
    }
    if d < 0 {
        count += d;
        s -= d;
        d = 0;
    }
    let (mut d, mut s) = (d as usize, s as usize);
    let count = count.max(0) as usize;
    let mut n = count
        .min(CELLS.saturating_sub(d))
        .min(CELLS.saturating_sub(s));
    if n < count {
        g.limited = true;
    }
    g.charge(n)?;
    const BLOCK: usize = 65536;
    while n > 0 {
        let chunk = n.min(BLOCK - d % BLOCK).min(BLOCK - s % BLOCK);
        for k in 0..chunk {
            let i = if copy && d > s { chunk - 1 - k } else { k };
            let v = if copy { local.get(s + i) } else { src };
            local.put(d + i, v);
        }
        n -= chunk;
        d += chunk;
        s += chunk;
    }
    Some(dst)
}

pub fn run(
    block: &[Statement],
    input: &Inputs,
    slots: &mut [f32],
    local: &mut Buffer,
    g: &mut Global,
) -> Option<f32> {
    let mut result = 0.;
    for Statement(stmt) in block {
        g.charge(1)?;
        match stmt {
            Kind::Sequence(body) => result = run(body, input, slots, local, g)?,
            Kind::Memory { copy, args } => {
                let mut values = [0.; 3];
                for (value, expr) in values.iter_mut().zip(args.iter()) {
                    g.charge(expr.cost())?;
                    *value = expr.eval_eel(input, slots, local, g);
                }
                result = memory_op(local, g, *copy, values)?;
            }
            Kind::Store(target, _) | Kind::StoreResult(target, _) => {
                result = match stmt {
                    Kind::Store(_, e) => {
                        g.charge(e.cost())?;
                        e.eval_eel(input, slots, local, g)
                    }
                    Kind::StoreResult(_, body) => {
                        run(std::slice::from_ref(body.as_ref()), input, slots, local, g)?
                    }
                    _ => unreachable!(),
                };
                match target {
                    Target::Slot(i) => slots[*i] = result,
                    Target::Reg(i) => g.regs[*i] = result,
                    Target::Cell(shared, index) => {
                        g.charge(index.cost())?;
                        let i = index.eval_eel(input, slots, local, g);
                        if i >= 0. {
                            (if *shared { &mut g.shared } else { &mut *local })
                                .put(i as usize, result);
                        }
                    }
                }
            }
            Kind::Value(e) => {
                g.charge(e.cost())?;
                result = e.eval_eel(input, slots, local, g);
            }
            Kind::Loop(e, body) => {
                g.charge(e.cost())?;
                let count = e.eval_eel(input, slots, local, g) as usize;
                if count > ITERATIONS {
                    g.limited = true;
                }
                for _ in 0..count.min(ITERATIONS) {
                    result = run(body, input, slots, local, g)?;
                }
            }
            Kind::While(condition, body) => {
                for i in 0..ITERATIONS {
                    if let Some(test) = condition {
                        g.charge(test.cost())?;
                        if test.eval_eel(input, slots, local, g).abs() <= 0.00001 {
                            break;
                        }
                    }
                    result = run(body, input, slots, local, g)?;
                    if condition.is_none() && result.abs() <= 0.00001 {
                        break;
                    }
                    if i + 1 == ITERATIONS {
                        g.limited = true;
                    }
                }
            }
        }
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn memory_overlap_and_budget() {
        let mut buf = Buffer::default();
        let mut g = Global::default();
        for i in 0..4 {
            buf.put(i, i as f32 + 1.);
        }
        assert_eq!(memory_op(&mut buf, &mut g, true, [1., 0., 4.]), Some(1.));
        assert_eq!([0, 1, 2, 3, 4].map(|i| buf.get(i)), [1., 1., 2., 3., 4.]);
        memory_op(&mut buf, &mut g, false, [1023., 5., 2.]).unwrap();
        assert_eq!([buf.get(1023), buf.get(1024)], [5., 5.]);
        g.fuel = 1;
        assert!(memory_op(&mut buf, &mut g, false, [1., 9., 10.]).is_none());
        assert_eq!(buf.get(1), 1.);
        assert!(g.limited);
    }
}
