//! 内嵌 mtDNA 系统发育树的查询库。
//!
//! ```
//! let t = my_hapname::tree("mitotree").unwrap();
//! assert_eq!(t.parent("h1a1").unwrap(), Some("H1a1'117"));
//! ```

use flate2::read::GzDecoder;
use indexmap::IndexMap;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::sync::OnceLock;

pub const DEFAULT_TREE: &str = "mitotree";

/// 内嵌的树：键名与 gzip 压缩的 JSON。
const DATA: [(&str, &[u8]); 2] = [
    ("mitotree", include_bytes!("../data/mitotree.json.gz")),
    ("phylotree17", include_bytes!("../data/phylotree17.json.gz")),
];

#[derive(Debug)]
pub enum Error {
    /// 查询的单倍群不在当前树中。
    NotFound { name: String, tree: String, suggestions: Vec<String> },
    Invalid(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NotFound { name, tree, suggestions } => {
                let name = quote(name);
                write!(f, "Haplogroup {name} not found in {tree} / 单倍群 {name} 不在 {tree} 中")?;
                if !suggestions.is_empty() {
                    write!(f, "; did you mean / 是否想查: {}", suggestions.join(", "))?;
                }
                Ok(())
            }
            Error::Invalid(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

fn quote(s: &str) -> String {
    let q = if s.contains('\'') && !s.contains('"') { '"' } else { '\'' };
    let body = s.replace('\\', "\\\\").replace('\n', "\\n").replace('\t', "\\t").replace('\r', "\\r");
    format!("{q}{}{q}", body.replace(q, &format!("\\{q}")))
}

/// 一个单倍群的记录。
#[derive(Debug, Clone, Deserialize)]
pub struct Node {
    pub parent: Option<String>,
    pub level: i64,
    pub mutations: Vec<String>,
    /// v2（简略）划分；根节点没有。
    #[serde(rename = "macro")]
    pub macro_v2: Option<String>,
    /// v1（详细）划分。
    pub macro_v1: Option<String>,
}

impl Node {
    /// `version`：1 为详细划分，2 为简略划分。
    pub fn macro_group(&self, version: u8) -> Option<&str> {
        if version == 1 { self.macro_v1.as_deref() } else { self.macro_v2.as_deref() }
    }
}

#[derive(Deserialize)]
struct Payload {
    key: String,
    name: String,
    root: String,
    #[serde(default)]
    metadata: serde_json::Value,
    #[serde(default)]
    aliases: IndexMap<String, String>,
    nodes: IndexMap<String, Node>,
}

/// 一棵 mtDNA 系统发育树。
pub struct Tree {
    pub key: String,
    pub name: String,
    pub root: String,
    pub metadata: serde_json::Value,
    nodes: IndexMap<String, Node>,
    aliases: IndexMap<String, String>,
    children: OnceLock<HashMap<String, Vec<String>>>,
    lower: OnceLock<HashMap<String, String>>,
}

/// 名称按长度、再按字典序排序。
fn by_length(names: &mut [&str]) {
    names.sort_by_cached_key(|n| (n.chars().count(), *n));
}

/// 归一化突变写法：去掉 ! ( ) 和空白并转大写。
fn norm_mutation(m: &str) -> String {
    m.chars().filter(|c| !matches!(c, '!' | '(' | ')') && !c.is_whitespace()).collect::<String>().to_uppercase()
}

/// Newick 保留字符需要用单引号包裹（内部单引号翻倍）。
fn newick_label(name: &str) -> String {
    if name.chars().any(|c| c.is_whitespace() || "(),:;'[]".contains(c)) {
        format!("'{}'", name.replace('\'', "''"))
    } else {
        name.to_string()
    }
}

/// 把 `*` `?` `[...]` 通配符翻译成正则（与 Python fnmatch 一致）。
fn glob_to_regex(pattern: &str) -> String {
    let c: Vec<char> = pattern.chars().collect();
    let mut out = String::from("(?s)^");
    let mut i = 0;
    while i < c.len() {
        match c[i] {
            '*' => out.push_str(".*"),
            '?' => out.push('.'),
            '[' => {
                let mut j = i + 1;
                if c.get(j) == Some(&'!') {
                    j += 1;
                }
                if c.get(j) == Some(&']') {
                    j += 1;
                }
                while j < c.len() && c[j] != ']' {
                    j += 1;
                }
                if j >= c.len() {
                    out.push_str("\\[");
                } else {
                    let mut body = &c[i + 1..j];
                    out.push('[');
                    if body.first() == Some(&'!') {
                        out.push('^');
                        body = &body[1..];
                    }
                    for (k, &ch) in body.iter().enumerate() {
                        if matches!(ch, '\\' | '[' | ']' | '&' | '~') || (ch == '^' && k == 0) {
                            out.push('\\');
                        }
                        out.push(ch);
                    }
                    out.push(']');
                    i = j;
                }
            }
            ch => out.push_str(&fancy_regex::escape(&ch.to_string())),
        }
        i += 1;
    }
    out.push('$');
    out
}

impl Tree {
    fn load(bytes: &[u8]) -> Tree {
        // 数据在编译时内嵌，解析失败只可能是构建出错。
        let mut json = String::new();
        GzDecoder::new(bytes).read_to_string(&mut json).expect("embedded data");
        let p: Payload = serde_json::from_str(&json).expect("embedded data");
        Tree {
            key: p.key,
            name: p.name,
            root: p.root,
            metadata: p.metadata,
            nodes: p.nodes,
            aliases: p.aliases,
            children: OnceLock::new(),
            lower: OnceLock::new(),
        }
    }

    /// 单倍群总数。
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// 全部单倍群名（数据中的顺序）。
    pub fn haplogroups(&self) -> impl Iterator<Item = &str> {
        self.nodes.keys().map(String::as_str)
    }

    // -------------------------------------------------------------- 名称解析

    fn resolve(&self, name: &str) -> Option<&str> {
        let raw = name.trim();
        if raw.is_empty() {
            return None;
        }
        if let Some((k, _)) = self.nodes.get_key_value(raw) {
            return Some(k);
        }
        if let Some((k, _)) = self.aliases.get(raw).and_then(|a| self.nodes.get_key_value(a)) {
            return Some(k);
        }
        let lower = self.lower.get_or_init(|| {
            // 仅大小写不同的名称，以先出现者为准
            let mut map = HashMap::new();
            for hg in self.nodes.keys() {
                map.entry(hg.to_lowercase()).or_insert_with(|| hg.clone());
            }
            for (src, dst) in &self.aliases {
                if self.nodes.contains_key(dst) {
                    map.entry(src.to_lowercase()).or_insert_with(|| dst.clone());
                }
            }
            map
        });
        lower.get(&raw.to_lowercase()).map(String::as_str)
    }

    pub fn exists(&self, name: &str) -> bool {
        self.resolve(name).is_some()
    }

    fn suggest(&self, name: &str) -> Vec<String> {
        let raw: Vec<char> = name.trim().to_lowercase().chars().collect();
        if raw.is_empty() {
            return Vec::new();
        }
        let whole: String = raw.iter().collect();
        let mut hits: Vec<&str> = self.haplogroups().filter(|h| h.to_lowercase().contains(&whole)).collect();
        // 逐字符截短，找最长的可识别前缀
        let mut end = raw.len() - 1;
        while hits.is_empty() && end > 0 {
            let prefix: String = raw[..end].iter().collect();
            hits = self.haplogroups().filter(|h| h.to_lowercase().starts_with(&prefix)).collect();
            end -= 1;
        }
        by_length(&mut hits);
        hits.into_iter().take(5).map(str::to_string).collect()
    }

    /// 归一化为树中的规范名。
    pub fn normalize(&self, name: &str) -> Result<&str> {
        self.resolve(name).ok_or_else(|| Error::NotFound {
            name: name.to_string(),
            tree: self.name.clone(),
            suggestions: self.suggest(name),
        })
    }

    /// 单倍群的原始记录。
    pub fn get(&self, hg: &str) -> Result<&Node> {
        Ok(&self.nodes[self.normalize(hg)?])
    }

    // ------------------------------------------------------------ 上游与下游

    /// 直接上游；根节点返回 None。
    pub fn parent(&self, hg: &str) -> Result<Option<&str>> {
        Ok(self.get(hg)?.parent.as_deref())
    }

    /// 从根到该单倍群（含自身）的完整路径。
    pub fn lineage(&self, hg: &str) -> Result<Vec<&str>> {
        let mut chain = vec![self.normalize(hg)?];
        let mut seen: HashSet<&str> = chain.iter().copied().collect();
        while let Some(up) = self.nodes[*chain.last().expect("non-empty")].parent.as_deref() {
            if !seen.insert(up) {
                return Err(Error::Invalid(format!("{} 中检测到环：{up}", self.name)));
            }
            chain.push(up);
        }
        chain.reverse();
        Ok(chain)
    }

    /// 全部上游，由近及远。
    pub fn ancestors(&self, hg: &str) -> Result<Vec<&str>> {
        let mut chain = self.lineage(hg)?;
        chain.pop();
        chain.reverse();
        Ok(chain)
    }

    /// 到根的边数（根为 0）。
    pub fn depth(&self, hg: &str) -> Result<usize> {
        Ok(self.lineage(hg)?.len() - 1)
    }

    fn child_index(&self) -> &HashMap<String, Vec<String>> {
        self.children.get_or_init(|| {
            let mut index: HashMap<String, Vec<String>> = HashMap::new();
            for (hg, node) in &self.nodes {
                if let Some(up) = &node.parent {
                    index.entry(up.clone()).or_default().push(hg.clone());
                }
            }
            index.values_mut().for_each(|kids| kids.sort());
            index
        })
    }

    fn kids(&self, hg: &str) -> impl Iterator<Item = &str> {
        self.child_index().get(hg).into_iter().flatten().map(String::as_str)
    }

    /// 直接下游。
    pub fn children(&self, hg: &str) -> Result<Vec<&str>> {
        Ok(self.kids(self.normalize(hg)?).collect())
    }

    /// 全部下游（广度优先）。`depth` 限制层数。
    pub fn descendants(&self, hg: &str, depth: Option<i64>, include_self: bool) -> Result<Vec<&str>> {
        let start = self.normalize(hg)?;
        let mut out = if include_self { vec![start] } else { Vec::new() };
        let mut frontier = vec![start];
        let mut d = 0;
        while !frontier.is_empty() && depth.is_none_or(|limit| d < limit) {
            let next: Vec<&str> = frontier.iter().flat_map(|n| self.kids(n)).collect();
            out.extend_from_slice(&next);
            frontier = next;
            d += 1;
        }
        Ok(out)
    }

    /// 同一上游下的其他单倍群。
    pub fn siblings(&self, hg: &str) -> Result<Vec<&str>> {
        let node = self.normalize(hg)?;
        Ok(match self.nodes[node].parent.as_deref() {
            Some(up) => self.kids(up).filter(|&c| c != node).collect(),
            None => Vec::new(),
        })
    }

    /// 子树（默认整棵树）中的叶节点。
    pub fn leaves(&self, hg: Option<&str>) -> Result<Vec<&str>> {
        let index = self.child_index();
        Ok(match hg {
            None => {
                let mut all: Vec<&str> = self.haplogroups().filter(|h| !index.contains_key(*h)).collect();
                all.sort_unstable();
                all
            }
            Some(h) => self.descendants(h, None, true)?.into_iter().filter(|h| !index.contains_key(*h)).collect(),
        })
    }

    /// `hg` 是否位于 `of` 之下（同一节点为 false）。
    pub fn is_descendant(&self, hg: &str, of: &str) -> Result<bool> {
        let (node, ancestor) = (self.normalize(hg)?, self.normalize(of)?);
        Ok(node != ancestor && self.lineage(node)?.contains(&ancestor))
    }

    // ------------------------------------------------------------ 多节点关系

    /// 最近共同祖先。
    pub fn mrca(&self, hgs: &[&str]) -> Result<&str> {
        let Some((first, rest)) = hgs.split_first() else {
            return Err(Error::Invalid("mrca() 至少需要一个单倍群".into()));
        };
        let mut common = self.lineage(first)?;
        for name in rest {
            let other = self.lineage(name)?;
            let n = common.iter().zip(&other).take_while(|(a, b)| a == b).count();
            common.truncate(n);
        }
        common.last().copied().ok_or_else(|| Error::Invalid("这些单倍群没有共同祖先".into()))
    }

    /// 经过最近共同祖先的完整路径。
    pub fn path(&self, a: &str, b: &str) -> Result<Vec<&str>> {
        let (up, down) = (self.lineage(a)?, self.lineage(b)?);
        let anc = self.mrca(&[a, b])?;
        let position = |chain: &[&str]| chain.iter().position(|&n| n == anc).expect("common ancestor");
        let mut out: Vec<&str> = up[position(&up)..].iter().rev().copied().collect();
        out.extend_from_slice(&down[position(&down) + 1..]);
        Ok(out)
    }

    /// 两个单倍群之间的边数。
    pub fn distance(&self, a: &str, b: &str) -> Result<usize> {
        Ok(self.path(a, b)?.len() - 1)
    }

    // ------------------------------------------------------ 突变、macro、搜索

    /// 定义突变；`cumulative` 为自根累积。
    pub fn mutations(&self, hg: &str, cumulative: bool) -> Result<Vec<&str>> {
        let nodes = if cumulative { self.lineage(hg)? } else { vec![self.normalize(hg)?] };
        Ok(nodes.into_iter().flat_map(|n| self.nodes[n].mutations.iter().map(String::as_str)).collect())
    }

    /// 某个 macro-haplogroup 包含的单倍群（名称大小写不敏感）。
    pub fn by_macro(&self, name: &str, version: u8) -> Vec<&str> {
        let want = name.trim().to_lowercase();
        let mut hits: Vec<&str> = self
            .nodes
            .iter()
            .filter(|(_, n)| n.macro_group(version).unwrap_or("").to_lowercase() == want)
            .map(|(k, _)| k.as_str())
            .collect();
        hits.sort_unstable();
        hits
    }

    /// 全部 macro-haplogroup 及单倍群数，按数量降序。
    pub fn macro_groups(&self, version: u8) -> Vec<(&str, usize)> {
        let mut counts: HashMap<&str, usize> = HashMap::new();
        for label in self.nodes.values().filter_map(|n| n.macro_group(version)).filter(|l| !l.is_empty()) {
            *counts.entry(label).or_default() += 1;
        }
        let mut out: Vec<_> = counts.into_iter().collect();
        out.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        out
    }

    /// 按名称搜索：含 `*?[]` 时按通配符，否则按子串；`regex` 为正则搜索。均不区分大小写。
    pub fn find(&self, pattern: &str, regex: bool, limit: Option<i64>) -> Result<Vec<&str>> {
        let compile = |p: &str| {
            fancy_regex::Regex::new(p)
                .map_err(|e| Error::Invalid(format!("Invalid pattern / 无效的匹配模式: {e}")))
        };
        let mut hits: Vec<&str> = if regex {
            let rx = compile(&format!("(?i){pattern}"))?;
            self.haplogroups().filter(|h| rx.is_match(h).unwrap_or(false)).collect()
        } else if pattern.contains(['*', '?', '[', ']']) {
            let rx = compile(&glob_to_regex(&pattern.to_lowercase()))?;
            self.haplogroups().filter(|h| rx.is_match(&h.to_lowercase()).unwrap_or(false)).collect()
        } else {
            let low = pattern.to_lowercase();
            self.haplogroups().filter(|h| h.to_lowercase().contains(&low)).collect()
        };
        by_length(&mut hits);
        // 0 表示不限；负数表示去掉末尾若干条
        match limit {
            Some(n) if n > 0 => hits.truncate(n as usize),
            Some(n) if n < 0 => hits.truncate(hits.len().saturating_sub(n.unsigned_abs() as usize)),
            _ => {}
        }
        Ok(hits)
    }

    /// 由指定突变定义的单倍群。`any` 为命中任一即可。
    pub fn find_by_mutation(&self, mutations: &[&str], any: bool) -> Result<Vec<&str>> {
        let wanted: HashSet<String> = mutations.iter().map(|m| norm_mutation(m)).collect();
        if wanted.is_empty() {
            return Err(Error::Invalid("find_by_mutation() 至少需要一个突变".into()));
        }
        let mut hits: Vec<&str> = self
            .nodes
            .iter()
            .filter(|(_, node)| {
                let have: HashSet<String> = node.mutations.iter().map(|m| norm_mutation(m)).collect();
                if any { !wanted.is_disjoint(&have) } else { wanted.is_subset(&have) }
            })
            .map(|(k, _)| k.as_str())
            .collect();
        by_length(&mut hits);
        Ok(hits)
    }

    // ------------------------------------------------------------------ 导出

    /// 子树（默认整棵树）的 Newick 字符串；`lengths` 以突变个数作枝长。
    pub fn newick(&self, hg: Option<&str>, lengths: bool) -> Result<String> {
        let start = match hg {
            Some(h) if !h.is_empty() => self.normalize(h)?,
            _ => &self.root,
        };
        let mut out = String::new();
        self.render(start, start, lengths, &mut out);
        out.push(';');
        Ok(out)
    }

    fn render(&self, node: &str, start: &str, lengths: bool, out: &mut String) {
        let mut kids = self.kids(node).peekable();
        if kids.peek().is_some() {
            out.push('(');
            for (i, kid) in kids.enumerate() {
                if i > 0 {
                    out.push(',');
                }
                self.render(kid, start, lengths, out);
            }
            out.push(')');
        }
        out.push_str(&newick_label(node));
        if lengths && node != start {
            out.push_str(&format!(":{}", self.nodes[node].mutations.len()));
        }
    }
}

/// 把用户给的树名解析为内嵌数据的键，支持唯一简写。
pub fn resolve_tree(name: &str) -> Result<&'static str> {
    let key: String = name
        .trim()
        .to_lowercase()
        .chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '-' | '_' | '.'))
        .collect();
    let keys = DATA.map(|d| d.0);
    if let Some(k) = keys.iter().find(|k| **k == key) {
        return Ok(k);
    }
    let mut hits: Vec<&str> = keys.iter().copied().filter(|k| k.starts_with(&key)).collect();
    if hits.is_empty() {
        hits = keys.iter().copied().filter(|k| k.contains(&key)).collect();
    }
    let name = quote(name);
    match hits[..] {
        [k] => Ok(k),
        [] => Err(Error::Invalid(format!("未知的树 {name}；可用：{}", keys.join(", ")))),
        _ => Err(Error::Invalid(format!("树名 {name} 有歧义，同时匹配 {}", hits.join(", ")))),
    }
}

/// 内嵌的所有树。
pub fn trees() -> [&'static str; 2] {
    DATA.map(|d| d.0)
}

/// 按名称（可简写）取一棵树，结果缓存。
pub fn tree(name: &str) -> Result<&'static Tree> {
    static LOADED: [OnceLock<Tree>; 2] = [OnceLock::new(), OnceLock::new()];
    let key = resolve_tree(name)?;
    let i = DATA.iter().position(|d| d.0 == key).expect("known key");
    Ok(LOADED[i].get_or_init(|| Tree::load(DATA[i].1)))
}
