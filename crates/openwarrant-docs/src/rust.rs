// SPDX-License-Identifier: Apache-2.0
//! Rust source, read with `syn`; nothing is run. A crate is indexed by item
//! path (`krate::module::Item::member`), and `use` is followed. An item's
//! text is cut from the source as its author laid it out, without bodies or
//! private fields.
//!
//! What the source cannot settle (a macro's output, another crate's item) is
//! [`Look::Unsure`], never [`Look::Missing`].

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use syn::spanned::Spanned;
use syn::{Attribute, Fields, ImplItem, Item, TraitItem, UseTree, Visibility};

/// An item as documentation shows it.
#[derive(Debug, Clone)]
pub struct Hit {
    kind: &'static str,
    /// Its text without its body; for a module, its public items as a list.
    pub text: String,
    pub doc: String,
    /// Declared `pub`.
    own: bool,
    /// `pub`, through modules or a re-export that are.
    pub public: bool,
}

impl Hit {
    pub fn is_module(&self) -> bool {
        self.kind == "mod"
    }
}

pub enum Look {
    Hit(Hit),
    Missing,
    Unsure,
}

/// `use` in the module `at`: the name bound (`*` for a glob) and its target.
struct Use {
    at: String,
    bound: String,
    target: String,
    public: bool,
}

/// One crate's items by path.
#[derive(Default)]
struct Krate {
    items: HashMap<String, Hit>,
    /// Items of `impl` blocks, by `Type::name`.
    assoc: HashMap<String, Hit>,
    uses: Vec<Use>,
    /// Names that traits declare: any type may have them.
    traits: HashSet<String>,
    /// Modules that may hold more than the source shows.
    more: HashSet<String>,
}

pub struct Rust {
    root: PathBuf,
    /// Library name to its package's name and root file.
    pub crates: HashMap<String, (String, String)>,
    read: RefCell<HashMap<String, Rc<Krate>>>,
}

/// Re-exports followed before giving up.
const DEPTH: u8 = 6;
/// Methods a type has without this repository writing them.
const COMMON: &str = " clone default eq ne cmp partial_cmp hash fmt to_string to_owned into from \
    try_into try_from borrow as_ref as_mut deref from_str parse drop next serialize deserialize ";

impl Rust {
    /// `files`: every tracked path.
    pub fn new(root: &Path, files: &[String]) -> Rust {
        let mut crates = HashMap::new();
        for m in files {
            let Some(dir) = m.strip_suffix("Cargo.toml") else {
                continue;
            };
            let text = std::fs::read_to_string(root.join(m)).unwrap_or_default();
            let t: toml::Table = text.parse().unwrap_or_default();
            let get = |a: &str, b: &str| Some(t.get(a)?.get(b)?.as_str()?.to_owned());
            let Some(package) = get("package", "name") else {
                continue;
            };
            let name = get("lib", "name").unwrap_or_else(|| package.replace('-', "_"));
            let path = get("lib", "path").unwrap_or_else(|| "src/lib.rs".into());
            let lib = format!("{dir}{path}");
            // `core::…` in prose is the language's, whatever a package is called.
            if files.contains(&lib) && !["std", "core", "alloc"].contains(&name.as_str()) {
                crates.entry(name).or_insert((package, lib));
            }
        }
        Rust {
            root: root.to_path_buf(),
            crates,
            read: RefCell::default(),
        }
    }

    /// The file's items and those of its child modules, under `name`.
    fn krate(&self, name: &str, file: &str) -> Rc<Krate> {
        let key = format!("{name} {file}");
        if let Some(k) = self.read.borrow().get(&key) {
            return k.clone();
        }
        let mut k = Krate::default();
        k.file(&self.root.join(file), name, true);
        let k = Rc::new(k);
        self.read.borrow_mut().insert(key, k.clone());
        k
    }

    /// `krate::module::Item[::member]`.
    pub fn find(&self, path: &str) -> Look {
        self.look(path, DEPTH)
    }

    /// A file's module, or `item` in it.
    pub fn in_file(&self, rel: &str, item: Option<&str>) -> Look {
        let k = self.krate("file", rel);
        match item {
            None => self.in_krate(&k, "file", 0),
            Some(i) => self.in_krate(&k, &format!("file::{i}"), DEPTH),
        }
    }

    fn look(&self, path: &str, depth: u8) -> Look {
        let name = root(path);
        match self.crates.get(name) {
            Some((_, lib)) => self.in_krate(&self.krate(name, lib), path, depth),
            None => Look::Unsure,
        }
    }

    fn in_krate(&self, k: &Krate, path: &str, depth: u8) -> Look {
        if let Some(h) = k.items.get(path) {
            return Look::Hit(h.clone());
        }
        let (parent, name) = path.rsplit_once("::").unwrap_or(("", path));
        let owner = k.items.get(parent).filter(|h| !h.is_module());
        let ty = parent.rsplit("::").next().unwrap_or("");
        if let Some(o) = owner {
            if let Some(h) = k.assoc.get(&format!("{ty}::{name}")) {
                let mut h = h.clone();
                h.public &= o.public;
                return Look::Hit(h);
            }
            if o.kind == "type" || k.traits.contains(name) || COMMON.contains(&format!(" {name} "))
            {
                return Look::Unsure;
            }
        }
        if depth == 0 {
            return Look::Unsure;
        }
        let mut unsure = k.more.iter().any(|m| {
            let rest = path
                .strip_prefix(m.as_str())
                .and_then(|r| r.strip_prefix("::"));
            rest.is_some_and(|r| !k.items.contains_key(&format!("{m}::{}", root(r))))
        });
        for u in &k.uses {
            let Some(rest) = path.strip_prefix(&u.at).and_then(|r| r.strip_prefix("::")) else {
                continue;
            };
            let (first, tail) = rest
                .split_once("::")
                .map_or((rest, None), |(f, t)| (f, Some(t)));
            let tail = match u.bound.as_str() {
                "*" if k.items.contains_key(&format!("{}::{first}", u.at)) => continue,
                "*" => Some(rest),
                b if b == first => tail,
                _ => continue,
            };
            let target = match (u.absolute(k), tail) {
                (t, None) => t,
                (t, Some(tail)) => format!("{t}::{tail}"),
            };
            let look = match target.starts_with("file::") {
                _ if target == path => Look::Missing,
                true => self.in_krate(k, &target, depth - 1),
                false => self.look(&target, depth - 1),
            };
            match look {
                Look::Hit(mut h) => {
                    h.public = h.own && u.public;
                    return Look::Hit(h);
                }
                Look::Unsure => unsure = true,
                Look::Missing => {}
            }
        }
        if unsure { Look::Unsure } else { Look::Missing }
    }
}

fn root(path: &str) -> &str {
    path.split("::").next().unwrap_or(path)
}

fn up(path: &str) -> &str {
    path.rsplit_once("::").map_or(path, |(up, _)| up)
}

impl Use {
    /// The target from its crate's root.
    fn absolute(&self, k: &Krate) -> String {
        let (mut at, mut rest) = (self.at.as_str(), self.target.as_str());
        let local = format!("{at}::{}", rest.split("::").next().unwrap_or(""));
        let mut relative = k.items.contains_key(&local);
        while let Some((first @ ("crate" | "self" | "super"), tail)) = rest.split_once("::") {
            at = match first {
                "crate" => root(at),
                "super" => up(at),
                _ => at,
            };
            (rest, relative) = (tail, true);
        }
        match rest {
            // A glob: `use super::*`.
            "super" => up(at).to_owned(),
            "crate" => root(at).to_owned(),
            "self" => at.to_owned(),
            _ if relative => format!("{at}::{rest}"),
            _ => rest.to_owned(),
        }
    }
}

impl Krate {
    /// A file's module at the path `at`; false when it does not read.
    fn file(&mut self, file: &Path, at: &str, public: bool) -> bool {
        let Ok(src) = std::fs::read_to_string(file) else {
            return false;
        };
        let Ok(parsed) = syn::parse_str::<syn::File>(&src) else {
            return false;
        };
        let stem = file.file_stem().unwrap_or_default();
        let dir = file.parent().unwrap_or(Path::new(""));
        let dir = match ["lib", "main", "mod"].iter().any(|s| stem == *s) {
            true => dir.to_path_buf(),
            false => dir.join(stem),
        };
        self.module(&src, &parsed.items, at, public, &dir);
        true
    }

    fn module(&mut self, src: &str, items: &[Item], at: &str, public: bool, dir: &Path) {
        let mut list = String::new();
        let mut say = |what: &str, doc: &str| {
            let said = summary(doc);
            let sep = if said.is_empty() { "" } else { ": " };
            list.push_str(&format!("- `{what}`{sep}{said}\n"));
        };
        for item in items {
            match item {
                Item::Mod(x) => {
                    let (name, vis, doc) = (x.ident.to_string(), is_pub(&x.vis), doc(&x.attrs));
                    if vis {
                        say(&format!("mod {name}"), &doc);
                    }
                    let (path, dir) = (format!("{at}::{name}"), dir.join(&name));
                    let elsewhere = x.attrs.iter().any(|a| a.path().is_ident("path"));
                    let read = match &x.content {
                        Some((_, items)) => {
                            self.module(src, items, &path, public && vis, &dir);
                            true
                        }
                        None if elsewhere => false,
                        None => {
                            self.file(&dir.with_extension("rs"), &path, public && vis)
                                || self.file(&dir.join("mod.rs"), &path, public && vis)
                        }
                    };
                    match self.items.get_mut(&path).filter(|_| read) {
                        Some(h) => (h.doc, h.own) = (doc, vis),
                        None => _ = self.more.insert(path),
                    }
                }
                Item::Use(u) => {
                    let vis = is_pub(&u.vis);
                    if vis {
                        let r =
                            u.use_token.span().byte_range().start..u.tree.span().byte_range().end;
                        let text: Vec<&str> = src.get(r).unwrap_or("").split_whitespace().collect();
                        say(&text.join(" "), &doc(&u.attrs));
                    }
                    let mut names = Vec::new();
                    flatten(&u.tree, "", &mut names);
                    self.uses
                        .extend(names.into_iter().map(|(bound, target)| Use {
                            at: at.to_owned(),
                            bound,
                            target,
                            public: vis,
                        }));
                }
                Item::Impl(x) => {
                    let syn::Type::Path(ty) = &*x.self_ty else {
                        continue;
                    };
                    let ty = ty
                        .path
                        .segments
                        .last()
                        .map_or(String::new(), |s| s.ident.to_string());
                    for i in &x.items {
                        let (kind, sig, attrs, vis, cut) = match i {
                            ImplItem::Fn(f) => {
                                ("fn", &f.sig.ident, &f.attrs, &f.vis, Some(f.block.span()))
                            }
                            ImplItem::Const(c) => {
                                ("const", &c.ident, &c.attrs, &c.vis, Some(c.expr.span()))
                            }
                            ImplItem::Type(t) => ("type", &t.ident, &t.attrs, &t.vis, None),
                            _ => {
                                self.more.insert(format!("{at}::{ty}"));
                                continue;
                            }
                        };
                        let own = x.trait_.is_some() || is_pub(vis);
                        let h = hit(src, kind, attrs, own, i.span(), cut.map(|c| (c, "")));
                        self.assoc.entry(format!("{ty}::{sig}")).or_insert(h);
                    }
                }
                Item::Macro(x) => {
                    let Some(name) = &x.ident else {
                        self.more.insert(at.to_owned());
                        continue;
                    };
                    // `#[macro_export]` puts a macro at the crate's root.
                    let out = x.attrs.iter().any(|a| a.path().is_ident("macro_export"));
                    let home = if out { root(at) } else { at };
                    let mut h = hit(src, "macro", &x.attrs, out, x.span(), None);
                    h.text = format!("macro_rules! {name}");
                    if out {
                        say(&format!("macro {name}"), &h.doc);
                    }
                    self.items.insert(format!("{home}::{name}"), h);
                }
                _ => {
                    let Some((kind, name, vis, attrs, cuts)) = parts(item) else {
                        continue;
                    };
                    let vis = is_pub(vis);
                    let mut h = hit(src, kind, attrs, vis, item.span(), cuts);
                    if vis {
                        say(&format!("{kind} {name}"), &h.doc);
                    }
                    h.public &= public;
                    let path = format!("{at}::{name}");
                    self.members(src, item, &path, h.public);
                    self.items.insert(path, h);
                }
            }
        }
        let h = Hit {
            kind: "mod",
            text: list,
            doc: String::new(),
            own: public,
            public,
        };
        self.items.insert(at.to_owned(), h);
    }

    /// A type's variants and fields, a trait's items.
    fn members(&mut self, src: &str, item: &Item, path: &str, public: bool) {
        let mut add = |name: &syn::Ident, kind, attrs, own, span, cut: Option<_>| {
            let mut h = hit(src, kind, attrs, own, span, cut.map(|c| (c, "")));
            h.public &= public;
            self.items.insert(format!("{path}::{name}"), h);
        };
        match item {
            Item::Enum(e) => {
                for v in &e.variants {
                    add(&v.ident, "variant", &v.attrs, true, v.span(), None);
                }
            }
            Item::Struct(s) => {
                for f in &s.fields {
                    if let Some(i) = &f.ident {
                        add(i, "field", &f.attrs, is_pub(&f.vis), f.span(), None);
                    }
                }
            }
            Item::Trait(t) => {
                for i in &t.items {
                    let (kind, name, attrs, cut) = match i {
                        TraitItem::Fn(f) => (
                            "fn",
                            &f.sig.ident,
                            &f.attrs,
                            f.default.as_ref().map(|b| b.span()),
                        ),
                        TraitItem::Const(c) => ("const", &c.ident, &c.attrs, None),
                        TraitItem::Type(t) => ("type", &t.ident, &t.attrs, None),
                        _ => continue,
                    };
                    add(name, kind, attrs, true, i.span(), cut);
                    self.traits.insert(name.to_string());
                }
                if !t.supertraits.is_empty() {
                    self.more.insert(path.to_owned());
                }
            }
            _ => {}
        }
    }
}

/// What is left out of an item's text, and what stands in for it.
type Cut = (proc_macro2::Span, &'static str);
type Parts<'a> = (
    &'static str,
    &'a syn::Ident,
    &'a Visibility,
    &'a [Attribute],
    Vec<Cut>,
);

fn parts(item: &Item) -> Option<Parts<'_>> {
    Some(match item {
        Item::Fn(x) => (
            "fn",
            &x.sig.ident,
            &x.vis,
            &x.attrs,
            vec![(x.block.span(), "")],
        ),
        Item::Const(x) => (
            "const",
            &x.ident,
            &x.vis,
            &x.attrs,
            vec![(x.expr.span(), "")],
        ),
        Item::Static(x) => (
            "static",
            &x.ident,
            &x.vis,
            &x.attrs,
            vec![(x.expr.span(), "")],
        ),
        Item::Enum(x) => ("enum", &x.ident, &x.vis, &x.attrs, vec![]),
        Item::Type(x) => ("type", &x.ident, &x.vis, &x.attrs, vec![]),
        Item::Union(x) => ("union", &x.ident, &x.vis, &x.attrs, vec![]),
        Item::Struct(x) => {
            let with = match x.fields {
                Fields::Unnamed(_) => "_",
                _ => "/* private */",
            };
            let private = x.fields.iter().filter(|f| !is_pub(&f.vis));
            let cuts = private.map(|f| (f.span(), with)).collect();
            ("struct", &x.ident, &x.vis, &x.attrs, cuts)
        }
        Item::Trait(x) => {
            let bodies = x.items.iter().filter_map(|i| match i {
                TraitItem::Fn(f) => Some((f.default.as_ref()?.span(), ";")),
                _ => None,
            });
            ("trait", &x.ident, &x.vis, &x.attrs, bodies.collect())
        }
        _ => return None,
    })
}

fn is_pub(v: &Visibility) -> bool {
    matches!(v, Visibility::Public(_))
}

/// An item's documentation, its text cut from `src`.
fn hit(
    src: &str,
    kind: &'static str,
    attrs: &[Attribute],
    own: bool,
    span: proc_macro2::Span,
    cuts: impl IntoIterator<Item = Cut>,
) -> Hit {
    let range = span.byte_range();
    let after = attrs.iter().map(|a| a.span().byte_range().end).max();
    let mut at = after.unwrap_or(0).max(range.start);
    at += src[at..].len() - src[at..].trim_start().len();
    let indent = at - src[..at].rfind('\n').map_or(0, |i| i + 1);
    let mut out = String::new();
    for (span, with) in cuts {
        let r = span.byte_range();
        let kept = src.get(at..r.start).unwrap_or("");
        out.push_str(if with == ";" { kept.trim_end() } else { kept });
        out.push_str(with);
        at = r.end;
    }
    out.push_str(src.get(at..range.end).unwrap_or(""));
    let lines = out.trim().lines().map(|l| {
        let blank = l.len() - l.trim_start().len();
        l[blank.min(indent)..].trim_end()
    });
    // One line stands for every private field.
    let mut lines: Vec<&str> = lines.filter(|l| !l.is_empty()).collect();
    lines.dedup_by(|a, b| a.trim() == "/* private */," && a == b);
    Hit {
        kind,
        text: lines
            .join("\n")
            .trim_end_matches(['=', ' ', ',', ';'])
            .to_owned(),
        doc: doc(attrs),
        own,
        public: own,
    }
}

/// Each name a `use` binds and the path it stands for; `at` ends in `::`.
fn flatten(t: &UseTree, at: &str, out: &mut Vec<(String, String)>) {
    let module = at.trim_end_matches(':').to_owned();
    let last = module.rsplit("::").next().unwrap_or("").to_owned();
    out.push(match t {
        UseTree::Path(p) => return flatten(&p.tree, &format!("{at}{}::", p.ident), out),
        UseTree::Group(g) => return g.items.iter().for_each(|t| flatten(t, at, out)),
        UseTree::Glob(_) => ("*".into(), module),
        UseTree::Name(n) if n.ident == "self" => (last, module),
        UseTree::Rename(r) if r.ident == "self" => (r.rename.to_string(), module),
        UseTree::Name(n) => (n.ident.to_string(), format!("{at}{}", n.ident)),
        UseTree::Rename(r) => (r.rename.to_string(), format!("{at}{}", r.ident)),
    });
}

/// The doc comment, one leading space off each line.
fn doc(attrs: &[Attribute]) -> String {
    let mut out = String::new();
    for a in attrs {
        if let syn::Meta::NameValue(v) = &a.meta
            && v.path.is_ident("doc")
            && let syn::Expr::Lit(l) = &v.value
            && let syn::Lit::Str(s) = &l.lit
        {
            for line in s.value().split('\n') {
                out.push_str(line.strip_prefix(' ').unwrap_or(line).trim_end());
                out.push('\n');
            }
        }
    }
    out.trim().to_owned()
}

/// A doc comment's opening sentence, on one line.
fn summary(doc: &str) -> String {
    let para = doc.split("\n\n").next().unwrap_or("").replace('\n', " ");
    match para.split_once(". ") {
        Some((s, _)) => format!("{s}."),
        None => para,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIB: &str = "\
mod inner;
pub use inner::{Shape, Token as Tok};
pub mod open { pub use super::inner::*; fn hidden() {} }
/// Adds. Twice.
///
/// More.
#[inline]
pub fn add(
    a: u8,
) -> u8 {
    a
}
pub const N: usize = 3;
made!(thing);
";
    const INNER: &str = "\
/// A token.
#[derive(Clone)]
pub struct Token {
    /// Its text.
    pub text: String,
    secret: u8,
    other: u8,
}
impl Token {
    /// Makes one.
    pub fn new() -> Token { todo!() }
    fn quiet(&self) {}
}
pub enum Shape { Round, Square }
pub struct Wrap(u8, pub u8);
pub trait Draw {
    fn draw(&self) {
        todo!()
    }
}
";

    fn repo(name: &str) -> Rust {
        let d = std::env::temp_dir().join(format!("ow-docs-{name}-{}", std::process::id()));
        std::fs::create_dir_all(d.join("src")).unwrap();
        std::fs::write(d.join("Cargo.toml"), "[package]\nname = \"a-b\"\n").unwrap();
        std::fs::write(d.join("src/lib.rs"), LIB).unwrap();
        std::fs::write(d.join("src/inner.rs"), INNER).unwrap();
        let files = ["Cargo.toml", "src/lib.rs", "src/inner.rs"].map(str::to_owned);
        Rust::new(&d, &files)
    }

    fn hit(r: &Rust, p: &str) -> Option<Hit> {
        match r.find(p) {
            Look::Hit(h) => Some(h),
            _ => None,
        }
    }

    #[test]
    fn items_are_found_through_modules_and_re_exports() {
        let r = repo("find");
        for (path, public) in [
            ("a_b::add", true),
            ("a_b::Tok", true),
            ("a_b::Tok::new", true),
            ("a_b::Tok::quiet", false),
            ("a_b::Tok::text", true),
            ("a_b::Shape::Round", true),
            ("a_b::inner::Token", false),
            ("a_b::open::Draw::draw", true),
            ("a_b::open::hidden", false),
            ("a_b::open", true),
        ] {
            assert_eq!(hit(&r, path).map(|h| h.public), Some(public), "{path}");
        }
    }

    #[test]
    fn what_is_gone_is_missing_and_what_a_macro_may_make_is_unsure() {
        let r = repo("gone");
        let look = |p: &str| r.find(p);
        assert!(matches!(look("a_b::inner::Gone"), Look::Missing));
        assert!(matches!(look("a_b::thing"), Look::Unsure));
        assert!(matches!(look("a_b::inner::Wrap::clone"), Look::Unsure));
        assert!(matches!(look("other::x"), Look::Unsure));
    }

    #[test]
    fn text_leaves_out_bodies_and_private_fields() {
        let r = repo("text");
        let text = |p: &str| hit(&r, p).unwrap().text;
        assert_eq!(text("a_b::add"), "pub fn add(\n    a: u8,\n) -> u8");
        assert_eq!(hit(&r, "a_b::add").unwrap().doc, "Adds. Twice.\n\nMore.");
        assert_eq!(text("a_b::N"), "pub const N: usize");
        assert_eq!(
            text("a_b::Tok"),
            "pub struct Token {\n    /// Its text.\n    pub text: String,\n    /* private */,\n}"
        );
        assert_eq!(text("a_b::Tok::new"), "pub fn new() -> Token");
        assert_eq!(text("a_b::inner::Wrap"), "pub struct Wrap(_, pub u8)");
        assert_eq!(
            text("a_b::inner::Draw"),
            "pub trait Draw {\n    fn draw(&self);\n}"
        );
        let Look::Hit(h) = r.in_file("src/lib.rs", None) else {
            panic!()
        };
        assert_eq!(
            h.text,
            "- `use inner::{Shape, Token as Tok}`\n- `mod open`\n- `fn add`: Adds.\n- `const N`\n"
        );
    }
}
