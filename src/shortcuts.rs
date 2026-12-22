//! An app's keys, which its user can change: the table of actions, the changes saved in a
//! file, and the bindings made from both. [`crate::ShortcutsPage`] edits them.

use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::input::OS;
use anyhow::{Context as _, Result, bail};
use gpui_kit::{
    Action, App, BorrowAppContext as _, Global, KeyBinding, KeyBindingContextPredicate,
    KeyBindingMetaIndex, KeyContext, Keystroke, SharedString,
};

/// An action whose keys can be changed.
pub struct Shortcut {
    /// Its name in the file, which never changes.
    pub id: &'static str,
    /// The heading it is listed under.
    pub group: SharedString,
    pub label: SharedString,
    /// Its keys out of the box, as GPUI writes them ("ctrl-l", or "g i" for two steps).
    /// The first is the one tooltips show.
    pub defaults: &'static [&'static str],
    /// The key contexts it runs in; none: anywhere in the app.
    pub contexts: &'static [&'static str],
    pub action: fn() -> Box<dyn Action>,
}

/// A key that stays as it is, listed so nobody looks for it and refused for anything else.
#[derive(Clone)]
pub struct FixedKey {
    /// One key, or several that belong together (the arrows).
    pub keys: &'static [&'static str],
    pub group: SharedString,
    pub label: SharedString,
}

/// Keys changed from their defaults, by action. An empty list: no key at all.
pub type Changes = BTreeMap<String, Vec<String>>;

type Save = Rc<dyn Fn(&Changes, &mut App) -> Result<()>>;

/// The app's table of keys. Build it once at start and [`install`](Self::install) it.
pub struct Shortcuts {
    table: Vec<Shortcut>,
    fixed: Vec<FixedKey>,
    inputs: &'static [&'static str],
    refuse: fn(&str) -> Option<SharedString>,
    last: Vec<KeyBinding>,
    save: Save,
    changes: Changes,
}

impl Global for Shortcuts {}

/// Marks the bindings made here, so a change replaces them and no others.
const OURS: KeyBindingMetaIndex = KeyBindingMetaIndex(0x5c);

/// What stands in the way of giving a key to an action.
#[derive(Clone, Debug, PartialEq)]
pub enum Taken {
    Free,
    /// It cannot be given: why.
    Refused(SharedString),
    /// Other actions have it and would lose it: their ids.
    Used(Vec<&'static str>),
}

impl Shortcuts {
    pub fn new(table: Vec<Shortcut>) -> Self {
        Self {
            table,
            fixed: Vec::new(),
            inputs: &["Input", "TextInput"],
            refuse: |_| None,
            last: Vec::new(),
            save: Rc::new(|_, _| Ok(())),
            changes: Changes::new(),
        }
    }

    pub fn fixed(mut self, fixed: Vec<FixedKey>) -> Self {
        self.fixed = fixed;
        self
    }

    /// The key contexts of the app's text fields, when they are not gpui-kit's or this
    /// crate's. A chosen key that types something does not run there, and a field's own
    /// editing keys cannot be chosen.
    pub fn inputs(mut self, contexts: &'static [&'static str]) -> Self {
        self.inputs = contexts;
        self
    }

    /// Why the app cannot use a key ("ctrl-l", or the first step of two), or `None`. For an
    /// app where plain letters or arrows do something of their own.
    pub fn refuse(mut self, refuse: fn(&str) -> Option<SharedString>) -> Self {
        self.refuse = refuse;
        self
    }

    /// Bindings that must stay behind the table's, where they win at the same depth.
    pub fn last(mut self, bindings: Vec<KeyBinding>) -> Self {
        self.last = bindings.into_iter().map(|b| b.with_meta(OURS)).collect();
        self
    }

    /// Binds the table's keys with the changes saved in the JSON file `path`. Bind the
    /// toolkit's and the text fields' keys first. The error is for the user: it names what
    /// in the file cannot be used. The rest is in effect, and a file that is not JSON at
    /// all is never written over.
    pub fn install(self, path: impl Into<PathBuf>, cx: &mut App) -> Result<()> {
        let path = path.into();
        match read(&path) {
            Ok(changes) => self.install_with(changes, move |next, _| write(&path, next), cx),
            Err(error) => {
                let why = format!("Correct or remove the shortcuts file first. {error:#}");
                self.install_with(Changes::new(), move |_, _| bail!("{why}"), cx)?;
                Err(error)
            }
        }
    }

    /// `install` for an app that keeps the changes with its other settings: `save` stores
    /// them, and a change it cannot store is not made. Same error as `install`.
    pub fn install_with(
        mut self,
        changes: Changes,
        save: impl Fn(&Changes, &mut App) -> Result<()> + 'static,
        cx: &mut App,
    ) -> Result<()> {
        self.save = Rc::new(save);
        let problems = self.take_changes(changes, cx)?;
        self.bind(cx)?;
        cx.set_global(self);
        complain(&problems)
    }

    /// Puts saved changes in effect, leaving out what cannot be: returns that, in words.
    fn take_changes(&mut self, saved: Changes, cx: &App) -> Result<Vec<String>> {
        self.changes = Changes::new();
        let mut problems = Vec::new();
        let mut done: Vec<String> = Vec::new();
        for (id, keys) in saved {
            if self.find(&id).is_err() {
                problems.push(format!("there is no action {id}"));
                continue;
            }
            let none_wanted = keys.is_empty();
            let mut usable = Vec::new();
            for key in keys {
                match self.usable(&id, &key, &done, cx)? {
                    Ok(key) => usable.push(key),
                    Err(problem) => problems.push(problem),
                }
            }
            // An empty list means no key at all; one with nothing usable in it, the defaults.
            if none_wanted || !usable.is_empty() {
                self.changes = self.giving(&id, usable)?;
                done.push(id);
            }
        }
        Ok(problems)
    }

    /// `key` in one spelling when a saved change may give it to `id`, or why not. The
    /// actions in `done` keep the keys they were given before.
    fn usable(
        &self,
        id: &str,
        key: &str,
        done: &[String],
        cx: &App,
    ) -> Result<Result<String, String>> {
        let Some(normal) = normalize(key) else {
            return Ok(Err(format!("{key} is not a key ({id})")));
        };
        Ok(match self.taken(id, &normal, cx)? {
            Taken::Refused(why) => Err(format!("{why} ({id})")),
            Taken::Used(others) => match others.iter().find(|o| done.iter().any(|d| d == *o)) {
                Some(other) => Err(format!("{key} is set for both {other} and {id}")),
                None => Ok(normal),
            },
            Taken::Free => Ok(normal),
        })
    }

    fn find(&self, id: &str) -> Result<&Shortcut> {
        self.table
            .iter()
            .find(|shortcut| shortcut.id == id)
            .with_context(|| format!("Unknown shortcut: {id}"))
    }

    pub(crate) fn table(&self) -> &[Shortcut] {
        &self.table
    }

    pub(crate) fn fixed_keys(&self) -> &[FixedKey] {
        &self.fixed
    }

    pub(crate) fn keys_of(&self, shortcut: &Shortcut) -> Vec<String> {
        self.changes
            .get(shortcut.id)
            .cloned()
            .unwrap_or_else(|| defaults(shortcut))
    }

    pub(crate) fn is_changed(&self, id: &str) -> bool {
        self.changes.contains_key(id)
    }

    pub(crate) fn any_changed(&self) -> bool {
        !self.changes.is_empty()
    }

    pub(crate) fn label_of(&self, id: &str) -> SharedString {
        self.find(id)
            .map(|shortcut| shortcut.label.clone())
            .unwrap_or_default()
    }

    /// The other actions that have one of `keys` where `id` runs.
    pub(crate) fn others_with(&self, id: &str, keys: &[String]) -> Result<Vec<&'static str>> {
        let own = self.find(id)?;
        Ok(self
            .table
            .iter()
            .filter(|other| other.id != id && meet(own, other))
            .filter(|other| {
                let theirs = self.keys_of(other);
                theirs.iter().any(|a| keys.iter().any(|b| clash(a, b)))
            })
            .map(|other| other.id)
            .collect())
    }

    pub(crate) fn others_with_defaults_of(&self, id: &str) -> Result<Vec<&'static str>> {
        self.others_with(id, &defaults(self.find(id)?))
    }

    /// What stands in the way of giving `key` (normalized) to `id`.
    pub(crate) fn taken(&self, id: &str, key: &str, cx: &App) -> Result<Taken> {
        if let Some(why) = self.refused(key) {
            return Ok(Taken::Refused(why));
        }
        // The app's own keys work beside text fields already, whichever action has them.
        let own = self
            .table
            .iter()
            .any(|s| defaults(s).iter().any(|own| own == key));
        if !own && !types_something(key) && self.edits_text(key, cx)? {
            let why = format!("{} is used for editing text.", glyph(key));
            return Ok(Taken::Refused(why.into()));
        }
        let others = self.others_with(id, &[key.to_owned()])?;
        Ok(if others.is_empty() {
            Taken::Free
        } else {
            Taken::Used(others)
        })
    }

    /// Why nothing may have `key`, or keys that start with it when it is a first step.
    pub(crate) fn refused(&self, key: &str) -> Option<SharedString> {
        let first = key.split(' ').next().unwrap_or_default();
        let fixed = |fixed: &&FixedKey| {
            let mut keys = fixed.keys.iter().filter_map(|key| normalize(key));
            keys.any(|fixed| clash(&fixed, key))
        };
        (self.refuse)(first).or_else(|| {
            let fixed = self.fixed.iter().find(fixed)?;
            Some(format!("{} is always {}.", glyph(key), fixed.label).into())
        })
    }

    fn edits_text(&self, key: &str, cx: &App) -> Result<bool> {
        let first = key.split(' ').next().unwrap_or_default();
        let typed = [parse(first)?];
        for input in self.inputs {
            let context = [KeyContext::parse(input)?];
            let keymap = cx.key_bindings();
            let keymap = keymap.borrow();
            let (matches, pending) = keymap.bindings_for_input(&typed, &context);
            if pending || matches.iter().any(|binding| binding.meta() != Some(OURS)) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// The changes with `keys` given to `id` and taken from every other action.
    fn giving(&self, id: &str, keys: Vec<String>) -> Result<Changes> {
        let mut next = self.changes.clone();
        for other in self.others_with(id, &keys)? {
            let mut kept = self.keys_of(self.find(other)?);
            kept.retain(|a| !keys.iter().any(|b| clash(a, b)));
            next.insert(other.to_owned(), kept);
        }
        next.insert(id.to_owned(), keys);
        next.retain(|id, keys| self.find(id).is_ok_and(|own| defaults(own) != *keys));
        Ok(next)
    }

    /// Replaces the bindings made here, leaving the toolkit's and the app's others.
    fn bind(&self, cx: &mut App) -> Result<()> {
        let mut bindings: Vec<KeyBinding> = {
            let keymap = cx.key_bindings();
            let keymap = keymap.borrow();
            keymap
                .bindings()
                .filter(|binding| binding.meta() != Some(OURS))
                .cloned()
                .collect()
        };
        for shortcut in &self.table {
            for key in self.keys_of(shortcut) {
                bindings.extend(self.bindings_of(shortcut, &key, cx)?);
            }
        }
        bindings.extend(self.last.iter().cloned());
        cx.clear_key_bindings();
        cx.bind_keys(bindings);
        Ok(())
    }

    fn bindings_of(&self, shortcut: &Shortcut, key: &str, cx: &App) -> Result<Vec<KeyBinding>> {
        // The app knows where its own keys may run; a chosen letter must still type itself.
        let outside_inputs = types_something(key) && !defaults(shortcut).iter().any(|k| k == key);
        let contexts: Vec<Option<&str>> = if shortcut.contexts.is_empty() {
            vec![None]
        } else {
            shortcut.contexts.iter().copied().map(Some).collect()
        };
        contexts
            .into_iter()
            .map(|context| {
                let mut parts: Vec<String> =
                    context.map(|c| format!("({c})")).into_iter().collect();
                if outside_inputs {
                    parts.extend(self.inputs.iter().map(|input| format!("!{input}")));
                }
                let predicate = (!parts.is_empty())
                    .then(|| KeyBindingContextPredicate::parse(&parts.join(" && ")))
                    .transpose()?;
                let action = (shortcut.action)();
                let binding =
                    KeyBinding::load(key, action, predicate.map(Into::into), false, None, cx)?;
                Ok(binding.with_meta(OURS))
            })
            .collect()
    }
}

/// The key to show for an action in a tooltip or menu, or nothing.
pub fn hint(id: &str, cx: &App) -> SharedString {
    let shortcuts = cx.global::<Shortcuts>();
    shortcuts
        .find(id)
        .ok()
        .and_then(|shortcut| shortcuts.keys_of(shortcut).first().map(|key| glyph(key)))
        .unwrap_or_default()
        .into()
}

/// Gives `id` the one key `key`, taken from any other action that has it.
pub fn rebind(id: &str, key: &str, cx: &mut App) -> Result<()> {
    let key = normalize(key).with_context(|| format!("Not a key: {key}"))?;
    let shortcuts = cx.global::<Shortcuts>();
    if let Taken::Refused(why) = shortcuts.taken(id, &key, cx)? {
        bail!("{why}");
    }
    let next = shortcuts.giving(id, vec![key])?;
    apply(next, cx)
}

/// Gives `id` its own keys again, taken from any other action that has one.
pub fn reset(id: &str, cx: &mut App) -> Result<()> {
    let shortcuts = cx.global::<Shortcuts>();
    let next = shortcuts.giving(id, defaults(shortcuts.find(id)?))?;
    apply(next, cx)
}

pub fn reset_all(cx: &mut App) -> Result<()> {
    apply(Changes::new(), cx)
}

/// Puts changes made outside the app in effect (its settings file was edited), without
/// saving them. Same error as [`Shortcuts::install`].
pub fn replace(changes: Changes, cx: &mut App) -> Result<()> {
    let problems = cx.update_global::<Shortcuts, _>(|shortcuts, cx| {
        let problems = shortcuts.take_changes(changes, cx)?;
        shortcuts.bind(cx)?;
        anyhow::Ok(problems)
    })?;
    cx.refresh_windows();
    complain(&problems)
}

fn complain(problems: &[String]) -> Result<()> {
    if !problems.is_empty() {
        bail!("Some saved shortcuts are not used: {}", problems.join("; "));
    }
    Ok(())
}

/// Saves `next`, then binds it: a change that could not be saved is not made.
fn apply(next: Changes, cx: &mut App) -> Result<()> {
    let save = cx.global::<Shortcuts>().save.clone();
    save(&next, cx)?;
    cx.update_global::<Shortcuts, _>(|shortcuts, cx| {
        shortcuts.changes = next;
        shortcuts.bind(cx)
    })?;
    cx.refresh_windows();
    Ok(())
}

fn read(path: &Path) -> Result<Changes> {
    match std::fs::read(path) {
        Ok(bytes) => {
            serde_json::from_slice(&bytes).with_context(|| format!("Read {}", path.display()))
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Changes::new()),
        Err(error) => Err(error).with_context(|| format!("Read {}", path.display())),
    }
}

fn write(path: &Path, changes: &Changes) -> Result<()> {
    let saved = || -> Result<()> {
        let directory = path.parent().context("no directory")?;
        std::fs::create_dir_all(directory)?;
        let mut file = tempfile::NamedTempFile::new_in(directory)?;
        serde_json::to_writer_pretty(&mut file, changes)?;
        file.write_all(b"\n")?;
        file.persist(path)?;
        Ok(())
    };
    saved().with_context(|| format!("Save {}", path.display()))
}

fn defaults(shortcut: &Shortcut) -> Vec<String> {
    shortcut
        .defaults
        .iter()
        .filter_map(|key| normalize(key))
        .collect()
}

/// The names GPUI gives to modifiers pressed alone, which are no key.
const MODIFIERS: [&str; 5] = ["shift", "control", "alt", "platform", "function"];

fn parse(step: &str) -> Result<Keystroke> {
    Keystroke::parse_with_os(step, OS).with_context(|| format!("Not a key: {step}"))
}

/// A key in one spelling, or `None` when it is no key: one or two steps.
pub(crate) fn normalize(key: &str) -> Option<String> {
    let steps = key
        .split_whitespace()
        .map(|step| {
            let step = parse(step).ok()?;
            (!MODIFIERS.contains(&step.key.as_str())).then(|| step.unparse(OS))
        })
        .collect::<Option<Vec<_>>>()?;
    matches!(steps.len(), 1 | 2).then(|| steps.join(" "))
}

/// Whether the key's first step does something in a text field: a character, an arrow,
/// Enter. Not with Ctrl, Alt or Super, and not F1 to F24.
pub(crate) fn types_something(key: &str) -> bool {
    let first = key.split(' ').next().unwrap_or_default();
    parse(first).is_ok_and(|step| {
        let m = step.modifiers;
        let function_key = step.key.len() > 1
            && step.key.starts_with('f')
            && step.key[1..].bytes().all(|byte| byte.is_ascii_digit());
        !(m.control || m.alt || m.platform || function_key)
    })
}

/// Whether two keys cannot both work: the same, or one starts the other (G and G I).
fn clash(a: &str, b: &str) -> bool {
    let starts = |a: &str, b: &str| b.strip_prefix(a).is_some_and(|rest| rest.starts_with(' '));
    a == b || starts(a, b) || starts(b, a)
}

/// Whether two actions can be reached from the same place.
fn meet(a: &Shortcut, b: &Shortcut) -> bool {
    a.contexts.is_empty()
        || b.contexts.is_empty()
        || a.contexts
            .iter()
            .any(|context| b.contexts.contains(context))
}

/// A key as it is shown: "Ctrl+Shift+L", "G I".
pub fn glyph(key: &str) -> String {
    key.split(' ')
        .filter_map(|step| parse(step).ok())
        .map(|step| {
            let m = step.modifiers;
            let held = [
                (m.control, "Ctrl"),
                (m.alt, "Alt"),
                (m.shift, "Shift"),
                (m.platform, "Super"),
                (m.function, "Fn"),
            ];
            let mut parts: Vec<String> = held
                .into_iter()
                .filter(|(held, _)| *held)
                .map(|(_, name)| name.to_owned())
                .collect();
            parts.push(key_name(&step.key));
            parts.join("+")
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn key_name(key: &str) -> String {
    match key {
        "escape" => "Esc".into(),
        "delete" => "Del".into(),
        "pageup" => "PgUp".into(),
        "pagedown" => "PgDn".into(),
        key => {
            let mut letters = key.chars();
            letters
                .next()
                .map(|first| first.to_uppercase().chain(letters).collect())
                .unwrap_or_default()
        }
    }
}
