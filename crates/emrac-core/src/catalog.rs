//! The list the finder (`emrac find`) searches, and the text of its preview pane.

use crate::Result;

/// One package in the finder's list.
#[derive(Debug, Clone)]
pub struct CatalogEntry {
    pub name: String,
    pub repo: String,
    pub version: String,
    pub description: String,
    pub installed: bool,
}

/// Every package in the sync databases (or, with `installed_only`, every installed one), by name.
pub fn load(installed_only: bool) -> Result<Vec<CatalogEntry>> {
    Ok(crate::backend::AlpmBackend::init()?.catalog(installed_only))
}

/// The preview pane's lines for a package: what the sync database says, or what the entry itself
/// knows when it is not in one (an AUR or local package).
pub fn preview(entry: &CatalogEntry) -> Vec<String> {
    let mut lines = vec![
        format!("{}  {}", entry.name, entry.version),
        format!(
            "{}{}",
            entry.repo,
            if entry.installed { "  (installed)" } else { "" }
        ),
        String::new(),
    ];
    if !entry.description.is_empty() {
        lines.push(entry.description.clone());
        lines.push(String::new());
    }
    if let Ok(backend) = crate::backend::AlpmBackend::init() {
        if let Ok(d) = backend.info(&entry.name) {
            if let Some(url) = &d.url {
                lines.push(format!("url        {url}"));
            }
            if !d.license.is_empty() {
                lines.push(format!("license    {}", d.license.join(", ")));
            }
            if let Some(size) = d.installed_size {
                lines.push(format!("size       {}", human(size)));
            }
            if !d.depends.is_empty() {
                lines.push(format!("depends    {}", d.depends.join(", ")));
            }
            if !d.conflicts.is_empty() {
                lines.push(format!("conflicts  {}", d.conflicts.join(", ")));
            }
            if !d.provides.is_empty() {
                lines.push(format!("provides   {}", d.provides.join(", ")));
            }
        }
    }
    lines
}

fn human(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KiB", "MiB", "GiB"];
    let mut v = bytes as f64;
    let mut u = 0;
    while v >= 1024.0 && u + 1 < UNITS.len() {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 {
        format!("{bytes} B")
    } else {
        format!("{v:.1} {}", UNITS[u])
    }
}

#[cfg(test)]
mod tests {
    use super::human;

    #[test]
    fn sizes_are_human() {
        assert_eq!(human(512), "512 B");
        assert_eq!(human(2048), "2.0 KiB");
        assert_eq!(human(5 * 1024 * 1024), "5.0 MiB");
    }
}
