use crate::{Cut, Node, NodeKind, Tree, TreeOptions};
use colored::{ColoredString, Colorize};
use std::io::{self, Write};

pub fn write_tree<W: Write>(writer: &mut W, tree: &Tree, options: &TreeOptions) -> io::Result<()> {
    writeln!(writer, "{}", label(&tree.root, options))?;
    write_children(writer, &tree.root, "", options)?;
    if options.show_summary {
        let mut summary = Summary::default();
        summary.add(&tree.root);
        write!(
            writer,
            "\n{} {}, {} {}",
            summary.directories,
            pluralize(summary.directories, "directory", "directories"),
            summary.files,
            pluralize(summary.files, "file", "files"),
        )?;
        for (count, singular, plural) in [
            (summary.symlinks, "symlink", "symlinks"),
            (summary.other, "other entry", "other entries"),
        ] {
            if count > 0 {
                write!(writer, ", {count} {}", pluralize(count, singular, plural))?;
            }
        }
        writeln!(writer)?;
    }
    if !options.quiet {
        for warning in &tree.warnings {
            writeln!(writer, "warning: {warning}")?;
        }
    }
    Ok(())
}

#[derive(Default)]
struct Summary {
    directories: usize,
    files: usize,
    symlinks: usize,
    other: usize,
}

impl Summary {
    fn add(&mut self, node: &Node) {
        // A followed link has its target's kind but keeps the symlink label.
        match (node.is_symlink, node.kind) {
            (true, _) | (_, NodeKind::Symlink) => self.symlinks += 1,
            (_, NodeKind::Directory) => self.directories += 1,
            (_, NodeKind::File) => self.files += 1,
            (_, NodeKind::Other) => self.other += 1,
        }
        for child in &node.children {
            self.add(child);
        }
    }
}

fn pluralize<'a>(count: usize, singular: &'a str, plural: &'a str) -> &'a str {
    if count == 1 { singular } else { plural }
}

fn write_children<W: Write>(
    writer: &mut W,
    node: &Node,
    prefix: &str,
    options: &TreeOptions,
) -> io::Result<()> {
    let (tee, elbow, pipe, space) = if options.ascii {
        ("|- ", "`- ", "|  ", "   ")
    } else {
        ("├── ", "└── ", "│   ", "    ")
    };
    for (index, child) in node.children.iter().enumerate() {
        let last = index + 1 == node.children.len();
        writeln!(
            writer,
            "{prefix}{}{}",
            if last { elbow } else { tee },
            label(child, options)
        )?;
        let next_prefix = format!("{prefix}{}", if last { space } else { pipe });
        write_children(writer, child, &next_prefix, options)?;
    }
    Ok(())
}

fn paint(text: &str, options: &TreeOptions, style: impl FnOnce(&str) -> ColoredString) -> String {
    if options.no_color {
        text.to_string()
    } else {
        style(text).to_string()
    }
}

fn label(node: &Node, options: &TreeOptions) -> String {
    if node.is_symlink {
        let name = paint(&format!("{}@", node.name), options, |s| {
            s.color(options.theme.symlink)
        });
        return match (&node.link_target, node.cut) {
            (Some(target), Some(Cut::Cycle)) => {
                format!("{name} -> {} (cycle)", target.display())
            }
            (Some(target), Some(Cut::DepthLimit)) => {
                format!("{name} -> {} (depth limit)", target.display())
            }
            (Some(target), None) => format!("{name} -> {}", target.display()),
            (None, _) => name,
        };
    }

    match node.kind {
        NodeKind::Directory => {
            let name = paint(&format!("{}/", node.name), options, |s| {
                s.color(options.theme.directory).bold()
            });
            if options.show_counts {
                let count = paint(&format!("[{}]", node.child_count), options, |s| {
                    s.color(options.theme.count).bold()
                });
                format!("{count} {name}")
            } else {
                name
            }
        }
        _ => node.name.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{NodeKind, Tree};
    use std::path::PathBuf;
    fn node(name: &str, kind: NodeKind, children: Vec<Node>) -> Node {
        Node {
            name: name.into(),
            path: PathBuf::from(name),
            kind,
            child_count: children.len(),
            children,
            is_symlink: false,
            link_target: None,
            modified: None,
            cut: None,
        }
    }
    #[test]
    fn followed_symlink_keeps_marker_and_target() {
        let mut link = node(
            "dirlink",
            NodeKind::Directory,
            vec![node("x", NodeKind::File, vec![])],
        );
        link.is_symlink = true;
        link.link_target = Some(PathBuf::from("real"));

        let tree = Tree {
            root: node("root", NodeKind::Directory, vec![link]),
            warnings: vec![],
        };
        let mut output = Vec::new();
        tree.write_to(
            &mut output,
            &TreeOptions {
                no_color: true,
                show_counts: false,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            String::from_utf8(output).unwrap(),
            "root/\n└── dirlink@ -> real\n    └── x\n"
        );
    }
    #[test]
    fn renders_counts_and_connectors() {
        let tree = Tree {
            root: node(
                "root",
                NodeKind::Directory,
                vec![
                    node("a", NodeKind::File, vec![]),
                    node(
                        "dir",
                        NodeKind::Directory,
                        vec![node("b", NodeKind::File, vec![])],
                    ),
                ],
            ),
            warnings: vec![],
        };
        let mut output = Vec::new();
        tree.write_to(
            &mut output,
            &TreeOptions {
                no_color: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            String::from_utf8(output).unwrap(),
            "[2] root/\n├── a\n└── [1] dir/\n    └── b\n"
        );
    }
    #[test]
    fn ascii_mode_and_no_counts_render() {
        let tree = Tree {
            root: node(
                "root",
                NodeKind::Directory,
                vec![node("child", NodeKind::Directory, vec![])],
            ),
            warnings: vec![],
        };
        let mut output = Vec::new();
        tree.write_to(
            &mut output,
            &TreeOptions {
                ascii: true,
                show_counts: false,
                no_color: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(String::from_utf8(output).unwrap(), "root/\n`- child/\n");
    }

    #[test]
    fn summary_counts_displayed_directories_and_files() {
        let tree = Tree {
            root: node(
                "root",
                NodeKind::Directory,
                vec![
                    node("file", NodeKind::File, vec![]),
                    node(
                        "nested",
                        NodeKind::Directory,
                        vec![node("other", NodeKind::File, vec![])],
                    ),
                ],
            ),
            warnings: vec![],
        };
        let mut output = Vec::new();
        tree.write_to(
            &mut output,
            &TreeOptions {
                show_summary: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(
            String::from_utf8(output)
                .unwrap()
                .ends_with("\n2 directories, 2 files\n")
        );
    }

    #[test]
    fn summary_counts_followed_symlinks_and_other_entries_once() {
        let mut link = node(
            "alias",
            NodeKind::Directory,
            vec![node("file", NodeKind::File, vec![])],
        );
        link.is_symlink = true;
        link.link_target = Some("target".into());
        let tree = Tree {
            root: node(
                "root",
                NodeKind::Directory,
                vec![link, node("pipe", NodeKind::Other, vec![])],
            ),
            warnings: vec![],
        };
        let mut output = Vec::new();
        tree.write_to(
            &mut output,
            &TreeOptions {
                show_summary: true,
                show_counts: false,
                no_color: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            String::from_utf8(output).unwrap(),
            "root/\n├── alias@ -> target\n│   └── file\n└── pipe\n\n1 directory, 1 file, 1 symlink, 1 other entry\n"
        );
    }
}
