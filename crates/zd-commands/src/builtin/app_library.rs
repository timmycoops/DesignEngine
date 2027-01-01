//! The templates that come with the app (decision 0161): library items like any a site saves, built in, so they're in every
//! library's list whether or not a library file is set. Each file under `templates/` holds every revision of its item, as a
//! library file does, so a table with an older one is brought up to date the same way.

use std::sync::OnceLock;

use zd_core::recipe::{Library, LibraryItem};

/// The app's own templates, made by `testdata/synthetic/mine_plan_template.py` from the tools a planner has.
const TEMPLATES: [&str; 1] = [include_str!("../../templates/mine_plan.json")];

/// Every revision of each template that comes with the app.
pub fn shipped_items() -> &'static [LibraryItem] {
    static ITEMS: OnceLock<Vec<LibraryItem>> = OnceLock::new();
    ITEMS.get_or_init(|| {
        let read = |text: &&str| zd_io::library_of(text).expect("a template that comes with the app reads: a test opens each").items;
        TEMPLATES.iter().flat_map(read).map(|i| LibraryItem { shipped: true, ..i }).collect()
    })
}

/// The app's own name for a template, where `name` is one.
pub(super) fn shipped_name(name: &str) -> Option<&'static str> {
    shipped_items().iter().map(|i| i.name.as_str()).find(|n| n.eq_ignore_ascii_case(name.trim()))
}

/// A library as its lists and commands read it: the file's items and the app's templates, a file's own of the same name first.
/// No file, or one not there yet, is the app's alone.
pub fn read_library(path: impl AsRef<std::path::Path>) -> Result<Library, zd_io::StoreError> {
    let mut library = zd_io::read_library(path)?;
    let own: Vec<LibraryItem> = shipped_items().iter().filter(|i| library.item(&i.name, None).is_none()).cloned().collect();
    library.items.extend(own);
    Ok(library)
}
