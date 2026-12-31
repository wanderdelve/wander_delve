//! Forms drawn from lists of fields, for editing a record, or a part of one, in place: a field to a
//! key, each a kind of control. Rarer fields fold away under More, by their headings. Leaving a field
//! empty takes its key away, so the record holds only what's been set.
//!
//! Field lists that hold other lists (an effect inside an effect, a status's changes to statuses)
//! give them as functions, so a list is built only when it's drawn.

use std::rc::Rc;

use egui::Id;
use serde_json::{Map, Value, json};

/// What a form edits.
pub type Obj = Map<String, Value>;
/// A list's options: each a value and what it shows as.
pub type Opts = Rc<Vec<(String, String)>>;
/// Fields built when they're drawn.
pub type Fields = Rc<dyn Fn() -> Vec<Field>>;
type Test = Rc<dyn Fn(&Obj) -> bool>;
type ReadAll = Rc<dyn Fn(Option<&Value>) -> Vec<Obj>>;
type WriteAll = Rc<dyn Fn(Vec<Obj>) -> Value>;
type ReadGroup = Rc<dyn Fn(Option<&Value>) -> Obj>;
type WriteGroup = Rc<dyn Fn(Obj) -> Value>;
type Blank = Rc<dyn Fn(&[Obj]) -> Option<Obj>>;
type ReadOne = Rc<dyn Fn(&Value) -> Option<String>>;
type WriteOne = Rc<dyn Fn(&str) -> Value>;
type Then = Rc<dyn Fn(&mut Obj)>;

/// The most a multi lists as checkboxes. A longer one shows what's picked, and a list to add from.
const MULTI_LIMIT: usize = 14;

/// The parts an amount can have besides its base.
const AMOUNT_PARTS: [&str; 12] = [
    "attackPower",
    "spellPower",
    "weapon",
    "mastery",
    "byMastery",
    "maxHealth",
    "shareOfTrigger",
    "shareOf",
    "minimum",
    "maximum",
    "byMissingHealth",
    "perSpent",
];

/// Options whose values are what they show as.
pub fn opts(list: &[&str]) -> Opts {
    Rc::new(list.iter().map(|o| (o.to_string(), o.to_string())).collect())
}

/// Options from values and what they show as.
pub fn named(list: &[(&str, &str)]) -> Opts {
    Rc::new(list.iter().map(|(v, l)| (v.to_string(), l.to_string())).collect())
}

/// Options from owned values and what they show as.
pub fn owned(list: Vec<(String, String)>) -> Opts {
    Rc::new(list)
}

/// A single-choice list.
pub struct Select {
    options: Opts,
    more: Opts,
    none: Option<String>,
    read: Option<ReadOne>,
    write: Option<WriteOne>,
    then: Option<Then>,
    beside: Option<(String, String)>,
}

/// What a select holds, in place of a choice, when the button beside it was pressed.
const ASKED: &str = "$asked";

/// Where in `v` a select's button was pressed, as a JSON pointer. What draws the form puts what
/// was there back.
pub fn asked_at(v: &Value) -> Option<String> {
    let within = |key: String, v: &Value| asked_at(v).map(|at| format!("/{key}{at}"));
    match v {
        Value::Object(o) if o.contains_key(ASKED) => Some(String::new()),
        Value::Object(o) => o
            .iter()
            .find_map(|(k, v)| within(k.replace('~', "~0").replace('/', "~1"), v)),
        Value::Array(a) => a.iter().enumerate().find_map(|(i, v)| within(i.to_string(), v)),
        _ => None,
    }
}

/// A list of entries, each a form of its own.
pub struct List {
    fields: Fields,
    one: String,
    blank: Blank,
    limit: Option<usize>,
    ordered: bool,
    read: ReadAll,
    write: WriteAll,
}

/// A group of fields kept as an object under its key.
pub struct Group {
    fields: Fields,
    collapsed: bool,
    read: ReadGroup,
    write: WriteGroup,
}

/// What a field's control is.
pub enum Kind {
    Text,
    Area,
    Number {
        min: Option<f64>,
        max: Option<f64>,
        whole: bool,
    },
    Check {
        default: bool,
    },
    Color,
    /// One or two colors, the second only once there's a first.
    ColorPair,
    Select(Select),
    Multi(Opts),
    /// A list of words, written with commas.
    Words,
    /// A number, or a word the check stands for.
    NumberOr {
        word: Value,
        after: String,
        min: Option<f64>,
    },
    /// A [least, most], both set or neither.
    Range {
        min: Option<f64>,
    },
    /// An amount as the game data has it: a number, a [min, max], or parts. Its rarer parts fold
    /// away.
    Amount(Option<Fields>),
    Group(Group),
    List(List),
}

/// A field: the key it edits, its control, and how it shows.
pub struct Field {
    pub key: String,
    label: Option<String>,
    hint: Option<String>,
    pub kind: Kind,
    advanced: Option<String>,
    show: Option<Test>,
}

fn field(key: &str, kind: Kind) -> Field {
    Field {
        key: key.to_string(),
        label: None,
        hint: None,
        kind,
        advanced: None,
        show: None,
    }
}

pub fn text(key: &str) -> Field {
    field(key, Kind::Text)
}

pub fn area(key: &str) -> Field {
    field(key, Kind::Area)
}

pub fn number(key: &str) -> Field {
    field(
        key,
        Kind::Number {
            min: None,
            max: None,
            whole: false,
        },
    )
}

/// A whole number.
pub fn whole(key: &str) -> Field {
    field(
        key,
        Kind::Number {
            min: None,
            max: None,
            whole: true,
        },
    )
}

pub fn check(key: &str) -> Field {
    field(key, Kind::Check { default: false })
}

pub fn color(key: &str) -> Field {
    field(key, Kind::Color)
}

pub fn color_pair(key: &str) -> Field {
    field(key, Kind::ColorPair)
}

pub fn select(key: &str, options: Opts) -> Field {
    field(
        key,
        Kind::Select(Select {
            options,
            more: Rc::new(Vec::new()),
            none: None,
            read: None,
            write: None,
            then: None,
            beside: None,
        }),
    )
}

pub fn multi(key: &str, options: Opts) -> Field {
    field(key, Kind::Multi(options))
}

pub fn words(key: &str) -> Field {
    field(key, Kind::Words)
}

/// A number, or `word`, said by a check labelled `after`.
pub fn number_or(key: &str, word: Value, after: &str) -> Field {
    field(
        key,
        Kind::NumberOr {
            word,
            after: after.to_string(),
            min: None,
        },
    )
}

/// A [least, most] range of whole numbers.
pub fn range(key: &str) -> Field {
    field(key, Kind::Range { min: None })
}

/// An amount, with `more` its rarer parts.
pub fn amount(key: &str, more: Option<Fields>) -> Field {
    field(key, Kind::Amount(more))
}

pub fn group(key: &str, fields: impl Fn() -> Vec<Field> + 'static) -> Field {
    field(
        key,
        Kind::Group(Group {
            fields: Rc::new(fields),
            collapsed: false,
            read: Rc::new(|v| v.and_then(Value::as_object).cloned().unwrap_or_default()),
            write: Rc::new(Value::Object),
        }),
    )
}

/// A list of entries called `one`, a new one `blank`, or none where `blank` gives none.
pub fn list(
    key: &str,
    one: &str,
    fields: impl Fn() -> Vec<Field> + 'static,
    blank: impl Fn(&[Obj]) -> Option<Obj> + 'static,
) -> Field {
    field(
        key,
        Kind::List(List {
            fields: Rc::new(fields),
            one: one.to_string(),
            blank: Rc::new(blank),
            limit: None,
            ordered: false,
            read: Rc::new(|v| {
                v.and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .map(|i| i.as_object().cloned().unwrap_or_default())
                    .collect()
            }),
            write: Rc::new(|items| Value::Array(items.into_iter().map(Value::Object).collect())),
        }),
    )
}

/// An object edited a row at a time: each row a key from `options` and a number, `counts`.
pub fn pairs(key: &str, one: &str, row_key: &str, options: Opts, counts: Field) -> Field {
    let (k, v) = (row_key.to_string(), counts.key.clone());
    let row = {
        let (k, options) = (k.clone(), options.clone());
        move || vec![select(&k, options.clone()), copy_number(&counts)]
    };
    let blank = {
        let (k, v, options) = (k.clone(), v.clone(), options.clone());
        move |items: &[Obj]| {
            let taken: Vec<&str> = items.iter().filter_map(|i| i.get(&k)?.as_str()).collect();
            let free = options.iter().find(|(o, _)| !taken.contains(&o.as_str()))?;
            let mut row = Obj::new();
            row.insert(k.clone(), json!(free.0));
            row.insert(v.clone(), json!(1));
            Some(row)
        }
    };
    let read = {
        let (k, v) = (k.clone(), v.clone());
        Rc::new(move |held: Option<&Value>| {
            let held = held.and_then(Value::as_object).cloned().unwrap_or_default();
            held.into_iter()
                .map(|(key, n)| {
                    let mut row = Obj::new();
                    row.insert(k.clone(), json!(key));
                    row.insert(v.clone(), n);
                    row
                })
                .collect()
        })
    };
    let write = Rc::new(move |items: Vec<Obj>| {
        let mut out = Obj::new();
        for item in items {
            if let Some(key) = item.get(&k).and_then(Value::as_str) {
                out.insert(key.to_string(), item.get(&v).cloned().unwrap_or(json!(1)));
            }
        }
        Value::Object(out)
    });
    let mut f = list(key, one, row, blank);
    if let Kind::List(l) = &mut f.kind {
        l.read = read;
        l.write = write;
    }
    f
}

/// A number field like `f`, for a field kept to build rows from.
fn copy_number(f: &Field) -> Field {
    let (min, max, whole) = match f.kind {
        Kind::Number { min, max, whole } => (min, max, whole),
        _ => (None, None, false),
    };
    Field {
        key: f.key.clone(),
        label: f.label.clone(),
        hint: f.hint.clone(),
        kind: Kind::Number { min, max, whole },
        advanced: None,
        show: None,
    }
}

impl Field {
    pub fn label(mut self, label: &str) -> Field {
        self.label = Some(label.to_string());
        self
    }

    pub fn hint(mut self, hint: &str) -> Field {
        self.hint = Some(hint.to_string());
        self
    }

    /// Folds it away under More, under `heading` if there's one.
    pub fn adv(mut self, heading: &str) -> Field {
        self.advanced = Some(heading.to_string());
        self
    }

    /// Shows it only while `show` says so of what's edited.
    pub fn show(mut self, show: impl Fn(&Obj) -> bool + 'static) -> Field {
        self.show = Some(Rc::new(show));
        self
    }

    pub fn min(mut self, at_least: f64) -> Field {
        match &mut self.kind {
            Kind::Number { min, .. } | Kind::NumberOr { min, .. } | Kind::Range { min } => {
                *min = Some(at_least)
            }
            _ => {}
        }
        self
    }

    pub fn max(mut self, at_most: f64) -> Field {
        if let Kind::Number { max, .. } = &mut self.kind {
            *max = Some(at_most);
        }
        self
    }

    /// A check's value when left out.
    pub fn default(mut self, on: bool) -> Field {
        if let Kind::Check { default } = &mut self.kind {
            *default = on;
        }
        self
    }

    /// What a select shows for leaving it out. Without one, it has to have a value.
    pub fn none(mut self, none: &str) -> Field {
        if let Kind::Select(s) = &mut self.kind {
            s.none = Some(none.to_string());
        }
        self
    }

    /// A select's rarer options, set apart after the rest.
    pub fn more(mut self, more: Opts) -> Field {
        if let Kind::Select(s) = &mut self.kind {
            s.more = more;
        }
        self
    }

    /// How a select reads what's kept, and writes what's picked, when the two differ.
    pub fn read_write(
        mut self,
        read: impl Fn(&Value) -> Option<String> + 'static,
        write: impl Fn(&str) -> Value + 'static,
    ) -> Field {
        if let Kind::Select(s) = &mut self.kind {
            s.read = Some(Rc::new(read));
            s.write = Some(Rc::new(write));
        }
        self
    }

    /// What picking an option does to the other fields.
    pub fn then(mut self, then: impl Fn(&mut Obj) + 'static) -> Field {
        if let Kind::Select(s) = &mut self.kind {
            s.then = Some(Rc::new(then));
        }
        self
    }

    /// A button beside a select, for a choice made some other way. Pressing it leaves a mark there,
    /// which `asked_at` finds.
    pub fn beside(mut self, words: &str, hint: &str) -> Field {
        if let Kind::Select(s) = &mut self.kind {
            s.beside = Some((words.to_string(), hint.to_string()));
        }
        self
    }

    /// Folds a group till it's opened.
    pub fn collapsed(mut self) -> Field {
        if let Kind::Group(g) = &mut self.kind {
            g.collapsed = true;
        }
        self
    }

    /// How a group reads what's kept, and writes what's edited, when the two differ.
    pub fn group_read_write(
        mut self,
        read: impl Fn(Option<&Value>) -> Obj + 'static,
        write: impl Fn(Obj) -> Value + 'static,
    ) -> Field {
        if let Kind::Group(g) = &mut self.kind {
            g.read = Rc::new(read);
            g.write = Rc::new(write);
        }
        self
    }

    /// The most entries a list holds.
    pub fn limit(mut self, most: usize) -> Field {
        if let Kind::List(l) = &mut self.kind {
            l.limit = Some(most);
        }
        self
    }

    /// Lets a list's entries move up and down it.
    pub fn ordered(mut self) -> Field {
        if let Kind::List(l) = &mut self.kind {
            l.ordered = true;
        }
        self
    }

    /// How a list reads what's kept as entries, and writes them back, when the two differ.
    pub fn list_read_write(
        mut self,
        read: impl Fn(Option<&Value>) -> Vec<Obj> + 'static,
        write: impl Fn(Vec<Obj>) -> Value + 'static,
    ) -> Field {
        if let Kind::List(l) = &mut self.kind {
            l.read = Rc::new(read);
            l.write = Rc::new(write);
        }
        self
    }

    /// Shows it whatever's edited.
    pub fn always(mut self) -> Field {
        self.show = None;
        self
    }

    /// Lets a select that has to have a value be left out, showing as `none`.
    pub fn or_none(mut self, none: &str) -> Field {
        if let Kind::Select(s) = &mut self.kind
            && s.none.is_none()
        {
            s.none = Some(none.to_string());
        }
        self
    }

    /// What it shows as: its label, or its key in words.
    pub fn shown_as(&self) -> String {
        let words = match &self.label {
            Some(l) => l.clone(),
            None => {
                let mut out = String::new();
                for c in self.key.chars() {
                    if c.is_uppercase() {
                        out.push(' ');
                        out.extend(c.to_lowercase());
                    } else {
                        out.push(c);
                    }
                }
                out
            }
        };
        capital(&words)
    }

    pub fn shows(&self, value: &Obj) -> bool {
        self.show.as_ref().is_none_or(|s| s(value))
    }
}

/// `words` with a capital first letter.
pub fn capital(words: &str) -> String {
    let mut c = words.chars();
    match c.next() {
        Some(first) => first.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

/// Whether a value is the same as leaving it out.
pub fn is_blank(v: &Value) -> bool {
    match v {
        Value::Null => true,
        Value::String(s) => s.is_empty(),
        Value::Array(a) => a.is_empty(),
        Value::Object(o) => o.is_empty(),
        _ => false,
    }
}

/// Sets `key` to `v`, or takes it away where `v` is blank.
pub fn set_key(obj: &mut Obj, key: &str, v: Value) {
    if is_blank(&v) {
        obj.remove(key);
    } else {
        obj.insert(key.to_string(), v);
    }
}

/// A number as the file keeps it: whole ones without a point.
pub fn number_value(x: f64) -> Value {
    if x.fract() == 0.0 && x.abs() < 1e15 {
        json!(x as i64)
    } else {
        json!(x)
    }
}

/// An amount as the form shows it: its parts, with min and max in place of base.
pub fn read_amount(amount: Option<&Value>) -> Obj {
    let mut out = Obj::new();
    match amount {
        Some(Value::Number(n)) => {
            out.insert("min".into(), Value::Number(n.clone()));
            out.insert("max".into(), Value::Number(n.clone()));
        }
        Some(Value::Array(a)) => {
            if let Some(low) = a.first() {
                out.insert("min".into(), low.clone());
            }
            if let Some(high) = a.get(1) {
                out.insert("max".into(), high.clone());
            }
        }
        Some(Value::Object(o)) => {
            if o.contains_key("base") {
                out = read_amount(o.get("base"));
            }
            for part in AMOUNT_PARTS {
                if let Some(v) = o.get(part) {
                    out.insert(part.to_string(), v.clone());
                }
            }
        }
        _ => {}
    }
    out
}

/// That back as the shortest amount that says it: a number, [min, max], or parts.
pub fn write_amount(parts: &Obj) -> Value {
    let (min, max) = (parts.get("min").cloned(), parts.get("max").cloned());
    let low = min.clone().or_else(|| max.clone());
    let high = max.or(min);
    let base = match (low, high) {
        (Some(l), Some(h)) if l == h => Some(l),
        (Some(l), Some(h)) => Some(json!([l, h])),
        _ => None,
    };
    let mut others = Obj::new();
    for part in AMOUNT_PARTS {
        if let Some(v) = parts.get(part).filter(|v| !is_blank(v)) {
            others.insert(part.to_string(), v.clone());
        }
    }
    match base {
        Some(b) if others.is_empty() => b,
        None if others.is_empty() => Value::Null,
        None => Value::Object(others),
        Some(b) => {
            let mut out = Obj::new();
            out.insert("base".into(), b);
            out.extend(others);
            Value::Object(out)
        }
    }
}

/// Draws `fields`, editing `value` in place, those that are advanced folded under More. True when
/// something changed that's to be kept.
pub fn draw(ui: &mut egui::Ui, id: Id, fields: &[Field], value: &mut Obj) -> bool {
    let shown: Vec<&Field> = fields.iter().filter(|f| f.shows(value)).collect();
    let mut changed = false;
    for f in shown.iter().filter(|f| f.advanced.is_none()) {
        changed |= draw_field(ui, id, f, value);
    }
    let mut advanced: Vec<&Field> = shown.into_iter().filter(|f| f.advanced.is_some()).collect();
    if advanced.is_empty() {
        return changed;
    }
    // Under their headings, in the order the headings first come.
    let mut headings: Vec<&str> = Vec::new();
    for f in &advanced {
        let h = f.advanced.as_deref().unwrap_or_default();
        if !headings.contains(&h) {
            headings.push(h);
        }
    }
    let at = |f: &&Field| {
        let h = f.advanced.as_deref().unwrap_or_default();
        headings.iter().position(|x| *x == h)
    };
    advanced.sort_by_key(at);
    let set = advanced
        .iter()
        .filter(|f| value.get(&f.key).is_some_and(|v| !is_blank(v)))
        .count();
    let title = match set {
        0 => "More".to_string(),
        n => format!("More ({n} set)"),
    };
    egui::CollapsingHeader::new(title)
        .id_salt(id.with("more"))
        .default_open(set > 0)
        .show(ui, |ui| {
            let mut heading = "";
            for f in &advanced {
                let h = f.advanced.as_deref().unwrap_or_default();
                if h != heading {
                    heading = h;
                    if !h.is_empty() {
                        ui.strong(capital(h));
                    }
                }
                changed |= draw_field(ui, id, f, value);
            }
        });
    changed
}

/// A text box showing `now` till it's typed in, giving what's typed once it's left changed.
fn typed(
    ui: &mut egui::Ui,
    id: Id,
    label: egui::Id,
    now: &str,
    multiline: bool,
    hint: &str,
) -> Option<String> {
    let mut text = ui
        .data(|d| d.get_temp::<String>(id))
        .unwrap_or_else(|| now.to_string());
    let edit = if multiline {
        egui::TextEdit::multiline(&mut text)
            .desired_rows(2)
            .desired_width(320.0)
    } else {
        egui::TextEdit::singleline(&mut text).desired_width(160.0)
    };
    let r = ui.add(edit.id(id).hint_text(hint)).labelled_by(label);
    if r.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, text));
        return None;
    }
    ui.data_mut(|d| d.remove::<String>(id));
    (r.lost_focus() && text != now).then_some(text)
}

/// A number box: what's typed, read, or None where it's left as it was or doesn't read. Blank is
/// Some(None).
fn typed_number(
    ui: &mut egui::Ui,
    id: Id,
    label: egui::Id,
    now: Option<&Value>,
    hint: &str,
) -> Option<Option<f64>> {
    let shown = now.map(|v| match v {
        Value::String(s) => s.clone(),
        v => v.to_string(),
    });
    let t = typed(ui, id, label, shown.as_deref().unwrap_or_default(), false, hint)?;
    let t = t.trim();
    if t.is_empty() {
        return Some(None);
    }
    number_in(t).map(Some)
}

/// The number typed in `text`, or None where it isn't one a record can keep.
pub fn number_in(text: &str) -> Option<f64> {
    text.trim().parse::<f64>().ok().filter(|n| n.is_finite())
}

/// The words a value shows as in a select.
fn as_word(v: &Value) -> Option<String> {
    match v {
        Value::Null => None,
        Value::String(s) => Some(s.clone()),
        v => Some(v.to_string()),
    }
}

/// `#rrggbb` as its colour.
fn rgb_of(v: Option<&Value>) -> Option<[u8; 3]> {
    let s = v?.as_str()?.strip_prefix('#')?;
    if s.len() != 6 {
        return None;
    }
    let at = |n: usize| u8::from_str_radix(&s[n..n + 2], 16).ok();
    Some([at(0)?, at(2)?, at(4)?])
}

fn hex(rgb: [u8; 3]) -> Value {
    json!(crate::look::hex_of(egui::Color32::from_rgb(
        rgb[0], rgb[1], rgb[2]
    )))
}

/// A field's control. True when it changed what's kept.
fn draw_field(ui: &mut egui::Ui, id: Id, f: &Field, value: &mut Obj) -> bool {
    let id = id.with((&f.key, &f.advanced));
    let name = f.shown_as();
    let hint = f.hint.as_deref().unwrap_or_default();
    match &f.kind {
        Kind::Group(g) => return draw_group(ui, id, f, g, &name, value),
        Kind::List(l) => return draw_list(ui, id, f, l, &name, value),
        Kind::Check { default } => {
            let mut on = value.get(&f.key).and_then(Value::as_bool).unwrap_or(*default);
            let r = ui.checkbox(&mut on, &name);
            let r = if hint.is_empty() { r } else { r.on_hover_text(hint) };
            if r.changed() {
                set_key(
                    value,
                    &f.key,
                    if on == *default { Value::Null } else { json!(on) },
                );
                return true;
            }
            return false;
        }
        Kind::Amount(more) => return draw_amount(ui, id, f, more, &name, value),
        _ => {}
    }
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        let label = ui.label(&name);
        if !hint.is_empty() {
            label.clone().on_hover_text(hint);
        }
        let now = value.get(&f.key).cloned();
        match &f.kind {
            Kind::Text | Kind::Area => {
                let shown = now.as_ref().and_then(as_word).unwrap_or_default();
                if let Some(t) = typed(ui, id, label.id, &shown, matches!(f.kind, Kind::Area), "") {
                    set_key(value, &f.key, json!(t.trim()));
                    changed = true;
                }
            }
            Kind::Number { min, max, whole } => {
                if let Some(n) = typed_number(ui, id, label.id, now.as_ref(), "") {
                    let n = n.map(|mut x| {
                        if let Some(m) = min {
                            x = x.max(*m);
                        }
                        if let Some(m) = max {
                            x = x.min(*m);
                        }
                        if *whole {
                            x = x.round();
                        }
                        number_value(x)
                    });
                    set_key(value, &f.key, n.unwrap_or(Value::Null));
                    changed = true;
                }
            }
            Kind::Words => {
                let shown = now
                    .as_ref()
                    .and_then(Value::as_array)
                    .map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", "))
                    .unwrap_or_default();
                if let Some(t) = typed(ui, id, label.id, &shown, false, "with commas") {
                    let list: Vec<&str> = t.split(',').map(str::trim).filter(|w| !w.is_empty()).collect();
                    set_key(value, &f.key, json!(list));
                    changed = true;
                }
            }
            Kind::NumberOr { word, after, min } => {
                let mut is_word = now.as_ref() == Some(word);
                let number = if is_word { None } else { now.as_ref() };
                ui.add_enabled_ui(!is_word, |ui| {
                    if let Some(n) = typed_number(ui, id, label.id, number, "") {
                        let n = n.map(|x| number_value(min.map_or(x, |m| x.max(m))));
                        set_key(value, &f.key, n.unwrap_or(Value::Null));
                        changed = true;
                    }
                });
                if ui.checkbox(&mut is_word, after).changed() {
                    set_key(value, &f.key, if is_word { word.clone() } else { Value::Null });
                    changed = true;
                }
            }
            Kind::Color => {
                let mut rgb = rgb_of(now.as_ref()).unwrap_or([128, 128, 128]);
                if ui
                    .color_edit_button_srgb(&mut rgb)
                    .labelled_by(label.id)
                    .changed()
                {
                    set_key(value, &f.key, hex(rgb));
                    changed = true;
                }
                if now.is_some() && ui.small_button("×").on_hover_text("leave it out").clicked() {
                    value.remove(&f.key);
                    changed = true;
                }
            }
            Kind::ColorPair => {
                let colors: Vec<Value> = now
                    .as_ref()
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                for k in 0..2 {
                    let mut rgb = rgb_of(colors.get(k).or(colors.first())).unwrap_or([128, 128, 128]);
                    let r = ui.add_enabled_ui(k <= colors.len(), |ui| ui.color_edit_button_srgb(&mut rgb));
                    if r.inner.labelled_by(label.id).changed() {
                        let mut next = colors.clone();
                        if k < next.len() {
                            next[k] = hex(rgb);
                        } else {
                            next.push(hex(rgb));
                        }
                        set_key(value, &f.key, Value::Array(next));
                        changed = true;
                    }
                    let tip = if k == 0 {
                        "leave them out"
                    } else {
                        "just the first"
                    };
                    if colors.get(k).is_some() && ui.small_button("×").on_hover_text(tip).clicked() {
                        set_key(value, &f.key, Value::Array(colors[..k].to_vec()));
                        changed = true;
                    }
                }
            }
            Kind::Range { min } => {
                let held = now
                    .as_ref()
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                let mut ends = [held.first().cloned(), held.get(1).cloned()];
                for (n, words) in ["least", "most"].into_iter().enumerate() {
                    let shown = ui.label(crate::theme::muted(words));
                    if let Some(x) = typed_number(ui, id.with(words), shown.id, ends[n].as_ref(), "") {
                        ends[n] = x.map(|x| number_value(min.map_or(x, |m| x.max(m)).round()));
                        let [a, b] = ends.clone();
                        let v = match (a.clone().or(b.clone()), b.or(a)) {
                            (Some(a), Some(b)) => json!([a, b]),
                            _ => Value::Null,
                        };
                        set_key(value, &f.key, v);
                        changed = true;
                    }
                }
            }
            Kind::Select(s) => {
                changed = draw_select(ui, id, label.id, f, s, value);
            }
            Kind::Multi(options) => {
                changed = draw_multi(ui, id, label.id, &name, f, options, value);
            }
            Kind::Group(_) | Kind::List(_) | Kind::Check { .. } | Kind::Amount(_) => {}
        }
    });
    changed
}

fn draw_select(ui: &mut egui::Ui, id: Id, label: egui::Id, f: &Field, s: &Select, value: &mut Obj) -> bool {
    let held = value.get(&f.key).cloned().unwrap_or(Value::Null);
    let shown = match &s.read {
        Some(read) => read(&held),
        None => as_word(&held),
    };
    let all = s.options.iter().chain(s.more.iter());
    let text = match &shown {
        Some(v) => match all.clone().find(|(o, _)| o == v) {
            Some((_, l)) => l.clone(),
            None => format!("{v} (missing)"),
        },
        None => s.none.clone().unwrap_or_else(|| "pick one".to_string()),
    };
    let mut picked: Option<Option<String>> = None;
    egui::ComboBox::from_id_salt(id)
        .selected_text(text)
        .show_ui(ui, |ui| {
            if let Some(none) = &s.none
                && ui.selectable_label(shown.is_none(), none).clicked()
            {
                picked = Some(None);
            }
            for (o, l) in s.options.iter() {
                if ui.selectable_label(shown.as_deref() == Some(o), l).clicked() {
                    picked = Some(Some(o.clone()));
                }
            }
            if !s.more.is_empty() {
                ui.separator();
                for (o, l) in s.more.iter() {
                    if ui.selectable_label(shown.as_deref() == Some(o), l).clicked() {
                        picked = Some(Some(o.clone()));
                    }
                }
            }
        })
        .response
        .labelled_by(label);
    if let Some((words, hint)) = &s.beside
        && ui.small_button(words).on_hover_text(hint).clicked()
    {
        value.insert(f.key.clone(), json!({ ASKED: true }));
        return true;
    }
    let Some(picked) = picked else {
        return false;
    };
    if picked == shown {
        return false;
    }
    let v = match picked {
        None => Value::Null,
        Some(o) => match &s.write {
            Some(write) => write(&o),
            None => json!(o),
        },
    };
    set_key(value, &f.key, v);
    if let Some(then) = &s.then {
        then(value);
    }
    true
}

fn draw_multi(
    ui: &mut egui::Ui,
    id: Id,
    label: egui::Id,
    name: &str,
    f: &Field,
    options: &Opts,
    value: &mut Obj,
) -> bool {
    let held: Vec<String> = value
        .get(&f.key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(String::from))
        .collect();
    let mut picked = held.clone();
    // One it holds that isn't among the options, as something since taken away, can still go.
    for gone in held.iter().filter(|h| !options.iter().any(|(o, _)| o == *h)) {
        if ui
            .small_button(format!("{gone} (missing) ×"))
            .on_hover_text(format!("take off {gone}"))
            .clicked()
        {
            picked.retain(|p| p != gone);
        }
    }
    if options.len() <= MULTI_LIMIT {
        for (o, l) in options.iter() {
            let mut on = picked.contains(o);
            if ui.checkbox(&mut on, l).changed() {
                if on {
                    picked.push(o.clone());
                } else {
                    picked.retain(|p| p != o);
                }
            }
        }
    } else {
        for (o, l) in options.iter().filter(|(o, _)| held.contains(o)) {
            if ui
                .small_button(format!("{l} ×"))
                .on_hover_text(format!("take off {l}"))
                .clicked()
            {
                picked.retain(|p| p != o);
            }
        }
        egui::ComboBox::from_id_salt(id.with("add"))
            .selected_text("add one")
            .show_ui(ui, |ui| {
                for (o, l) in options.iter().filter(|(o, _)| !held.contains(o)) {
                    if ui.selectable_label(false, l).clicked() {
                        picked.push(o.clone());
                    }
                }
            })
            .response
            .labelled_by(label)
            .on_hover_text(format!("add to {name}"));
    }
    if picked == held {
        return false;
    }
    // In the options' order, any it doesn't know kept after them.
    let mut kept: Vec<String> = options
        .iter()
        .filter(|(o, _)| picked.contains(o))
        .map(|(o, _)| o.clone())
        .collect();
    kept.extend(
        picked
            .into_iter()
            .filter(|p| !options.iter().any(|(o, _)| o == p)),
    );
    set_key(value, &f.key, json!(kept));
    true
}

fn draw_amount(
    ui: &mut egui::Ui,
    id: Id,
    f: &Field,
    more: &Option<Fields>,
    name: &str,
    value: &mut Obj,
) -> bool {
    let mut parts = read_amount(value.get(&f.key));
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        let label = ui.label(name);
        if let Some(h) = &f.hint {
            label.on_hover_text(h);
        }
        for (part, words) in [
            ("min", "min"),
            ("max", "max"),
            ("attackPower", "× attack power"),
            ("spellPower", "× spell power"),
        ] {
            let shown = ui.label(crate::theme::muted(words));
            if let Some(n) = typed_number(ui, id.with(part), shown.id, parts.get(part), "") {
                set_key(&mut parts, part, n.map(number_value).unwrap_or(Value::Null));
                changed = true;
            }
        }
    });
    if let Some(more) = more {
        let fields = more();
        ui.indent(id.with("more amount"), |ui| {
            changed |= draw(ui, id.with("amount"), &fields, &mut parts);
        });
    }
    if changed {
        set_key(value, &f.key, write_amount(&parts));
    }
    changed
}

fn draw_group(ui: &mut egui::Ui, id: Id, f: &Field, g: &Group, name: &str, value: &mut Obj) -> bool {
    let mut inner = (g.read)(value.get(&f.key));
    let fields = (g.fields)();
    let mut changed = false;
    if g.collapsed {
        let set = !inner.is_empty();
        egui::CollapsingHeader::new(name)
            .id_salt(id)
            .default_open(set)
            .show(ui, |ui| changed = draw(ui, id, &fields, &mut inner));
    } else {
        ui.group(|ui| {
            let label = ui.strong(name);
            if let Some(h) = &f.hint {
                label.on_hover_text(h);
            }
            changed = draw(ui, id, &fields, &mut inner);
        });
    }
    if changed {
        set_key(value, &f.key, (g.write)(inner));
    }
    changed
}

fn draw_list(ui: &mut egui::Ui, id: Id, f: &Field, l: &List, name: &str, value: &mut Obj) -> bool {
    let mut items = (l.read)(value.get(&f.key));
    let fields = (l.fields)();
    let mut changed = false;
    ui.group(|ui| {
        let label = ui.strong(name);
        if let Some(h) = &f.hint {
            label.on_hover_text(h);
        }
        let mut gone = None;
        let mut swap = None;
        let count = items.len();
        for (n, item) in items.iter_mut().enumerate() {
            ui.indent(id.with(n), |ui| {
                ui.horizontal(|ui| {
                    if ui.small_button(format!("Remove {}", l.one)).clicked() {
                        gone = Some(n);
                    }
                    if l.ordered {
                        if ui
                            .add_enabled(n > 0, egui::Button::new(format!("Move {} up", l.one)).small())
                            .clicked()
                        {
                            swap = Some(n - 1);
                        }
                        if ui
                            .add_enabled(
                                n + 1 < count,
                                egui::Button::new(format!("Move {} down", l.one)).small(),
                            )
                            .clicked()
                        {
                            swap = Some(n);
                        }
                    }
                });
                changed |= draw(ui, id.with(n), &fields, item);
            });
            ui.separator();
        }
        if let Some(n) = gone {
            items.remove(n);
            changed = true;
        }
        if let Some(n) = swap {
            items.swap(n, n + 1);
            changed = true;
        }
        let room = l.limit.is_none_or(|most| items.len() < most);
        if ui
            .add_enabled(room, egui::Button::new(format!("Add {}", l.one)))
            .clicked()
            && let Some(item) = (l.blank)(&items)
        {
            items.push(item);
            changed = true;
        }
    });
    if changed {
        set_key(value, &f.key, (l.write)(items));
    }
    changed
}
