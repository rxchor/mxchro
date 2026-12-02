//! Source-level dependency checks for the single-crate modular monolith.
use std::{
    fs,
    path::{Path, PathBuf},
};
use syn::{UseTree, visit::Visit};

fn sources(directory: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(sources(&path));
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            files.push(path);
        }
    }
    files
}

#[derive(Default)]
struct Paths(Vec<Vec<String>>);
impl Paths {
    fn collect_use(&mut self, prefix: Vec<String>, tree: &UseTree) {
        match tree {
            UseTree::Path(path) => {
                let mut next = prefix;
                next.push(path.ident.to_string());
                self.collect_use(next, &path.tree);
            }
            UseTree::Group(group) => {
                for item in &group.items {
                    self.collect_use(prefix.clone(), item);
                }
            }
            UseTree::Name(name) => {
                let mut path = prefix;
                path.push(name.ident.to_string());
                self.0.push(path);
            }
            UseTree::Rename(rename) => {
                let mut path = prefix;
                path.push(rename.ident.to_string());
                self.0.push(path);
            }
            UseTree::Glob(_) => self.0.push(prefix),
        }
    }
}
impl<'ast> Visit<'ast> for Paths {
    fn visit_item_use(&mut self, item: &'ast syn::ItemUse) {
        self.collect_use(Vec::new(), &item.tree);
    }
    fn visit_path(&mut self, path: &'ast syn::Path) {
        self.0.push(
            path.segments
                .iter()
                .map(|segment| segment.ident.to_string())
                .collect(),
        );
        syn::visit::visit_path(self, path);
    }
}

#[test]
fn dependencies_follow_the_core_and_adapter_boundaries() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for file in sources(&root.join("src")) {
        let relative = file
            .strip_prefix(root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let source = fs::read_to_string(&file).unwrap();
        let ast = syn::parse_file(&source).unwrap();
        let mut paths = Paths::default();
        paths.visit_file(&ast);
        let pure_rules = matches!(
            relative.as_str(),
            "src/core/types.rs" | "src/core/validation.rs"
        );
        let banned: &[&str] = if pure_rules {
            &[
                "adapters",
                "managers",
                "persistence",
                "ports",
                "infrastructure",
                "view",
                "bootstrap",
                "gpui_kit",
                "polodb_core",
                "windows",
                "evdev",
            ]
        } else if relative.starts_with("src/core/persistence/") {
            &[
                "adapters",
                "managers",
                "infrastructure",
                "view",
                "bootstrap",
                "gpui_kit",
                "windows",
                "evdev",
            ]
        } else if relative.starts_with("src/core/") || relative.starts_with("src/adapters/") {
            &[
                "persistence",
                "infrastructure",
                "view",
                "bootstrap",
                "gpui_kit",
                "polodb_core",
                "windows",
                "evdev",
            ]
        } else if relative.starts_with("src/infrastructure/") {
            &["adapters", "persistence", "view", "bootstrap", "gpui_kit"]
        } else if relative.starts_with("src/view/") {
            &[
                "managers",
                "persistence",
                "infrastructure",
                "bootstrap",
                "polodb_core",
                "windows",
                "evdev",
            ]
        } else {
            &[]
        };
        for path in paths.0 {
            let joined = path.join("::");
            assert!(
                !path
                    .iter()
                    .any(|segment| banned.contains(&segment.as_str())),
                "{relative} imports forbidden dependency {joined}"
            );
            assert!(
                !relative.starts_with("src/core/")
                    || !path.iter().any(|segment| segment == "adapters"),
                "core imported a transport adapter in {relative}: {joined}"
            );
            if pure_rules {
                assert!(
                    !["std::fs", "std::env", "std::thread", "std::sync::mpsc"]
                        .iter()
                        .any(|prefix| joined.starts_with(prefix)),
                    "domain I/O: {relative}: {joined}"
                );
            }
            if relative.starts_with("src/view/") && joined.contains("core::types") {
                assert!(
                    matches!(path.last().map(String::as_str), Some("Action" | "Mode")),
                    "UI may import only explicit domain values, not entities or wildcards: {relative}: {joined}"
                );
            }
            if relative.starts_with("src/view/ui/components/")
                || relative.starts_with("src/view/ui/pages/")
            {
                assert!(
                    !path
                        .iter()
                        .any(|segment| segment == "adapters" || segment == "mxchro_app"),
                    "controlled UI imported its coordinator/backend: {relative}: {joined}"
                );
            }
        }
    }
}

#[test]
fn dto_ownership_and_summary_payload_are_explicit() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for file in sources(&root.join("src")) {
        let ast = syn::parse_file(&fs::read_to_string(&file).unwrap()).unwrap();
        for item in ast.items {
            if let syn::Item::Struct(item) = item {
                let name = item.ident.to_string();
                assert!(!matches!(name.as_str(), "MacroView" | "CollectionView"));
                if name.ends_with("DTO") {
                    assert!(
                        file.starts_with(root.join("src/core/dto")),
                        "DTO outside core: {}",
                        file.display()
                    );
                }
                if name == "MacroDTO" {
                    assert!(
                        !item
                            .fields
                            .iter()
                            .any(|field| field.ident.as_ref().is_some_and(|id| id == "actions")),
                        "summary must not carry the sequence"
                    );
                }
            }
        }
    }
    let snapshot = fs::read_to_string(root.join("src/core/queries.rs")).unwrap();
    assert!(snapshot.contains("Vec<MacroDTO>"));
    assert!(
        !snapshot.contains(".filter_map(|view|"),
        "snapshot must not reload every entity after projecting it"
    );
}
