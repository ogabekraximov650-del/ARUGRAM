//! UZ: SQL leksemalash va tahlil (SQLite'ga yaqin kichik to'plam). EN: SQL lexer + parser for a small SQLite-like subset. RU: лексер и парсер небольшого подмножества SQL.
use crate::value::Value;

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Ident(String),
    Num(String),
    Str(String),
    Param,
    Sym(&'static str),
    Eof,
}

pub fn lex(s: &str) -> Result<Vec<Tok>, String> {
    let b: Vec<char> = s.chars().collect();
    let mut i = 0;
    let mut out = vec![];
    while i < b.len() {
        let c = b[i];
        if c.is_whitespace() { i += 1; continue; }
        if c == '-' && b.get(i + 1) == Some(&'-') {
            while i < b.len() && b[i] != '\n' { i += 1; }
            continue;
        }
        if c.is_ascii_alphabetic() || c == '_' {
            let st = i;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == '_') { i += 1; }
            out.push(Tok::Ident(b[st..i].iter().collect()));
            continue;
        }
        if c.is_ascii_digit() || (c == '.' && b.get(i + 1).map_or(false, |x| x.is_ascii_digit())) {
            let st = i;
            while i < b.len() && (b[i].is_ascii_digit() || b[i] == '.') { i += 1; }
            if i < b.len() && (b[i] == 'e' || b[i] == 'E') {
                let mut j = i + 1;
                if j < b.len() && (b[j] == '+' || b[j] == '-') { j += 1; }
                if j < b.len() && b[j].is_ascii_digit() {
                    i = j;
                    while i < b.len() && b[i].is_ascii_digit() { i += 1; }
                }
            }
            out.push(Tok::Num(b[st..i].iter().collect()));
            continue;
        }
        if c == '\'' {
            i += 1;
            let mut st = String::new();
            loop {
                match b.get(i) {
                    None => return Err("yopilmagan matn (unterminated string)".into()),
                    Some('\'') => {
                        if b.get(i + 1) == Some(&'\'') { st.push('\''); i += 2; } else { i += 1; break; }
                    }
                    Some(&ch) => { st.push(ch); i += 1; }
                }
            }
            out.push(Tok::Str(st));
            continue;
        }
        if c == '"' || c == '`' {
            let q = c;
            i += 1;
            let st = i;
            while i < b.len() && b[i] != q { i += 1; }
            if i >= b.len() { return Err("yopilmagan nom (unterminated identifier)".into()); }
            out.push(Tok::Ident(b[st..i].iter().collect()));
            i += 1;
            continue;
        }
        if c == '?' { out.push(Tok::Param); i += 1; continue; }
        let two: String = b[i..(i + 2).min(b.len())].iter().collect();
        let sym2: Option<&'static str> = match two.as_str() { "<=" => Some("<="), ">=" => Some(">="), "!=" => Some("!="), "<>" => Some("!="), "==" => Some("="), _ => None };
        if let Some(s2) = sym2 { out.push(Tok::Sym(s2)); i += 2; continue; }
        let s1: &'static str = match c {
            '(' => "(", ')' => ")", ',' => ",", ';' => ";", '*' => "*", '+' => "+", '-' => "-", '/' => "/", '%' => "%",
            '=' => "=", '<' => "<", '>' => ">", '.' => ".",
            _ => return Err(format!("noma'lum belgi (unexpected character) '{}'", c)),
        };
        out.push(Tok::Sym(s1));
        i += 1;
    }
    out.push(Tok::Eof);
    Ok(out)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ty { Int, Real, Text, Blob, Any }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BinOp { Eq, Ne, Lt, Le, Gt, Ge, And, Or, Add, Sub, Mul, Div, Mod }

#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Lit(Value),
    Col(String),
    ColIdx(usize),
    Param(usize),
    Bin(Box<Expr>, BinOp, Box<Expr>),
    Not(Box<Expr>),
    Neg(Box<Expr>),
    IsNull(Box<Expr>, bool),
    Like(Box<Expr>, Box<Expr>, bool),
    In(Box<Expr>, Vec<Expr>, bool),
    Func(String, Vec<Expr>, bool),
}

#[derive(Clone, Debug)]
pub struct ColDef { pub name: String, pub ty: Ty, pub pk: bool, pub notnull: bool, pub unique: bool, pub default: Value }

#[derive(Clone, Debug)]
pub enum SelItem { Star, Expr(Expr, Option<String>) }

#[derive(Clone, Debug)]
pub struct Select {
    pub items: Vec<SelItem>,
    pub table: Option<String>,
    pub wher: Option<Expr>,
    pub order: Vec<(Expr, bool)>,
    pub limit: Option<Expr>,
    pub offset: Option<Expr>,
}

#[derive(Clone, Debug)]
pub enum Stmt {
    CreateTable { name: String, cols: Vec<ColDef>, if_not_exists: bool },
    CreateIndex { name: String, table: String, col: String, unique: bool, if_not_exists: bool },
    DropTable { name: String, if_exists: bool },
    Insert { table: String, cols: Option<Vec<String>>, rows: Vec<Vec<Expr>> },
    Select(Select),
    Update { table: String, sets: Vec<(String, Expr)>, wher: Option<Expr> },
    Delete { table: String, wher: Option<Expr> },
    Begin,
    Commit,
    Rollback,
}

struct P { t: Vec<Tok>, p: usize, np: usize }

fn is_kw(t: &Tok, k: &str) -> bool { matches!(t, Tok::Ident(s) if s.eq_ignore_ascii_case(k)) }

type R<T> = Result<T, String>;

impl P {
    fn peek(&self) -> &Tok { &self.t[self.p] }
    fn next(&mut self) -> Tok { let t = self.t[self.p].clone(); if self.p < self.t.len() - 1 { self.p += 1; } t }
    fn kw(&self, k: &str) -> bool { is_kw(self.peek(), k) }
    fn eat_kw(&mut self, k: &str) -> bool { if self.kw(k) { self.p += 1; true } else { false } }
    fn expect_kw(&mut self, k: &str) -> R<()> { if self.eat_kw(k) { Ok(()) } else { Err(format!("'{}' kutilgan edi, topildi {:?}", k, self.peek())) } }
    fn sym(&self, s: &str) -> bool { matches!(self.peek(), Tok::Sym(x) if *x == s) }
    fn eat_sym(&mut self, s: &str) -> bool { if self.sym(s) { self.p += 1; true } else { false } }
    fn expect_sym(&mut self, s: &str) -> R<()> { if self.eat_sym(s) { Ok(()) } else { Err(format!("'{}' kutilgan edi, topildi {:?}", s, self.peek())) } }
    fn ident(&mut self) -> R<String> {
        match self.next() { Tok::Ident(s) => Ok(s), t => Err(format!("nom kutilgan edi, topildi {:?}", t)) }
    }

    fn stmt(&mut self) -> R<Stmt> {
        if self.eat_kw("CREATE") {
            let unique = self.eat_kw("UNIQUE");
            if self.eat_kw("INDEX") {
                let ine = self.if_not_exists()?;
                let name = self.ident()?;
                self.expect_kw("ON")?;
                let table = self.ident()?;
                self.expect_sym("(")?;
                let col = self.ident()?;
                self.expect_sym(")")?;
                return Ok(Stmt::CreateIndex { name, table, col, unique, if_not_exists: ine });
            }
            if unique { return Err("UNIQUE dan keyin INDEX kerak".into()); }
            self.expect_kw("TABLE")?;
            let ine = self.if_not_exists()?;
            let name = self.ident()?;
            self.expect_sym("(")?;
            let mut cols: Vec<ColDef> = vec![];
            loop {
                if self.kw("PRIMARY") {
                    self.next();
                    self.expect_kw("KEY")?;
                    self.expect_sym("(")?;
                    let c = self.ident()?;
                    self.expect_sym(")")?;
                    match cols.iter_mut().find(|x| x.name.eq_ignore_ascii_case(&c)) { Some(x) => x.pk = true, None => return Err(format!("PRIMARY KEY ustuni yo'q: {}", c)) }
                } else {
                    cols.push(self.coldef()?);
                }
                if self.eat_sym(",") { continue; }
                self.expect_sym(")")?;
                break;
            }
            return Ok(Stmt::CreateTable { name, cols, if_not_exists: ine });
        }
        if self.eat_kw("DROP") {
            self.expect_kw("TABLE")?;
            let ie = if self.eat_kw("IF") { self.expect_kw("EXISTS")?; true } else { false };
            return Ok(Stmt::DropTable { name: self.ident()?, if_exists: ie });
        }
        if self.eat_kw("INSERT") {
            self.expect_kw("INTO")?;
            let table = self.ident()?;
            let mut cols = None;
            if self.eat_sym("(") {
                let mut v = vec![];
                loop { v.push(self.ident()?); if self.eat_sym(",") { continue; } self.expect_sym(")")?; break; }
                cols = Some(v);
            }
            self.expect_kw("VALUES")?;
            let mut rows = vec![];
            loop {
                self.expect_sym("(")?;
                let mut r = vec![];
                loop { r.push(self.expr()?); if self.eat_sym(",") { continue; } self.expect_sym(")")?; break; }
                rows.push(r);
                if self.eat_sym(",") { continue; }
                break;
            }
            return Ok(Stmt::Insert { table, cols, rows });
        }
        if self.eat_kw("SELECT") { return Ok(Stmt::Select(self.select()?)); }
        if self.eat_kw("UPDATE") {
            let table = self.ident()?;
            self.expect_kw("SET")?;
            let mut sets = vec![];
            loop {
                let c = self.ident()?;
                self.expect_sym("=")?;
                sets.push((c, self.expr()?));
                if self.eat_sym(",") { continue; }
                break;
            }
            let wher = if self.eat_kw("WHERE") { Some(self.expr()?) } else { None };
            return Ok(Stmt::Update { table, sets, wher });
        }
        if self.eat_kw("DELETE") {
            self.expect_kw("FROM")?;
            let table = self.ident()?;
            let wher = if self.eat_kw("WHERE") { Some(self.expr()?) } else { None };
            return Ok(Stmt::Delete { table, wher });
        }
        if self.eat_kw("BEGIN") { self.eat_kw("TRANSACTION"); return Ok(Stmt::Begin); }
        if self.eat_kw("COMMIT") || self.eat_kw("END") { self.eat_kw("TRANSACTION"); return Ok(Stmt::Commit); }
        if self.eat_kw("ROLLBACK") { self.eat_kw("TRANSACTION"); return Ok(Stmt::Rollback); }
        Err(format!("tushunarsiz buyruq (unsupported statement) near {:?}", self.peek()))
    }

    fn if_not_exists(&mut self) -> R<bool> {
        if self.eat_kw("IF") { self.expect_kw("NOT")?; self.expect_kw("EXISTS")?; Ok(true) } else { Ok(false) }
    }

    fn coldef(&mut self) -> R<ColDef> {
        let name = self.ident()?;
        let mut ty = Ty::Any;
        let (mut pk, mut notnull, mut unique, mut default) = (false, false, false, Value::Null);
        loop {
            match self.peek().clone() {
                Tok::Sym(",") | Tok::Sym(")") => break,
                Tok::Ident(w) => {
                    let u = w.to_ascii_uppercase();
                    self.next();
                    match u.as_str() {
                        "PRIMARY" => { self.expect_kw("KEY")?; pk = true; }
                        "NOT" => { self.expect_kw("NULL")?; notnull = true; }
                        "UNIQUE" => unique = true,
                        "AUTOINCREMENT" | "NULL" => {}
                        "DEFAULT" => {
                            let e = self.unary()?;
                            default = match e { Expr::Lit(v) => v, Expr::Neg(b) => match *b { Expr::Lit(Value::Int(i)) => Value::Int(-i), Expr::Lit(Value::Real(r)) => Value::Real(-r), _ => return Err("DEFAULT faqat o'zgarmas bo'lishi mumkin".into()) }, _ => return Err("DEFAULT faqat o'zgarmas bo'lishi mumkin".into()) };
                        }
                        _ => {
                            if u.contains("INT") { ty = Ty::Int }
                            else if u.contains("CHAR") || u.contains("TEXT") || u.contains("CLOB") { ty = Ty::Text }
                            else if u.contains("BLOB") { ty = Ty::Blob }
                            else if u.contains("REAL") || u.contains("FLOA") || u.contains("DOUB") { ty = Ty::Real }
                            if self.eat_sym("(") { while !self.eat_sym(")") { if *self.peek() == Tok::Eof { return Err("')' yo'q".into()); } self.next(); } }
                        }
                    }
                }
                t => return Err(format!("ustun ta'rifida kutilmagan {:?}", t)),
            }
        }
        Ok(ColDef { name, ty, pk, notnull, unique, default })
    }

    fn select(&mut self) -> R<Select> {
        let mut items = vec![];
        loop {
            if self.eat_sym("*") { items.push(SelItem::Star); }
            else {
                let e = self.expr()?;
                let alias = if self.eat_kw("AS") { Some(self.ident()?) } else { None };
                items.push(SelItem::Expr(e, alias));
            }
            if self.eat_sym(",") { continue; }
            break;
        }
        let table = if self.eat_kw("FROM") { Some(self.ident()?) } else { None };
        let wher = if self.eat_kw("WHERE") { Some(self.expr()?) } else { None };
        if self.kw("GROUP") { return Err("GROUP BY hozircha qo'llanmaydi (not supported yet)".into()); }
        let mut order = vec![];
        if self.eat_kw("ORDER") {
            self.expect_kw("BY")?;
            loop {
                let e = self.expr()?;
                let desc = if self.eat_kw("DESC") { true } else { self.eat_kw("ASC"); false };
                order.push((e, desc));
                if self.eat_sym(",") { continue; }
                break;
            }
        }
        let (mut limit, mut offset) = (None, None);
        if self.eat_kw("LIMIT") {
            limit = Some(self.expr()?);
            if self.eat_kw("OFFSET") { offset = Some(self.expr()?); } else if self.eat_sym(",") { offset = limit.take(); limit = Some(self.expr()?); }
        }
        Ok(Select { items, table, wher, order, limit, offset })
    }

    // ifodalar / expressions: OR < AND < NOT < taqqoslash < +- < */% < unary
    fn expr(&mut self) -> R<Expr> { self.or() }

    fn or(&mut self) -> R<Expr> {
        let mut l = self.and()?;
        while self.eat_kw("OR") { let r = self.and()?; l = Expr::Bin(Box::new(l), BinOp::Or, Box::new(r)); }
        Ok(l)
    }
    fn and(&mut self) -> R<Expr> {
        let mut l = self.not()?;
        while self.eat_kw("AND") { let r = self.not()?; l = Expr::Bin(Box::new(l), BinOp::And, Box::new(r)); }
        Ok(l)
    }
    fn not(&mut self) -> R<Expr> {
        if self.eat_kw("NOT") { return Ok(Expr::Not(Box::new(self.not()?))); }
        self.cmp()
    }
    fn cmp(&mut self) -> R<Expr> {
        let mut l = self.add()?;
        loop {
            let op = match self.peek() { Tok::Sym("=") => Some(BinOp::Eq), Tok::Sym("!=") => Some(BinOp::Ne), Tok::Sym("<") => Some(BinOp::Lt), Tok::Sym("<=") => Some(BinOp::Le), Tok::Sym(">") => Some(BinOp::Gt), Tok::Sym(">=") => Some(BinOp::Ge), _ => None };
            if let Some(op) = op { self.next(); let r = self.add()?; l = Expr::Bin(Box::new(l), op, Box::new(r)); continue; }
            if self.kw("IS") {
                self.next();
                let neg = self.eat_kw("NOT");
                self.expect_kw("NULL")?;
                l = Expr::IsNull(Box::new(l), neg);
                continue;
            }
            let save = self.p;
            let neg = self.eat_kw("NOT");
            if self.eat_kw("LIKE") { let r = self.add()?; l = Expr::Like(Box::new(l), Box::new(r), neg); continue; }
            if self.eat_kw("IN") {
                self.expect_sym("(")?;
                let mut v = vec![];
                loop { v.push(self.expr()?); if self.eat_sym(",") { continue; } self.expect_sym(")")?; break; }
                l = Expr::In(Box::new(l), v, neg);
                continue;
            }
            if self.eat_kw("BETWEEN") {
                let lo = self.add()?;
                self.expect_kw("AND")?;
                let hi = self.add()?;
                let both = Expr::Bin(Box::new(Expr::Bin(Box::new(l.clone()), BinOp::Ge, Box::new(lo))), BinOp::And, Box::new(Expr::Bin(Box::new(l), BinOp::Le, Box::new(hi))));
                l = if neg { Expr::Not(Box::new(both)) } else { both };
                continue;
            }
            self.p = save;
            break;
        }
        Ok(l)
    }
    fn add(&mut self) -> R<Expr> {
        let mut l = self.mul()?;
        loop {
            let op = match self.peek() { Tok::Sym("+") => BinOp::Add, Tok::Sym("-") => BinOp::Sub, _ => break };
            self.next();
            let r = self.mul()?;
            l = Expr::Bin(Box::new(l), op, Box::new(r));
        }
        Ok(l)
    }
    fn mul(&mut self) -> R<Expr> {
        let mut l = self.unary()?;
        loop {
            let op = match self.peek() { Tok::Sym("*") => BinOp::Mul, Tok::Sym("/") => BinOp::Div, Tok::Sym("%") => BinOp::Mod, _ => break };
            self.next();
            let r = self.unary()?;
            l = Expr::Bin(Box::new(l), op, Box::new(r));
        }
        Ok(l)
    }
    fn unary(&mut self) -> R<Expr> {
        if self.eat_sym("-") { return Ok(Expr::Neg(Box::new(self.unary()?))); }
        if self.eat_sym("+") { return self.unary(); }
        self.primary()
    }
    fn primary(&mut self) -> R<Expr> {
        match self.next() {
            Tok::Num(s) => {
                if s.contains('.') || s.contains('e') || s.contains('E') { s.parse::<f64>().map(|f| Expr::Lit(Value::Real(f))).map_err(|_| format!("noto'g'ri son {}", s)) }
                else { match s.parse::<i64>() { Ok(i) => Ok(Expr::Lit(Value::Int(i))), Err(_) => s.parse::<f64>().map(|f| Expr::Lit(Value::Real(f))).map_err(|_| format!("noto'g'ri son {}", s)) } }
            }
            Tok::Str(s) => Ok(Expr::Lit(Value::Text(s))),
            Tok::Param => { let i = self.np; self.np += 1; Ok(Expr::Param(i)) }
            Tok::Sym("(") => { let e = self.expr()?; self.expect_sym(")")?; Ok(e) }
            Tok::Ident(w) => {
                if w.eq_ignore_ascii_case("NULL") { return Ok(Expr::Lit(Value::Null)); }
                if w.eq_ignore_ascii_case("TRUE") { return Ok(Expr::Lit(Value::Int(1))); }
                if w.eq_ignore_ascii_case("FALSE") { return Ok(Expr::Lit(Value::Int(0))); }
                if self.eat_sym("(") {
                    let name = w.to_ascii_lowercase();
                    if self.eat_sym("*") { self.expect_sym(")")?; return Ok(Expr::Func(name, vec![], true)); }
                    let mut args = vec![];
                    if !self.eat_sym(")") {
                        loop { args.push(self.expr()?); if self.eat_sym(",") { continue; } self.expect_sym(")")?; break; }
                    }
                    return Ok(Expr::Func(name, args, false));
                }
                if self.eat_sym(".") { return Ok(Expr::Col(self.ident()?)); }
                Ok(Expr::Col(w))
            }
            t => Err(format!("ifodada kutilmagan {:?}", t)),
        }
    }
}

pub fn parse(sql: &str) -> Result<Vec<Stmt>, String> {
    let mut p = P { t: lex(sql)?, p: 0, np: 0 };
    let mut out = vec![];
    loop {
        while p.eat_sym(";") {}
        if *p.peek() == Tok::Eof { break; }
        out.push(p.stmt()?);
        if !(p.sym(";") || *p.peek() == Tok::Eof) { return Err(format!("buyruq oxirida ortiqcha {:?}", p.peek())); }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_select_with_everything() {
        let s = parse("SELECT id, a+1 AS x FROM t WHERE a >= ? AND (b LIKE 'x%' OR c IS NOT NULL) ORDER BY id DESC LIMIT 10 OFFSET 5;").unwrap();
        assert_eq!(s.len(), 1);
        match &s[0] { Stmt::Select(sel) => { assert_eq!(sel.items.len(), 2); assert_eq!(sel.order.len(), 1); assert!(sel.order[0].1); assert!(sel.limit.is_some() && sel.offset.is_some()); } _ => panic!() }
    }

    #[test]
    fn parses_ddl_and_dml() {
        let s = parse("CREATE TABLE IF NOT EXISTS t (id INTEGER PRIMARY KEY, name VARCHAR(64) NOT NULL DEFAULT 'a', score DOUBLE PRECISION); CREATE UNIQUE INDEX i1 ON t(name); INSERT INTO t (id,name) VALUES (1,'a'),(2,'b''c'); UPDATE t SET score = score*2 WHERE id=1; DELETE FROM t; BEGIN; COMMIT;").unwrap();
        assert_eq!(s.len(), 7);
        match &s[0] { Stmt::CreateTable { cols, .. } => { assert_eq!(cols.len(), 3); assert!(cols[0].pk); assert_eq!(cols[0].ty, Ty::Int); assert!(cols[1].notnull); assert_eq!(cols[1].default, Value::Text("a".into())); assert_eq!(cols[2].ty, Ty::Real); } _ => panic!() }
        match &s[2] { Stmt::Insert { rows, .. } => { assert_eq!(rows.len(), 2); assert_eq!(rows[1][1], Expr::Lit(Value::Text("b'c".into()))); } _ => panic!() }
    }

    #[test]
    fn errors_are_reported() {
        assert!(parse("SELEC 1").is_err());
        assert!(parse("SELECT 'abc").is_err());
        assert!(parse("SELECT a FROM t GROUP BY a").is_err());
        assert!(parse("INSERT INTO t VALUES (1,").is_err());
    }

    #[test]
    fn precedence() {
        let s = parse("SELECT 1+2*3").unwrap();
        match &s[0] { Stmt::Select(sel) => match &sel.items[0] { SelItem::Expr(Expr::Bin(_, BinOp::Add, r), _) => assert!(matches!(**r, Expr::Bin(_, BinOp::Mul, _))), _ => panic!() }, _ => panic!() }
    }
}
