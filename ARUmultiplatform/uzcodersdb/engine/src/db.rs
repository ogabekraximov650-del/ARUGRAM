//! UZ: ma'lumotlar bazasi yadrosi: katalog, tranzaksiyalar, indekslar, SQL bajaruvchi. Bitta yozuvchi (&mut self). EN: catalog, transactions, indexes and SQL executor; single writer. RU: каталог, транзакции, индексы, исполнитель SQL; один писатель.
use crate::kv::{enc_del, enc_put, prefix_end, Kv, Sync};
use crate::sql::{self, BinOp, ColDef, Expr, SelItem, Select, Stmt, Ty};
use crate::value::*;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::ops::Bound;
use std::path::Path;
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq)]
pub struct DbError(pub String);
impl std::fmt::Display for DbError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str(&self.0) }
}
impl std::error::Error for DbError {}
impl From<std::io::Error> for DbError { fn from(e: std::io::Error) -> Self { DbError(format!("I/O: {e}")) } }
impl From<String> for DbError { fn from(e: String) -> Self { DbError(e) } }
type R<T> = Result<T, DbError>;
fn err<T>(m: impl Into<String>) -> R<T> { Err(DbError(m.into())) }

#[derive(Debug, Default, Clone, PartialEq)]
pub struct QueryResult {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Value>>,
    pub changes: u64,
    pub last_rowid: i64,
}

/// UZ: tez, oddiy xesh (SipHash o'rniga; kalitlar ishonchli ichki satrlar). EN: fast non-cryptographic hasher for internal maps.
#[derive(Default, Clone, Copy)]
struct Fx(u64);
impl Hasher for Fx {
    fn finish(&self) -> u64 { self.0 }
    fn write(&mut self, b: &[u8]) {
        for c in b.chunks(8) {
            let mut w = [0u8; 8];
            w[..c.len()].copy_from_slice(c);
            self.0 = (self.0.rotate_left(5) ^ u64::from_le_bytes(w)).wrapping_mul(0x517c_c1b7_2722_0a95);
        }
    }
}
type FxMap<K, V> = HashMap<K, V, BuildHasherDefault<Fx>>;

#[derive(Clone, Debug)]
struct Index { name: String, col: usize, unique: bool }

#[derive(Clone, Debug)]
struct Table { name: String, cols: Vec<ColDef>, rowid_col: Option<usize>, indexes: Vec<Index> }

impl Table {
    fn col(&self, n: &str) -> Option<usize> { self.cols.iter().position(|c| c.name.eq_ignore_ascii_case(n)) }
    fn row_prefix(&self) -> Vec<u8> {
        let mut k = Vec::with_capacity(self.name.len() + 3);
        k.extend_from_slice(b"r\0");
        k.extend_from_slice(self.name.as_bytes());
        k.push(0);
        k
    }
    fn row_key(&self, id: i64) -> Vec<u8> {
        let mut k = Vec::with_capacity(self.name.len() + 11);
        k.extend_from_slice(b"r\0");
        k.extend_from_slice(self.name.as_bytes());
        k.push(0);
        k.extend_from_slice(&rowid_key(id));
        k
    }
    fn idx_prefix(&self, ix: &Index) -> Vec<u8> {
        let mut k = Vec::with_capacity(self.name.len() + ix.name.len() + 4 + 24);
        k.extend_from_slice(b"i\0");
        k.extend_from_slice(self.name.as_bytes());
        k.push(0);
        k.extend_from_slice(ix.name.as_bytes());
        k.push(0);
        k
    }
    fn idx_key(&self, ix: &Index, v: &Value, id: i64) -> Vec<u8> {
        let mut k = self.idx_prefix(ix);
        key_encode(v, &mut k);
        k.extend_from_slice(&rowid_key(id));
        k
    }
    /// UZ: tayyor prefiks bilan indeks kaliti (tsiklda qayta qurmaslik uchun). EN: index key from a precomputed prefix.
    fn idx_key_p(prefix: &[u8], v: &Value, id: i64) -> Vec<u8> {
        let mut k = Vec::with_capacity(prefix.len() + 20);
        k.extend_from_slice(prefix);
        key_encode(v, &mut k);
        k.extend_from_slice(&rowid_key(id));
        k
    }
}

#[derive(Default)]
struct Txn {
    /// UZ: bekor qilish jurnali: kalit uzunligi + eski qiymat; kalitlar bitta arenada. EN: undo log: key length + old value; keys live in one arena.
    ukeys: Vec<u8>,
    undo: Vec<(usize, Option<Box<[u8]>>)>,
    /// UZ: jurnalga yoziladigan kodlangan amallar (n = undo.len()). EN: pre-encoded redo ops (count == undo.len()).
    redo: Vec<u8>,
    schema_dirty: bool,
}

pub struct Database {
    kv: Kv,
    tables: FxMap<String, Arc<Table>>,
    scratch: Vec<u8>,
    txn: Txn,
    in_tx: bool,
    cache: FxMap<String, Arc<Vec<Stmt>>>,
}

fn ty_code(t: Ty) -> i64 { match t { Ty::Int => 0, Ty::Real => 1, Ty::Text => 2, Ty::Blob => 3, Ty::Any => 4 } }
fn ty_from(c: i64) -> Ty { match c { 0 => Ty::Int, 1 => Ty::Real, 2 => Ty::Text, 3 => Ty::Blob, _ => Ty::Any } }

impl Database {
    pub fn open(dir: &Path, sync: Sync) -> R<Database> {
        let kv = Kv::open(dir, sync)?;
        let mut d = Database { kv, tables: FxMap::default(), txn: Txn::default(), in_tx: false, cache: FxMap::default(), scratch: vec![] };
        d.load_catalog()?;
        Ok(d)
    }

    pub fn memory() -> Database {
        Database { kv: Kv::memory(), tables: FxMap::default(), txn: Txn::default(), in_tx: false, cache: FxMap::default(), scratch: vec![] }
    }

    pub fn checkpoint(&mut self) -> R<()> { Ok(self.kv.checkpoint()?) }
    pub fn log_bytes(&self) -> u64 { self.kv.log_bytes() }

    fn load_catalog(&mut self) -> R<()> {
        self.tables.clear();
        let mut tabs: Vec<Table> = vec![];
        for (_, v) in self.kv.prefix(b"c\0") {
            let r = decode_row(v).ok_or_else(|| DbError("katalog buzilgan (catalog corrupt)".into()))?;
            let name = match &r[0] { Value::Text(s) => s.clone(), _ => return err("katalog buzilgan") };
            let rowid_col = match &r[1] { Value::Int(i) if *i >= 0 => Some(*i as usize), _ => None };
            let n = if let Value::Int(n) = &r[2] { *n as usize } else { 0 };
            let mut cols = vec![];
            for i in 0..n {
                let b = 3 + i * 6;
                let g = |j: usize| r.get(b + j).cloned().unwrap_or(Value::Null);
                let int = |v: Value| if let Value::Int(i) = v { i } else { 0 };
                cols.push(ColDef { name: if let Value::Text(s) = g(0) { s } else { String::new() }, ty: ty_from(int(g(1))), pk: int(g(2)) != 0, notnull: int(g(3)) != 0, unique: int(g(4)) != 0, default: g(5) });
            }
            tabs.push(Table { name, cols, rowid_col, indexes: vec![] });
        }
        for t in tabs.iter_mut() {
            let mut pfx = b"x\0".to_vec();
            pfx.extend_from_slice(t.name.as_bytes());
            pfx.push(0);
            for (_, v) in self.kv.prefix(&pfx) {
                let r = decode_row(v).ok_or_else(|| DbError("indeks katalogi buzilgan".into()))?;
                if let (Value::Text(n), Value::Int(c), Value::Int(u)) = (&r[0], &r[1], &r[2]) {
                    t.indexes.push(Index { name: n.clone(), col: *c as usize, unique: *u != 0 });
                }
            }
        }
        for t in tabs { self.tables.insert(t.name.to_ascii_lowercase(), Arc::new(t)); }
        Ok(())
    }

    // ── tranzaksiya yordamchilari / transaction helpers ───────────────────────────────────────────────
    /// UZ: true — kalit oldin bor edi (almashtirildi). EN: true if the key already existed (it was replaced).
    fn put(&mut self, k: &[u8], v: &[u8]) -> bool {
        enc_put(&mut self.txn.redo, k, v);
        let old = self.kv.put_mem(k, v);
        let existed = old.is_some();
        self.txn.ukeys.extend_from_slice(k);
        self.txn.undo.push((k.len(), old));
        existed
    }
    fn del(&mut self, k: &[u8]) {
        if let Some(old) = self.kv.del_mem(k) {
            enc_del(&mut self.txn.redo, k);
            self.txn.ukeys.extend_from_slice(k);
            self.txn.undo.push((k.len(), Some(old)));
        }
    }
    fn undo_to(&mut self, undo_len: usize, redo_len: usize) {
        while self.txn.undo.len() > undo_len {
            let (kl, old) = self.txn.undo.pop().unwrap();
            let start = self.txn.ukeys.len() - kl;
            match old { Some(v) => { self.kv.put_mem(&self.txn.ukeys[start..], &v); } None => { self.kv.del_mem(&self.txn.ukeys[start..]); } }
            self.txn.ukeys.truncate(start);
        }
        self.txn.redo.truncate(redo_len);
    }
    fn clear_txn(&mut self) {
        self.txn.undo.clear();
        self.txn.ukeys.clear();
        self.txn.redo.clear();
        // UZ: katta tranzaksiyadan keyin bufer xotirasini qaytaramiz. EN: release buffer memory after a big transaction.
        if self.txn.redo.capacity() > (1 << 20) { self.txn.redo.shrink_to(1 << 16); }
        if self.txn.ukeys.capacity() > (1 << 20) { self.txn.ukeys.shrink_to(1 << 16); }
        if self.txn.undo.capacity() > 32768 { self.txn.undo.shrink_to(4096); }
    }
    fn commit(&mut self) -> R<()> {
        let n = self.txn.undo.len() as u32;
        let res = self.kv.append_encoded(n, &self.txn.redo);
        match res {
            Ok(()) => { self.clear_txn(); self.txn.schema_dirty = false; Ok(()) }
            Err(e) => {
                self.undo_to(0, 0);
                if std::mem::take(&mut self.txn.schema_dirty) { self.load_catalog()?; }
                Err(e.into())
            }
        }
    }
    fn rollback_all(&mut self) -> R<()> {
        self.undo_to(0, 0);
        if std::mem::take(&mut self.txn.schema_dirty) { self.load_catalog()?; }
        Ok(())
    }

    /// UZ: SQL bajaradi (bir nechta buyruq `;` bilan). `?` — parametr. Oxirgi buyruq natijasi qaytadi. EN: executes SQL (multiple statements allowed); returns the last result.
    pub fn execute(&mut self, sql: &str, params: &[Value]) -> R<QueryResult> {
        let stmts = match self.cache.get(sql) {
            Some(s) => s.clone(),
            None => {
                let s = Arc::new(sql::parse(sql)?);
                if self.cache.len() >= 512 { self.cache.clear(); }
                self.cache.insert(sql.to_string(), s.clone());
                s
            }
        };
        let mut last = QueryResult::default();
        for st in stmts.iter() { last = self.run(st, params)?; }
        Ok(last)
    }

    fn run(&mut self, st: &Stmt, params: &[Value]) -> R<QueryResult> {
        match st {
            Stmt::Begin => { if self.in_tx { return err("tranzaksiya allaqachon ochiq (already in a transaction)"); } self.in_tx = true; return Ok(QueryResult::default()); }
            Stmt::Commit => { if !self.in_tx { return err("ochiq tranzaksiya yo'q (no transaction)"); } self.in_tx = false; self.commit()?; return Ok(QueryResult::default()); }
            Stmt::Rollback => { if !self.in_tx { return err("ochiq tranzaksiya yo'q (no transaction)"); } self.in_tx = false; self.rollback_all()?; return Ok(QueryResult::default()); }
            Stmt::Select(s) => return self.select(s, params),
            _ => {}
        }
        let mark = (self.txn.undo.len(), self.txn.redo.len());
        let before_dirty = self.txn.schema_dirty;
        let r = self.exec_write(st, params);
        match r {
            Ok(q) => { if !self.in_tx { self.commit()?; } Ok(q) }
            Err(e) => {
                self.undo_to(mark.0, mark.1);
                if self.txn.schema_dirty && !before_dirty { self.txn.schema_dirty = false; self.load_catalog()?; } else if self.txn.schema_dirty { self.load_catalog()?; }
                if !self.in_tx { self.clear_txn(); }
                Err(e)
            }
        }
    }

    fn exec_write(&mut self, st: &Stmt, params: &[Value]) -> R<QueryResult> {
        match st {
            Stmt::CreateTable { name, cols, if_not_exists } => self.create_table(name, cols, *if_not_exists),
            Stmt::CreateIndex { name, table, col, unique, if_not_exists } => self.create_index(name, table, col, *unique, *if_not_exists),
            Stmt::DropTable { name, if_exists } => self.drop_table(name, *if_exists),
            Stmt::Insert { table, cols, rows } => self.insert(table, cols.as_deref(), rows, params),
            Stmt::Update { table, sets, wher } => self.update(table, sets, wher.as_ref(), params),
            Stmt::Delete { table, wher } => self.delete(table, wher.as_ref(), params),
            _ => err("ichki xato (internal)"),
        }
    }

    fn table(&self, n: &str) -> R<Arc<Table>> {
        if let Some(t) = self.tables.get(n) { return Ok(t.clone()); }
        self.tables.get(&n.to_ascii_lowercase()).cloned().ok_or_else(|| DbError(format!("jadval yo'q (no such table): {n}")))
    }

    // ── DDL ───────────────────────────────────────────────────────────────────────────────────────────
    fn save_table(&mut self, t: &Table) {
        let mut v = vec![Value::Text(t.name.clone()), Value::Int(t.rowid_col.map_or(-1, |x| x as i64)), Value::Int(t.cols.len() as i64)];
        for c in &t.cols {
            v.push(Value::Text(c.name.clone()));
            v.push(Value::Int(ty_code(c.ty)));
            v.push(Value::Int(c.pk as i64));
            v.push(Value::Int(c.notnull as i64));
            v.push(Value::Int(c.unique as i64));
            v.push(c.default.clone());
        }
        let mut b = vec![];
        encode_row(&v, None, &mut b);
        let mut k = b"c\0".to_vec();
        k.extend_from_slice(t.name.as_bytes());
        self.put(&k, &b);
        self.txn.schema_dirty = true;
        self.tables.insert(t.name.to_ascii_lowercase(), Arc::new(t.clone()));
    }

    fn save_index(&mut self, table: &str, ix: &Index) {
        let mut b = vec![];
        encode_row(&[Value::Text(ix.name.clone()), Value::Int(ix.col as i64), Value::Int(ix.unique as i64)], None, &mut b);
        let mut k = b"x\0".to_vec();
        k.extend_from_slice(table.as_bytes());
        k.push(0);
        k.extend_from_slice(ix.name.as_bytes());
        self.put(&k, &b);
        self.txn.schema_dirty = true;
    }

    fn create_table(&mut self, name: &str, cols: &[ColDef], ine: bool) -> R<QueryResult> {
        if self.tables.contains_key(&name.to_ascii_lowercase()) {
            if ine { return Ok(QueryResult::default()); }
            return err(format!("jadval allaqachon bor (table exists): {name}"));
        }
        if cols.is_empty() { return err("jadvalda ustun yo'q"); }
        for (i, c) in cols.iter().enumerate() {
            if cols[..i].iter().any(|x| x.name.eq_ignore_ascii_case(&c.name)) { return err(format!("ustun takrorlangan: {}", c.name)); }
        }
        let pks: Vec<usize> = cols.iter().enumerate().filter(|(_, c)| c.pk).map(|(i, _)| i).collect();
        if pks.len() > 1 { return err("murakkab PRIMARY KEY hozircha qo'llanmaydi (composite keys not supported yet)"); }
        let rowid_col = pks.first().copied().filter(|&i| cols[i].ty == Ty::Int);
        let mut t = Table { name: name.to_string(), cols: cols.to_vec(), rowid_col, indexes: vec![] };
        // UZ: INTEGER bo'lmagan PRIMARY KEY va UNIQUE ustunlar uchun avtomatik noyob indeks. EN: auto unique indexes.
        let mut auto = vec![];
        for (i, c) in t.cols.iter().enumerate() {
            if (c.pk && Some(i) != rowid_col) || (c.unique && !c.pk) { auto.push(Index { name: format!("auto_{}_{}", name, c.name), col: i, unique: true }); }
        }
        t.indexes = auto.clone();
        self.save_table(&t);
        for ix in &auto { self.save_index(name, ix); }
        Ok(QueryResult::default())
    }

    fn create_index(&mut self, name: &str, table: &str, col: &str, unique: bool, ine: bool) -> R<QueryResult> {
        let mut t = (*self.table(table)?).clone();
        if self.tables.values().any(|x| x.indexes.iter().any(|i| i.name.eq_ignore_ascii_case(name))) {
            if ine { return Ok(QueryResult::default()); }
            return err(format!("indeks allaqachon bor (index exists): {name}"));
        }
        let c = t.col(col).ok_or_else(|| DbError(format!("ustun yo'q: {col}")))?;
        let ix = Index { name: name.to_string(), col: c, unique };
        let pre = t.row_prefix();
        if !unique && !self.in_tx { return self.create_index_chunked(t, ix, c, &pre); }
        let mut seen: Option<std::collections::HashSet<Vec<u8>>> = if unique { Some(Default::default()) } else { None };
        // UZ: faqat kerakli ustunni o'qiymiz va indeks kalitlarini oldin yig'amiz (kv'ni ushlab turmaslik uchun). EN: decode only the indexed column; collect keys first.
        let ixp = t.idx_prefix(&ix);
        let mut keys: Vec<Vec<u8>> = Vec::with_capacity(self.kv.len() / (t.indexes.len() + 1).max(1));
        let mut dup = false;
        let mut vals: Vec<Value> = Vec::with_capacity(t.cols.len());
        for (k, v) in self.kv.prefix(&pre) {
            let id = rowid_from_key(&k[pre.len()..]);
            if !decode_row_into(v, Some(1u64 << c.min(63)), &mut vals) { continue; }
            if t.rowid_col == Some(c) { vals[c] = Value::Int(id); }
            if let Some(s) = seen.as_mut() {
                if !vals[c].is_null() {
                    let mut kb = vec![];
                    key_encode(&vals[c], &mut kb);
                    if !s.insert(kb) { dup = true; break; }
                }
            }
            keys.push(Table::idx_key_p(&ixp, &vals[c], id));
        }
        if dup { return err(format!("UNIQUE constraint failed: {}.{}", t.name, col)); }
        // UZ: tartiblab kiritamiz — ketma-ket qo'shish eng tez. EN: sorted bulk insert is the fast path.
        keys.sort_unstable();
        for k in keys { self.put(&k, &[]); }
        self.save_index(&t.name, &ix);
        t.indexes.push(ix);
        self.txn.schema_dirty = true;
        self.tables.insert(t.name.to_ascii_lowercase(), Arc::new(t));
        Ok(QueryResult::default())
    }

    /// UZ: katta jadvalda indeksni bo'laklab quradi: har bo'lak alohida jurnal yozuvi, xotira cheklangan. Katalog yozuvi OXIRIDA — o'rtada uzilsa, yetim kalitlar keyingi urinishda tozalanadi. Faqat tranzaksiyadan tashqarida. EN: builds the index in bounded chunks (each its own log record); the catalog entry is written LAST so a crash leaves only orphan keys that the next attempt clears. Autocommit only.
    fn create_index_chunked(&mut self, mut t: Table, ix: Index, c: usize, pre: &[u8]) -> R<QueryResult> {
        const CHUNK: usize = 16384;
        let ixp = t.idx_prefix(&ix);
        // yetim kalitlarni tozalash / drop orphans from an earlier crashed attempt
        let stale: Vec<Vec<u8>> = self.kv.prefix(&ixp).map(|(k, _)| k.to_vec()).collect();
        if !stale.is_empty() {
            for k in &stale { self.del(k); }
            self.commit()?;
        }
        let hi = prefix_end(pre);
        let mut cursor: Option<Vec<u8>> = None;
        let mut vals: Vec<Value> = Vec::with_capacity(t.cols.len());
        loop {
            let mut keys: Vec<Vec<u8>> = Vec::with_capacity(CHUNK);
            {
                let lo = match &cursor { Some(k) => Bound::Excluded(k.as_slice()), None => Bound::Included(pre) };
                let hb = match &hi { Some(h) => Bound::Excluded(h.as_slice()), None => Bound::Unbounded };
                let mut last: Option<&[u8]> = None;
                for (k, v) in self.kv.range(lo, hb) {
                    let id = rowid_from_key(&k[pre.len()..]);
                    last = Some(k);
                    if !decode_row_into(v, Some(1u64 << c.min(63)), &mut vals) { continue; }
                    if t.rowid_col == Some(c) { vals[c] = Value::Int(id); }
                    keys.push(Table::idx_key_p(&ixp, &vals[c], id));
                    if keys.len() >= CHUNK { break; }
                }
                match last { Some(k) => cursor = Some(k.to_vec()), None => break }
            }
            if keys.is_empty() { break; }
            let done = keys.len() < CHUNK;
            keys.sort_unstable();
            for k in &keys { self.put(k, &[]); }
            self.commit()?;
            if done { break; }
        }
        self.save_index(&t.name, &ix);
        t.indexes.push(ix);
        self.txn.schema_dirty = true;
        self.tables.insert(t.name.to_ascii_lowercase(), Arc::new(t));
        Ok(QueryResult::default())
    }

    fn drop_table(&mut self, name: &str, if_exists: bool) -> R<QueryResult> {
        let t = match self.table(name) { Ok(t) => t, Err(_) if if_exists => return Ok(QueryResult::default()), Err(e) => return Err(e) };
        let mut keys: Vec<Vec<u8>> = vec![];
        keys.extend(self.kv.prefix(&t.row_prefix()).map(|(k, _)| k.to_vec()));
        for ix in &t.indexes { keys.extend(self.kv.prefix(&t.idx_prefix(ix)).map(|(k, _)| k.to_vec())); }
        let mut xp = b"x\0".to_vec();
        xp.extend_from_slice(t.name.as_bytes());
        xp.push(0);
        keys.extend(self.kv.prefix(&xp).map(|(k, _)| k.to_vec()));
        let mut ck = b"c\0".to_vec();
        ck.extend_from_slice(t.name.as_bytes());
        keys.push(ck);
        for k in keys { self.del(&k); }
        self.tables.remove(&t.name.to_ascii_lowercase());
        self.txn.schema_dirty = true;
        Ok(QueryResult::default())
    }

    // ── yozish / writes ───────────────────────────────────────────────────────────────────────────────
    fn coerce(c: &ColDef, v: Value) -> R<Value> {
        let v = match (c.ty, v) {
            (_, Value::Null) => Value::Null,
            (Ty::Int, Value::Real(r)) if r.fract() == 0.0 && r.abs() < 9.0e18 => Value::Int(r as i64),
            (Ty::Int, Value::Text(s)) => match s.trim().parse::<i64>() { Ok(i) => Value::Int(i), Err(_) => match s.trim().parse::<f64>() { Ok(f) if f.fract() == 0.0 => Value::Int(f as i64), _ => Value::Text(s) } },
            (Ty::Real, Value::Int(i)) => Value::Real(i as f64),
            (Ty::Real, Value::Text(s)) => match s.trim().parse::<f64>() { Ok(f) => Value::Real(f), Err(_) => Value::Text(s) },
            (Ty::Text, Value::Int(i)) => Value::Text(i.to_string()),
            (Ty::Text, Value::Real(r)) => Value::Text(r.to_string()),
            (_, v) => v,
        };
        if v.is_null() && c.notnull { return err(format!("NOT NULL constraint failed: {}", c.name)); }
        Ok(v)
    }

    fn max_rowid(&self, t: &Table) -> i64 {
        let pre = t.row_prefix();
        let hi = prefix_end(&pre);
        self.kv.range(Bound::Included(pre.as_slice()), hi.as_deref().map_or(Bound::Unbounded, Bound::Excluded)).next_back().map_or(0, |(k, _)| rowid_from_key(&k[pre.len()..]))
    }

    fn idx_exists(&self, t: &Table, ix: &Index, v: &Value, except: Option<i64>) -> bool {
        if v.is_null() { return false; }
        let mut p = t.idx_prefix(ix);
        key_encode(v, &mut p);
        self.kv.prefix(&p).any(|(k, _)| {
            // kalit oxirida 8 bayt rowid; prefiks ham aynan shu qiymat bo'lsin (matn uchun uzunroq qiymatlarni chiqarib tashlaydi)
            k.len() == p.len() + 8 && except.map_or(true, |e| rowid_from_key(&k[p.len()..]) != e)
        })
    }

    fn write_row(&mut self, t: &Table, id: i64, row: &[Value]) -> bool {
        let mut b = std::mem::take(&mut self.scratch);
        b.clear();
        encode_row(row, t.rowid_col, &mut b);
        let rk = t.row_key(id);
        let existed = self.put(&rk, &b);
        self.scratch = b;
        for ix in &t.indexes {
            let k = t.idx_key(ix, &row[ix.col], id);
            self.put(&k, &[]);
        }
        existed
    }

    fn insert(&mut self, table: &str, cols: Option<&[String]>, rows: &[Vec<Expr>], params: &[Value]) -> R<QueryResult> {
        let t = self.table(table)?;
        let map: Vec<usize> = match cols {
            Some(cs) => cs.iter().map(|c| t.col(c).ok_or_else(|| DbError(format!("ustun yo'q: {c}")))).collect::<R<_>>()?,
            None => (0..t.cols.len()).collect(),
        };
        let mut q = QueryResult::default();
        for r in rows {
            if r.len() != map.len() { return err(format!("{} ta qiymat kutilgan, {} ta berilgan (value count mismatch)", map.len(), r.len())); }
            let mut row: Vec<Value> = t.cols.iter().map(|c| c.default.clone()).collect();
            for (e, &ci) in r.iter().zip(&map) {
                let v = eval(e, &[], params)?;
                row[ci] = v;
            }
            // UZ: SQLite kabi: yangi rowid = eng kattasi + 1 (o'chirish/ROLLBACK'dan keyin qayta ishlatiladi). EN: like SQLite, new rowid = max + 1.
            let id;
            match t.rowid_col {
                Some(rc) => match &row[rc] {
                    Value::Null => { id = self.max_rowid(&t).saturating_add(1); row[rc] = Value::Int(id); }
                    Value::Int(i) => id = *i,
                    Value::Real(f) if f.fract() == 0.0 => { id = *f as i64; row[rc] = Value::Int(id); }
                    _ => return err("INTEGER PRIMARY KEY butun son bo'lishi kerak (datatype mismatch)"),
                },
                None => id = self.max_rowid(&t).saturating_add(1),
            }
            for (i, c) in t.cols.iter().enumerate() { row[i] = Self::coerce(c, std::mem::replace(&mut row[i], Value::Null))?; }
            for ix in &t.indexes {
                if ix.unique && self.idx_exists(&t, ix, &row[ix.col], None) { return err(format!("UNIQUE constraint failed: {}.{}", t.name, t.cols[ix.col].name)); }
            }
            // UZ: kalit bor bo'lsa put() buni bildiradi; xatoda butun buyruq orqaga qaytariladi. EN: put() reports an existing key; the failed statement is rolled back by the caller.
            if self.write_row(&t, id, &row) { return err(format!("UNIQUE constraint failed: {}.{}", t.name, t.rowid_col.map_or("rowid", |c| t.cols[c].name.as_str()))); }
            q.changes += 1;
            q.last_rowid = id;
        }
        Ok(q)
    }

    fn matching(&self, t: &Table, wher: Option<&Expr>, params: &[Value], need: Option<u64>) -> R<Vec<(i64, Vec<Value>)>> {
        let w = match wher { Some(e) => Some(bind(e, t)?), None => None };
        let (acc, cov) = plan(t, w.as_ref(), params);
        let w = if cov { None } else { w };
        let mut out = vec![];
        let mut ev: Option<DbError> = None;
        self.scan(t, &acc, false, need, |id, row| {
            if let Some(w) = &w {
                match eval(w, row, params) { Ok(v) => if !v.truthy() { return true; }, Err(e) => { ev = Some(e); return false; } }
            }
            out.push((id, row.to_vec()));
            true
        });
        match ev { Some(e) => Err(e), None => Ok(out) }
    }

    fn update(&mut self, table: &str, sets: &[(String, Expr)], wher: Option<&Expr>, params: &[Value]) -> R<QueryResult> {
        let t = self.table(table)?;
        let sets: Vec<(usize, Expr)> = sets.iter().map(|(c, e)| Ok((t.col(c).ok_or_else(|| DbError(format!("ustun yo'q: {c}")))?, bind(e, &t)?))).collect::<R<_>>()?;
        let found = self.matching(&t, wher, params, None)?;
        let mut q = QueryResult::default();
        for (id, old) in found {
            let mut row = old.clone();
            for (ci, e) in &sets { row[*ci] = Self::coerce(&t.cols[*ci], eval(e, &old, params)?)?; }
            let mut nid = id;
            if let Some(rc) = t.rowid_col {
                match &row[rc] { Value::Int(i) => nid = *i, _ => return err("INTEGER PRIMARY KEY butun son bo'lishi kerak") }
            }
            if nid != id && self.kv.get(&t.row_key(nid)).is_some() { return err(format!("UNIQUE constraint failed: {}", t.name)); }
            for ix in &t.indexes {
                if ix.unique && (old[ix.col] != row[ix.col] || nid != id) && self.idx_exists(&t, ix, &row[ix.col], Some(id)) { return err(format!("UNIQUE constraint failed: {}.{}", t.name, t.cols[ix.col].name)); }
            }
            // eski indeks yozuvlarini olib tashlaymiz (o'zgargan bo'lsa) / drop stale index entries
            for ix in &t.indexes {
                if old[ix.col] != row[ix.col] || nid != id { let k = t.idx_key(ix, &old[ix.col], id); self.del(&k); }
            }
            if nid != id { let k = t.row_key(id); self.del(&k); }
            let mut b = std::mem::take(&mut self.scratch);
            b.clear();
            encode_row(&row, t.rowid_col, &mut b);
            let rk = t.row_key(nid);
            self.put(&rk, &b);
            self.scratch = b;
            for ix in &t.indexes {
                if old[ix.col] != row[ix.col] || nid != id { let k = t.idx_key(ix, &row[ix.col], nid); self.put(&k, &[]); }
            }
            q.changes += 1;
            q.last_rowid = nid;
        }
        Ok(q)
    }

    fn delete(&mut self, table: &str, wher: Option<&Expr>, params: &[Value]) -> R<QueryResult> {
        let t = self.table(table)?;
        let mut need = 0u64;
        if let Some(w) = wher { if let Ok(b) = bind(w, &t) { cols_used(&b, &mut need); } }
        for ix in &t.indexes { need |= 1u64 << ix.col.min(63); }
        let found = self.matching(&t, wher, params, if t.cols.len() <= 63 { Some(need) } else { None })?;
        let mut q = QueryResult::default();
        for (id, row) in found {
            for ix in &t.indexes { let k = t.idx_key(ix, &row[ix.col], id); self.del(&k); }
            let k = t.row_key(id);
            self.del(&k);
            q.changes += 1;
        }
        Ok(q)
    }

    // ── o'qish / reads ────────────────────────────────────────────────────────────────────────────────
    /// UZ: tanlangan kirish yo'li bilan qatorlarni aylanadi; `f` false qaytarsa to'xtaydi. EN: iterates rows via the access path; `f` returns false to stop.
    fn scan<F: FnMut(i64, &[Value]) -> bool>(&self, t: &Table, acc: &Access, desc: bool, need: Option<u64>, mut f: F) {
        let pre = t.row_prefix();
        let rc = t.rowid_col;
        let buf = std::cell::RefCell::new(Vec::<Value>::with_capacity(t.cols.len()));
        let one = |id: i64, raw: &[u8], f: &mut F| -> bool {
            let mut row = buf.borrow_mut();
            if !decode_row_into(raw, need, &mut row) { return true; }
            if let Some(c) = rc { if c < row.len() { row[c] = Value::Int(id); } }
            f(id, &row)
        };
        match acc {
            Access::PkEq(id) => {
                if let Some(raw) = self.kv.get(&t.row_key(*id)) { one(*id, raw, &mut f); }
            }
            Access::Pk(lo, hi) => {
                let lo_k = match lo { Bound::Included(i) => Bound::Included(t.row_key(*i)), Bound::Excluded(i) => Bound::Excluded(t.row_key(*i)), Bound::Unbounded => Bound::Included(pre.clone()) };
                let hi_k = match hi { Bound::Included(i) => Bound::Included(t.row_key(*i)), Bound::Excluded(i) => Bound::Excluded(t.row_key(*i)), Bound::Unbounded => match prefix_end(&pre) { Some(e) => Bound::Excluded(e), None => Bound::Unbounded } };
                let it = self.kv.range(bnd(&lo_k), bnd(&hi_k));
                if desc { for (k, v) in it.rev() { if !one(rowid_from_key(&k[pre.len()..]), v, &mut f) { break; } } }
                else { for (k, v) in it { if !one(rowid_from_key(&k[pre.len()..]), v, &mut f) { break; } } }
            }
            Access::Full => {
                let it = self.kv.prefix(&pre);
                if desc { for (k, v) in it.rev() { if !one(rowid_from_key(&k[pre.len()..]), v, &mut f) { break; } } }
                else { for (k, v) in it { if !one(rowid_from_key(&k[pre.len()..]), v, &mut f) { break; } } }
            }
            Access::Idx(ixn, lo, hi) => {
                let ix = &t.indexes[*ixn];
                let ip = t.idx_prefix(ix);
                let enc = |v: &Value| { let mut k = ip.clone(); key_encode(v, &mut k); k };
                // pastki chegara: Included(v) -> v prefiksining boshi; Excluded(v) -> v prefiksidan keyingi / lower bound handling
                let lo_k: Vec<u8> = match lo { Bound::Included(v) => enc(v), Bound::Excluded(v) => prefix_end(&enc(v)).unwrap_or_else(|| enc(v)), Bound::Unbounded => { let mut k = ip.clone(); k.push(1); k } };
                let hi_k: Option<Vec<u8>> = match hi { Bound::Included(v) => prefix_end(&enc(v)), Bound::Excluded(v) => Some(enc(v)), Bound::Unbounded => prefix_end(&ip) };
                let hb = match &hi_k { Some(h) => Bound::Excluded(h.as_slice()), None => Bound::Unbounded };
                let it = self.kv.range(Bound::Included(lo_k.as_slice()), hb);
                let go = |k: &[u8], f: &mut F| -> bool {
                    let id = rowid_from_key(&k[k.len() - 8..]);
                    match self.kv.get(&t.row_key(id)) { Some(raw) => one(id, raw, f), None => true }
                };
                if desc { for (k, _) in it.rev() { if !go(k, &mut f) { break; } } } else { for (k, _) in it { if !go(k, &mut f) { break; } } }
            }
        }
    }

    fn select(&self, s: &Select, params: &[Value]) -> R<QueryResult> {
        let Some(tn) = &s.table else {
            // FROM'siz: SELECT 1+1
            let mut cols = vec![];
            let mut row = vec![];
            for (i, it) in s.items.iter().enumerate() {
                match it { SelItem::Expr(e, a) => { cols.push(a.clone().unwrap_or_else(|| format!("expr{}", i + 1))); row.push(eval(e, &[], params)?); } SelItem::Star => return err("FROM'siz * ishlamaydi") }
            }
            return Ok(QueryResult { columns: cols, rows: vec![row], ..Default::default() });
        };
        let t = self.table(tn)?;
        let w = match &s.wher { Some(e) => Some(bind(e, &t)?), None => None };
        let (acc, cov) = plan(&t, w.as_ref(), params);
        let mut need_m = 0u64;
        if let Some(w) = &w { cols_used(w, &mut need_m); }
        let w = if cov { None } else { w };

        let mut cols: Vec<String> = vec![];
        let mut items: Vec<(Expr, bool)> = vec![]; // (ifoda, agregatmi)
        for (i, it) in s.items.iter().enumerate() {
            match it {
                SelItem::Star => for (ci, c) in t.cols.iter().enumerate() { cols.push(c.name.clone()); items.push((Expr::ColIdx(ci), false)); },
                SelItem::Expr(e, a) => {
                    let b = bind(e, &t)?;
                    cols.push(a.clone().unwrap_or_else(|| match e { Expr::Col(n) => n.clone(), _ => format!("expr{}", i + 1) }));
                    let agg = is_agg(&b);
                    items.push((b, agg));
                }
            }
        }
        let any_agg = items.iter().any(|x| x.1);
        for (e, _) in &items { cols_used(e, &mut need_m); }
        for (e, _) in &s.order { if let Ok(b) = bind(e, &t) { cols_used(&b, &mut need_m); } }
        let need = if t.cols.len() <= 63 { Some(need_m) } else { None };
        let lim = match &s.limit { Some(e) => Some(to_usize(&eval(e, &[], params)?)?), None => None };
        let off = match &s.offset { Some(e) => to_usize(&eval(e, &[], params)?)?, None => 0 };
        let mut err_slot: Option<DbError> = None;

        if any_agg {
            if items.iter().any(|x| !x.1) { return err("agregat bilan oddiy ustunni aralashtirib bo'lmaydi (GROUP BY yo'q)"); }
            let mut aggs: Vec<Agg> = items.iter().map(|(e, _)| Agg::new(e)).collect::<R<_>>()?;
            self.scan(&t, &acc, false, need, |_, row| {
                if let Some(w) = &w { match eval(w, row, params) { Ok(v) => if !v.truthy() { return true; }, Err(e) => { err_slot = Some(e); return false; } } }
                for a in aggs.iter_mut() { if let Err(e) = a.feed(row, params) { err_slot = Some(e); return false; } }
                true
            });
            if let Some(e) = err_slot { return Err(e); }
            return Ok(QueryResult { columns: cols, rows: vec![aggs.iter().map(|a| a.result()).collect()], ..Default::default() });
        }

        let order: Vec<(Expr, bool)> = s.order.iter().map(|(e, d)| Ok((bind(e, &t)?, *d))).collect::<R<_>>()?;
        // UZ: ORDER BY rowid va kirish yo'li rowid tartibida bo'lsa saralash kerak emas. EN: skip sorting when the scan order already matches.
        let natural = order.len() == 1 && matches!(&order[0].0, Expr::ColIdx(c) if Some(*c) == t.rowid_col) && matches!(acc, Access::Full | Access::Pk(..) | Access::PkEq(_));
        let no_order = order.is_empty();
        let mut rows: Vec<(Vec<Value>, Vec<Value>)> = Vec::with_capacity(lim.map_or(16, |l| l.min(1024))); // (natija, saralash kalitlari)
        let mut skipped = 0usize;
        let early = natural || no_order;
        let desc = natural && order[0].1;
        self.scan(&t, &acc, desc, need, |_, row| {
            if let Some(w) = &w { match eval(w, row, params) { Ok(v) => if !v.truthy() { return true; }, Err(e) => { err_slot = Some(e); return false; } } }
            if early {
                if skipped < off { skipped += 1; return true; }
                if let Some(l) = lim { if rows.len() >= l { return false; } }
            }
            let mut out = Vec::with_capacity(items.len());
            for (e, _) in &items { match eval(e, row, params) { Ok(v) => out.push(v), Err(e) => { err_slot = Some(e); return false; } } }
            let mut keys = vec![];
            if !early { for (e, _) in &order { match eval(e, row, params) { Ok(v) => keys.push(v), Err(e) => { err_slot = Some(e); return false; } } } }
            rows.push((out, keys));
            if early { if let Some(l) = lim { if rows.len() >= l { return false; } } }
            true
        });
        if let Some(e) = err_slot { return Err(e); }
        if !early {
            rows.sort_by(|a, b| {
                for (i, (_, d)) in order.iter().enumerate() {
                    let o = total_cmp(&a.1[i], &b.1[i]);
                    if o != Ordering::Equal { return if *d { o.reverse() } else { o }; }
                }
                Ordering::Equal
            });
            let it = rows.into_iter().skip(off);
            let rows: Vec<Vec<Value>> = match lim { Some(l) => it.take(l).map(|x| x.0).collect(), None => it.map(|x| x.0).collect() };
            return Ok(QueryResult { columns: cols, rows, ..Default::default() });
        }
        Ok(QueryResult { columns: cols, rows: rows.into_iter().map(|x| x.0).collect(), ..Default::default() })
    }
}

fn bnd(x: &Bound<Vec<u8>>) -> Bound<&[u8]> {
    match x { Bound::Included(v) => Bound::Included(v.as_slice()), Bound::Excluded(v) => Bound::Excluded(v.as_slice()), Bound::Unbounded => Bound::Unbounded }
}

fn to_usize(v: &Value) -> R<usize> {
    match v { Value::Int(i) if *i >= 0 => Ok(*i as usize), Value::Int(_) => Ok(0), _ => err("LIMIT/OFFSET butun son bo'lishi kerak") }
}

// ── kirish yo'li rejalashtirish / access planning ─────────────────────────────────────────────────────
#[derive(Debug)]
enum Access { Full, PkEq(i64), Pk(Bound<i64>, Bound<i64>), Idx(usize, Bound<Value>, Bound<Value>) }

fn conjuncts<'a>(e: &'a Expr, out: &mut Vec<&'a Expr>) {
    if let Expr::Bin(l, BinOp::And, r) = e { conjuncts(l, out); conjuncts(r, out); } else { out.push(e); }
}

/// UZ: kirish yo'li + `true` bo'lsa WHERE to'liq shu yo'l bilan qoplangan (qayta tekshirish shart emas). EN: access path + whether it fully covers the WHERE clause.
fn plan(t: &Table, w: Option<&Expr>, params: &[Value]) -> (Access, bool) {
    let Some(w) = w else { return (Access::Full, true) };
    let mut cs = vec![];
    conjuncts(w, &mut cs);
    let cs_len = cs.len();
    // (ustun, amal, qiymat) — amal ustun tomonda turadigan shaklga keltiriladi
    let mut preds: Vec<(usize, BinOp, Value)> = vec![];
    for c in cs {
        if let Expr::Bin(l, op, r) = c {
            let flip = |o: BinOp| match o { BinOp::Lt => BinOp::Gt, BinOp::Le => BinOp::Ge, BinOp::Gt => BinOp::Lt, BinOp::Ge => BinOp::Le, x => x };
            if !matches!(op, BinOp::Eq | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge) { continue; }
            let cv = |e: &Expr| match e { Expr::Lit(v) => Some(v.clone()), Expr::Param(i) => params.get(*i).cloned(), _ => None };
            match (&**l, &**r) {
                (Expr::ColIdx(ci), other) => if let Some(v) = cv(other) { if !v.is_null() { preds.push((*ci, *op, v)); } },
                (other, Expr::ColIdx(ci)) => if let Some(v) = cv(other) { if !v.is_null() { preds.push((*ci, flip(*op), v)); } },
                _ => {}
            }
        }
    }
    if let Some(rc) = t.rowid_col {
        if let Some((_, _, Value::Int(i))) = preds.iter().find(|(c, op, v)| *c == rc && *op == BinOp::Eq && matches!(v, Value::Int(_))) { return (Access::PkEq(*i), cs_len == 1); }
    }
    for (xi, ix) in t.indexes.iter().enumerate() {
        if let Some((_, _, v)) = preds.iter().find(|(c, op, _)| *c == ix.col && *op == BinOp::Eq) { return (Access::Idx(xi, Bound::Included(v.clone()), Bound::Included(v.clone())), false); }
    }
    if let Some(rc) = t.rowid_col {
        let (mut lo, mut hi) = (Bound::Unbounded, Bound::Unbounded);
        let mut any = false;
        let (mut nlo, mut nhi) = (0usize, 0usize);
        for (c, op, v) in &preds {
            if *c != rc { continue; }
            let Value::Int(i) = v else { continue };
            match op { BinOp::Gt => { lo = Bound::Excluded(*i); any = true; nlo += 1; } BinOp::Ge => { lo = Bound::Included(*i); any = true; nlo += 1; } BinOp::Lt => { hi = Bound::Excluded(*i); any = true; nhi += 1; } BinOp::Le => { hi = Bound::Included(*i); any = true; nhi += 1; } _ => {} }
        }
        if any { return (Access::Pk(lo, hi), nlo <= 1 && nhi <= 1 && nlo + nhi == cs_len); }
    }
    for (xi, ix) in t.indexes.iter().enumerate() {
        let (mut lo, mut hi) = (Bound::Unbounded, Bound::Unbounded);
        let mut any = false;
        for (c, op, v) in &preds {
            if *c != ix.col { continue; }
            match op { BinOp::Gt => { lo = Bound::Excluded(v.clone()); any = true; } BinOp::Ge => { lo = Bound::Included(v.clone()); any = true; } BinOp::Lt => { hi = Bound::Excluded(v.clone()); any = true; } BinOp::Le => { hi = Bound::Included(v.clone()); any = true; } _ => {} }
        }
        if any {
            // UZ: indeks kaliti sinfi bo'yicha: faqat bir turdagi (masalan, son) chegara bo'lsa qo'llaymiz. EN: only use when bounds share a class with the column values.
            return (Access::Idx(xi, lo, hi), false);
        }
    }
    (Access::Full, false)
}

// ── ifodalarni bog'lash va hisoblash / bind + eval ────────────────────────────────────────────────────
fn bind(e: &Expr, t: &Table) -> R<Expr> {
    Ok(match e {
        Expr::Col(n) => Expr::ColIdx(t.col(n).ok_or_else(|| DbError(format!("ustun yo'q (no such column): {n}")))?),
        Expr::Bin(l, o, r) => Expr::Bin(Box::new(bind(l, t)?), *o, Box::new(bind(r, t)?)),
        Expr::Not(x) => Expr::Not(Box::new(bind(x, t)?)),
        Expr::Neg(x) => Expr::Neg(Box::new(bind(x, t)?)),
        Expr::IsNull(x, n) => Expr::IsNull(Box::new(bind(x, t)?), *n),
        Expr::Like(a, b, n) => Expr::Like(Box::new(bind(a, t)?), Box::new(bind(b, t)?), *n),
        Expr::In(a, l, n) => Expr::In(Box::new(bind(a, t)?), l.iter().map(|x| bind(x, t)).collect::<R<_>>()?, *n),
        Expr::Func(n, a, s) => Expr::Func(n.clone(), a.iter().map(|x| bind(x, t)).collect::<R<_>>()?, *s),
        x => x.clone(),
    })
}

fn cols_used(e: &Expr, m: &mut u64) {
    match e {
        Expr::ColIdx(i) => *m |= 1u64 << (*i).min(63),
        Expr::Bin(l, _, r) | Expr::Like(l, r, _) => { cols_used(l, m); cols_used(r, m); }
        Expr::Not(x) | Expr::Neg(x) | Expr::IsNull(x, _) => cols_used(x, m),
        Expr::In(a, l, _) => { cols_used(a, m); for x in l { cols_used(x, m); } }
        Expr::Func(_, a, _) => for x in a { cols_used(x, m); },
        _ => {}
    }
}

fn is_agg(e: &Expr) -> bool { matches!(e, Expr::Func(n, _, _) if matches!(n.as_str(), "count" | "sum" | "min" | "max" | "avg")) }

fn b2v(b: bool) -> Value { Value::Int(b as i64) }

fn num(v: &Value) -> Option<Value> {
    match v {
        Value::Int(_) | Value::Real(_) => Some(v.clone()),
        Value::Text(s) => { let s = s.trim(); if let Ok(i) = s.parse::<i64>() { Some(Value::Int(i)) } else { Some(Value::Real(s.parse::<f64>().unwrap_or(0.0))) } }
        Value::Null => None,
        Value::Blob(_) => Some(Value::Int(0)),
    }
}

fn arith(a: &Value, op: BinOp, b: &Value) -> Value {
    let (Some(x), Some(y)) = (num(a), num(b)) else { return Value::Null };
    if let (Value::Int(i), Value::Int(j)) = (&x, &y) {
        let r = match op {
            BinOp::Add => i.checked_add(*j),
            BinOp::Sub => i.checked_sub(*j),
            BinOp::Mul => i.checked_mul(*j),
            BinOp::Div => { if *j == 0 { return Value::Null; } i.checked_div(*j) }
            BinOp::Mod => { if *j == 0 { return Value::Null; } i.checked_rem(*j) }
            _ => None,
        };
        if let Some(r) = r { return Value::Int(r); }
    }
    let (f, g) = (x.as_f64().unwrap_or(0.0), y.as_f64().unwrap_or(0.0));
    match op {
        BinOp::Add => Value::Real(f + g),
        BinOp::Sub => Value::Real(f - g),
        BinOp::Mul => Value::Real(f * g),
        BinOp::Div => if g == 0.0 { Value::Null } else { Value::Real(f / g) },
        BinOp::Mod => if g == 0.0 { Value::Null } else { Value::Real(f % g) },
        _ => Value::Null,
    }
}

fn like(text: &str, pat: &str) -> bool {
    let t: Vec<char> = text.chars().flat_map(|c| c.to_lowercase()).collect();
    let p: Vec<char> = pat.chars().flat_map(|c| c.to_lowercase()).collect();
    fn m(t: &[char], p: &[char]) -> bool {
        match p.first() {
            None => t.is_empty(),
            Some('%') => (0..=t.len()).any(|i| m(&t[i..], &p[1..])),
            Some('_') => !t.is_empty() && m(&t[1..], &p[1..]),
            Some(c) => t.first() == Some(c) && m(&t[1..], &p[1..]),
        }
    }
    m(&t, &p)
}

fn text_of(v: &Value) -> String {
    match v { Value::Text(s) => s.clone(), Value::Int(i) => i.to_string(), Value::Real(r) => r.to_string(), Value::Null => String::new(), Value::Blob(b) => String::from_utf8_lossy(b).into_owned() }
}

/// UZ: nusxa olmasdan operandga havola (ustun/literal/parametr). EN: borrow an operand without cloning.
#[inline]
fn peek<'a>(e: &'a Expr, row: &'a [Value], params: &'a [Value]) -> Option<&'a Value> {
    match e { Expr::Lit(v) => Some(v), Expr::ColIdx(i) => row.get(*i), Expr::Param(i) => params.get(*i), _ => None }
}

fn eval(e: &Expr, row: &[Value], params: &[Value]) -> R<Value> {
    Ok(match e {
        Expr::Lit(v) => v.clone(),
        Expr::ColIdx(i) => row.get(*i).cloned().unwrap_or(Value::Null),
        Expr::Col(n) => return err(format!("ustun bu yerda ishlatilmaydi: {n}")),
        Expr::Param(i) => params.get(*i).cloned().ok_or_else(|| DbError(format!("{}-parametr berilmagan (missing parameter)", i + 1)))?,
        Expr::Neg(x) => match eval(x, row, params)? { Value::Int(i) => i.checked_neg().map_or(Value::Real(-(i as f64)), Value::Int), Value::Real(r) => Value::Real(-r), Value::Null => Value::Null, v => arith(&Value::Int(0), BinOp::Sub, &v) },
        Expr::Not(x) => { let v = eval(x, row, params)?; if v.is_null() { Value::Null } else { b2v(!v.truthy()) } }
        Expr::IsNull(x, neg) => { let n = eval(x, row, params)?.is_null(); b2v(n != *neg) }
        Expr::Like(a, p, neg) => {
            let (a, p) = (eval(a, row, params)?, eval(p, row, params)?);
            if a.is_null() || p.is_null() { Value::Null } else { b2v(like(&text_of(&a), &text_of(&p)) != *neg) }
        }
        Expr::In(a, list, neg) => {
            let a = eval(a, row, params)?;
            if a.is_null() { return Ok(Value::Null); }
            let mut saw_null = false;
            let mut hit = false;
            for x in list {
                let v = eval(x, row, params)?;
                match sql_cmp(&a, &v) { None => saw_null = true, Some(Ordering::Equal) => { hit = true; break; } _ => {} }
            }
            if hit { b2v(!*neg) } else if saw_null { Value::Null } else { b2v(*neg) }
        }
        Expr::Bin(l, op, r) => {
            match op {
                BinOp::And => {
                    let a = eval(l, row, params)?;
                    if !a.is_null() && !a.truthy() { return Ok(b2v(false)); }
                    let b = eval(r, row, params)?;
                    if !b.is_null() && !b.truthy() { return Ok(b2v(false)); }
                    return Ok(if a.is_null() || b.is_null() { Value::Null } else { b2v(true) });
                }
                BinOp::Or => {
                    let a = eval(l, row, params)?;
                    if a.truthy() { return Ok(b2v(true)); }
                    let b = eval(r, row, params)?;
                    if b.truthy() { return Ok(b2v(true)); }
                    return Ok(if a.is_null() || b.is_null() { Value::Null } else { b2v(false) });
                }
                _ => {}
            }
            if matches!(op, BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge) {
                if let (Some(a), Some(b)) = (peek(l, row, params), peek(r, row, params)) {
                    return Ok(match sql_cmp(a, b) {
                        None => Value::Null,
                        Some(o) => b2v(match op { BinOp::Eq => o == Ordering::Equal, BinOp::Ne => o != Ordering::Equal, BinOp::Lt => o == Ordering::Less, BinOp::Le => o != Ordering::Greater, BinOp::Gt => o == Ordering::Greater, _ => o != Ordering::Less }),
                    });
                }
            }
            let (a, b) = (eval(l, row, params)?, eval(r, row, params)?);
            match op {
                BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => match sql_cmp(&a, &b) {
                    None => Value::Null,
                    Some(o) => b2v(match op { BinOp::Eq => o == Ordering::Equal, BinOp::Ne => o != Ordering::Equal, BinOp::Lt => o == Ordering::Less, BinOp::Le => o != Ordering::Greater, BinOp::Gt => o == Ordering::Greater, _ => o != Ordering::Less }),
                },
                _ => arith(&a, *op, &b),
            }
        }
        Expr::Func(n, args, _) => {
            let a: Vec<Value> = args.iter().map(|x| eval(x, row, params)).collect::<R<_>>()?;
            match (n.as_str(), a.as_slice()) {
                ("lower", [v]) => if v.is_null() { Value::Null } else { Value::Text(text_of(v).to_lowercase()) },
                ("upper", [v]) => if v.is_null() { Value::Null } else { Value::Text(text_of(v).to_uppercase()) },
                ("length", [v]) => match v { Value::Null => Value::Null, Value::Blob(b) => Value::Int(b.len() as i64), x => Value::Int(text_of(x).chars().count() as i64) },
                ("abs", [v]) => match v { Value::Int(i) => Value::Int(i.wrapping_abs()), Value::Real(r) => Value::Real(r.abs()), _ => Value::Null },
                ("coalesce", list) if !list.is_empty() => list.iter().find(|x| !x.is_null()).cloned().unwrap_or(Value::Null),
                (f, _) if matches!(f, "count" | "sum" | "min" | "max" | "avg") => return err(format!("agregat {f}() bu yerda ishlamaydi")),
                (f, _) => return err(format!("noma'lum funksiya (unknown function): {f}")),
            }
        }
    })
}

// ── agregatlar / aggregates ───────────────────────────────────────────────────────────────────────────
struct Agg { f: String, arg: Option<Expr>, count: i64, isum: i64, fsum: f64, float: bool, ov: bool, best: Option<Value> }

impl Agg {
    fn new(e: &Expr) -> R<Agg> {
        match e {
            Expr::Func(n, a, star) => {
                if *star { if n != "count" { return err("faqat COUNT(*) mumkin"); } return Ok(Agg { f: n.clone(), arg: None, count: 0, isum: 0, fsum: 0.0, float: false, ov: false, best: None }); }
                if a.len() != 1 { return err(format!("{n}() bitta argument oladi")); }
                Ok(Agg { f: n.clone(), arg: Some(a[0].clone()), count: 0, isum: 0, fsum: 0.0, float: false, ov: false, best: None })
            }
            _ => err("agregat kutilgan"),
        }
    }
    fn feed(&mut self, row: &[Value], params: &[Value]) -> R<()> {
        let Some(a) = &self.arg else { self.count += 1; return Ok(()) };
        let owned;
        let v: &Value = match a {
            Expr::ColIdx(i) if *i < row.len() => &row[*i],
            _ => { owned = eval(a, row, params)?; &owned }
        };
        if v.is_null() { return Ok(()); }
        self.count += 1;
        match self.f.as_str() {
            "sum" | "avg" => match num(v) {
                Some(Value::Int(i)) => { match self.isum.checked_add(i) { Some(s) => self.isum = s, None => { self.ov = true; } } self.fsum += i as f64; }
                Some(Value::Real(r)) => { self.float = true; self.fsum += r; }
                _ => {}
            },
            "min" => if self.best.as_ref().map_or(true, |b| total_cmp(v, b) == Ordering::Less) { self.best = Some(v.clone()); },
            "max" => if self.best.as_ref().map_or(true, |b| total_cmp(v, b) == Ordering::Greater) { self.best = Some(v.clone()); },
            _ => {}
        }
        Ok(())
    }
    fn result(&self) -> Value {
        match self.f.as_str() {
            "count" => Value::Int(self.count),
            "sum" => if self.count == 0 { Value::Null } else if self.float || self.ov { Value::Real(self.fsum) } else { Value::Int(self.isum) },
            "avg" => if self.count == 0 { Value::Null } else { Value::Real(self.fsum / self.count as f64) },
            _ => self.best.clone().unwrap_or(Value::Null),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(db: &mut Database, sql: &str) -> QueryResult { db.execute(sql, &[]).unwrap_or_else(|e| panic!("{sql}: {e}")) }
    fn ints(r: &QueryResult, col: usize) -> Vec<i64> { r.rows.iter().map(|x| if let Value::Int(i) = x[col] { i } else { panic!("int kutilgan: {:?}", x[col]) }).collect() }

    fn sample() -> Database {
        let mut db = Database::memory();
        q(&mut db, "CREATE TABLE t (id INTEGER PRIMARY KEY, a INTEGER, b TEXT, c REAL)");
        for i in 1..=50 { q(&mut db, &format!("INSERT INTO t (id,a,b,c) VALUES ({i}, {}, 'n{}', {}.5)", i % 7, i % 5, i)); }
        db
    }

    #[test]
    fn basic_crud() {
        let mut db = sample();
        assert_eq!(q(&mut db, "SELECT COUNT(*) FROM t").rows[0][0], Value::Int(50));
        let r = q(&mut db, "SELECT id, b FROM t WHERE id = 7");
        assert_eq!(r.rows, vec![vec![Value::Int(7), Value::Text("n2".into())]]);
        assert_eq!(q(&mut db, "UPDATE t SET a = a + 100 WHERE id <= 3").changes, 3);
        assert_eq!(ints(&q(&mut db, "SELECT a FROM t WHERE id <= 3 ORDER BY id"), 0), vec![101, 102, 103]);
        assert_eq!(q(&mut db, "DELETE FROM t WHERE a >= 100").changes, 3);
        assert_eq!(q(&mut db, "SELECT COUNT(*) FROM t").rows[0][0], Value::Int(47));
    }

    #[test]
    fn index_and_scan_agree() {
        let mut db = sample();
        let before: Vec<i64> = ints(&q(&mut db, "SELECT id FROM t WHERE a = 3 ORDER BY id"), 0);
        let before_rng = ints(&q(&mut db, "SELECT id FROM t WHERE a > 2 AND a <= 5 ORDER BY id"), 0);
        q(&mut db, "CREATE INDEX ia ON t(a)");
        assert_eq!(ints(&q(&mut db, "SELECT id FROM t WHERE a = 3 ORDER BY id"), 0), before);
        assert_eq!(ints(&q(&mut db, "SELECT id FROM t WHERE a > 2 AND a <= 5 ORDER BY id"), 0), before_rng);
        // indeks yozuvlari UPDATE/DELETE bilan sinxron / index stays in sync
        q(&mut db, "UPDATE t SET a = 99 WHERE id = 3");
        q(&mut db, "DELETE FROM t WHERE id = 10");
        assert_eq!(ints(&q(&mut db, "SELECT id FROM t WHERE a = 99"), 0), vec![3]);
        let now: Vec<i64> = ints(&q(&mut db, "SELECT id FROM t WHERE a = 3 ORDER BY id"), 0);
        assert!(!now.contains(&10));
        let manual: Vec<i64> = ints(&q(&mut db, "SELECT id FROM t WHERE a + 0 = 3 ORDER BY id"), 0);
        assert_eq!(now, manual);
    }

    #[test]
    fn order_limit_offset() {
        let mut db = sample();
        assert_eq!(ints(&q(&mut db, "SELECT id FROM t ORDER BY id DESC LIMIT 3"), 0), vec![50, 49, 48]);
        assert_eq!(ints(&q(&mut db, "SELECT id FROM t WHERE id >= 10 ORDER BY id LIMIT 3 OFFSET 2"), 0), vec![12, 13, 14]);
        assert_eq!(ints(&q(&mut db, "SELECT id FROM t ORDER BY a DESC, id ASC LIMIT 2"), 0), vec![6, 13]);
        assert_eq!(q(&mut db, "SELECT id FROM t LIMIT 5").rows.len(), 5);
    }

    #[test]
    fn aggregates() {
        let mut db = sample();
        let r = q(&mut db, "SELECT COUNT(*), SUM(a), MIN(a), MAX(a), AVG(id) FROM t");
        assert_eq!(r.rows[0][0], Value::Int(50));
        assert_eq!(r.rows[0][2], Value::Int(0));
        assert_eq!(r.rows[0][3], Value::Int(6));
        assert_eq!(r.rows[0][4], Value::Real(25.5));
        assert_eq!(q(&mut db, "SELECT SUM(a) FROM t WHERE id > 1000").rows[0][0], Value::Null);
    }

    #[test]
    fn null_and_three_valued_logic() {
        let mut db = Database::memory();
        q(&mut db, "CREATE TABLE n (id INTEGER PRIMARY KEY, v INTEGER)");
        q(&mut db, "INSERT INTO n (v) VALUES (1),(NULL),(3)");
        assert_eq!(ints(&q(&mut db, "SELECT id FROM n WHERE v = 1"), 0), vec![1]);
        assert_eq!(ints(&q(&mut db, "SELECT id FROM n WHERE v IS NULL"), 0), vec![2]);
        assert_eq!(q(&mut db, "SELECT id FROM n WHERE v != 1").rows.len(), 1, "NULL != 1 noaniq, qator chiqmaydi");
        assert_eq!(ints(&q(&mut db, "SELECT id FROM n WHERE v IN (1, 3) ORDER BY id"), 0), vec![1, 3]);
        assert_eq!(q(&mut db, "SELECT COUNT(v), COUNT(*) FROM n").rows[0], vec![Value::Int(2), Value::Int(3)]);
    }

    #[test]
    fn constraints() {
        let mut db = Database::memory();
        q(&mut db, "CREATE TABLE u (id INTEGER PRIMARY KEY, email TEXT UNIQUE, name TEXT NOT NULL)");
        q(&mut db, "INSERT INTO u (id,email,name) VALUES (1,'a@x','A')");
        assert!(db.execute("INSERT INTO u (id,email,name) VALUES (1,'b@x','B')", &[]).is_err(), "pk takrori");
        assert!(db.execute("INSERT INTO u (id,email,name) VALUES (2,'a@x','B')", &[]).is_err(), "unique takrori");
        assert!(db.execute("INSERT INTO u (id,email) VALUES (3,'c@x')", &[]).is_err(), "not null");
        assert_eq!(q(&mut db, "SELECT COUNT(*) FROM u").rows[0][0], Value::Int(1), "xato statement hech narsa qoldirmaydi");
        q(&mut db, "INSERT INTO u (email,name) VALUES ('z@x','Z')");
        assert_eq!(ints(&q(&mut db, "SELECT id FROM u WHERE email = 'z@x'"), 0), vec![2]);
    }

    #[test]
    fn transactions_commit_and_rollback() {
        let mut db = sample();
        q(&mut db, "BEGIN");
        q(&mut db, "DELETE FROM t WHERE id <= 10");
        q(&mut db, "INSERT INTO t (id,a,b,c) VALUES (1000, 1, 'x', 1.0)");
        assert_eq!(q(&mut db, "SELECT COUNT(*) FROM t").rows[0][0], Value::Int(41), "tranzaksiya o'z yozuvlarini ko'radi");
        q(&mut db, "ROLLBACK");
        assert_eq!(q(&mut db, "SELECT COUNT(*) FROM t").rows[0][0], Value::Int(50));
        q(&mut db, "BEGIN");
        q(&mut db, "DELETE FROM t WHERE id <= 10");
        q(&mut db, "COMMIT");
        assert_eq!(q(&mut db, "SELECT COUNT(*) FROM t").rows[0][0], Value::Int(40));
        // tranzaksiya ichida xato — faqat shu statement qaytadi
        q(&mut db, "BEGIN");
        q(&mut db, "DELETE FROM t WHERE id = 11");
        assert!(db.execute("INSERT INTO t (id,a,b,c) VALUES (12, 1, 'dup', 1.0)", &[]).is_err());
        q(&mut db, "COMMIT");
        assert_eq!(q(&mut db, "SELECT COUNT(*) FROM t").rows[0][0], Value::Int(39));
    }

    #[test]
    fn ddl_rollback_restores_catalog() {
        let mut db = Database::memory();
        q(&mut db, "BEGIN");
        q(&mut db, "CREATE TABLE x (id INTEGER PRIMARY KEY)");
        q(&mut db, "ROLLBACK");
        assert!(db.execute("SELECT * FROM x", &[]).is_err());
        q(&mut db, "CREATE TABLE x (id INTEGER PRIMARY KEY, v TEXT)");
        q(&mut db, "DROP TABLE x");
        assert!(db.execute("SELECT * FROM x", &[]).is_err());
        q(&mut db, "DROP TABLE IF EXISTS x");
    }

    #[test]
    fn params_and_like_and_text_index() {
        let mut db = Database::memory();
        q(&mut db, "CREATE TABLE w (id INTEGER PRIMARY KEY, name TEXT)");
        q(&mut db, "CREATE INDEX iw ON w(name)");
        for (i, n) in ["anna", "Anvar", "bobur", "ann", "anna\u{1}x"].iter().enumerate() {
            db.execute("INSERT INTO w (id, name) VALUES (?, ?)", &[Value::Int(i as i64 + 1), Value::Text(n.to_string())]).unwrap();
        }
        let r = db.execute("SELECT id FROM w WHERE name = ?", &[Value::Text("anna".into())]).unwrap();
        assert_eq!(ints(&r, 0), vec![1], "faqat 'anna' ning o'zi, uzunroq nomlar emas");
        let r = db.execute("SELECT id FROM w WHERE name LIKE ? ORDER BY id", &[Value::Text("an%".into())]).unwrap();
        assert_eq!(ints(&r, 0), vec![1, 2, 4, 5]);
        let r = db.execute("SELECT id FROM w WHERE name >= ? AND name < ? ORDER BY id", &[Value::Text("anna".into()), Value::Text("b".into())]).unwrap();
        assert_eq!(ints(&r, 0), vec![1, 5]);
    }

    #[test]
    fn chunked_index_build_matches_scan() {
        // UZ: 40 000 qator > bir bo'lak (16 384): indeks bo'laklab quriladi, natija to'liq skanerga teng bo'lishi shart. EN: larger than one chunk.
        let mut db = Database::memory();
        q(&mut db, "CREATE TABLE t (id INTEGER PRIMARY KEY, a INTEGER, b TEXT)");
        q(&mut db, "BEGIN");
        for i in 0..40_000i64 { db.execute("INSERT INTO t VALUES (?, ?, ?)", &[Value::Int(i + 1), Value::Int(i % 97), Value::Text(format!("n{i}"))]).unwrap(); }
        q(&mut db, "COMMIT");
        let before: Vec<i64> = ints(&q(&mut db, "SELECT id FROM t WHERE a = 5 ORDER BY id"), 0);
        q(&mut db, "CREATE INDEX ia ON t(a)");
        let after: Vec<i64> = ints(&q(&mut db, "SELECT id FROM t WHERE a = 5 ORDER BY id"), 0);
        assert_eq!(before, after);
        assert_eq!(ints(&q(&mut db, "SELECT COUNT(*) FROM t WHERE a >= 90"), 0)[0], (0..40_000i64).filter(|i| i % 97 >= 90).count() as i64);
        // indeks yangi yozuvlar bilan ham izchil / stays consistent with later writes
        q(&mut db, "DELETE FROM t WHERE id <= 1000");
        q(&mut db, "UPDATE t SET a = 200 WHERE id = 5000");
        assert_eq!(ints(&q(&mut db, "SELECT id FROM t WHERE a = 200"), 0), vec![5000]);
    }

    #[test]
    fn persistence_roundtrip_with_schema() {
        let d = std::env::temp_dir().join(format!("uzcodersdb_dbtest_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        {
            let mut db = Database::open(&d, Sync::Always).unwrap();
            q(&mut db, "CREATE TABLE p (id INTEGER PRIMARY KEY, a INTEGER, s TEXT)");
            q(&mut db, "CREATE INDEX pa ON p(a)");
            q(&mut db, "BEGIN");
            for i in 1..=100 { q(&mut db, &format!("INSERT INTO p (a, s) VALUES ({}, 's{}')", i % 10, i)); }
            q(&mut db, "COMMIT");
            q(&mut db, "BEGIN");
            q(&mut db, "DELETE FROM p WHERE id = 1");
            q(&mut db, "ROLLBACK");
            q(&mut db, "UPDATE p SET s = 'changed' WHERE id = 50");
        }
        let mut db = Database::open(&d, Sync::Always).unwrap();
        assert_eq!(q(&mut db, "SELECT COUNT(*) FROM p").rows[0][0], Value::Int(100));
        assert_eq!(q(&mut db, "SELECT s FROM p WHERE id = 50").rows[0][0], Value::Text("changed".into()));
        assert_eq!(q(&mut db, "SELECT COUNT(*) FROM p WHERE a = 3").rows[0][0], Value::Int(10), "indeks tiklangan");
        q(&mut db, "INSERT INTO p (a, s) VALUES (1, 'new')");
        assert_eq!(ints(&q(&mut db, "SELECT id FROM p ORDER BY id DESC LIMIT 1"), 0), vec![101], "yangi rowid eng kattasidan keyin");
        db.checkpoint().unwrap();
        drop(db);
        let mut db = Database::open(&d, Sync::Always).unwrap();
        assert_eq!(q(&mut db, "SELECT COUNT(*) FROM p").rows[0][0], Value::Int(101));
        let _ = std::fs::remove_dir_all(&d);
    }
}
