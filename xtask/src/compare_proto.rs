//! Compare IPC declarations, including files the Rust client doesn't compile.

use anyhow::{ensure, Context, Result};
use prost::Message;
use prost_types::field_descriptor_proto::Label;
use prost_types::{DescriptorProto, EnumDescriptorProto, FileDescriptorSet, SourceCodeInfo};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::{exit, Command};

pub fn check(args: &[String]) {
    let [checkout] = args else {
        eprintln!("usage: cargo xtask compare-proto <kicad-checkout>");
        exit(2);
    };
    match compare(Path::new(checkout)) {
        Ok(false) => println!("No differences in checked IPC declarations."),
        Ok(true) => exit(1),
        Err(error) => {
            eprintln!("compare-proto failed: {error:#}");
            exit(2);
        }
    }
}

fn compare(checkout: &Path) -> Result<bool> {
    let vendored = snapshot(&super::repo_root().join("crates/copperpour-ipc/proto"))
        .context("reading vendored schema")?;
    let upstream = snapshot(&checkout.join("api/proto")).context("reading KiCad schema")?;
    for row in vendored.difference(&upstream) {
        println!("- {row}");
    }
    for row in upstream.difference(&vendored) {
        println!("+ {row}");
    }
    Ok(vendored != upstream)
}

fn snapshot(root: &Path) -> Result<BTreeSet<String>> {
    let root = std::path::absolute(root)?;
    let mut files = Vec::new();
    for entry in walkdir::WalkDir::new(&root) {
        let entry = entry?;
        if entry.path().extension().is_some_and(|ext| ext == "proto") {
            files.push(entry.into_path());
        }
    }
    ensure!(!files.is_empty(), "no .proto files in {}", root.display());
    files.sort();

    // Omit --include_imports: compare only our inputs, not the installed Google types.
    let temp = tempfile::tempdir()?;
    let output = temp.path().join("schema.pb");
    let mut protoc = Command::new(std::env::var_os("PROTOC").unwrap_or_else(|| "protoc".into()));
    protoc.arg("-I").arg(&root);
    if let Some(include) = std::env::var_os("PROTOC_INCLUDE") {
        protoc.arg("-I").arg(include);
    }
    let result = protoc
        .args([
            "--include_source_info",
            "--experimental_allow_proto3_optional",
            "-o",
        ])
        .arg(&output)
        .args(&files)
        .output()
        .context("running protoc")?;
    ensure!(
        result.status.success(),
        "protoc: {}",
        String::from_utf8_lossy(&result.stderr).trim()
    );
    let descriptors = FileDescriptorSet::decode(std::fs::read(output)?.as_slice())?;
    ensure!(
        descriptors.file.len() == files.len(),
        "incomplete protoc output"
    );
    let mut rows = BTreeSet::new();
    for file in &descriptors.file {
        let mut schema = Schema {
            file: file.name(),
            since: annotations(
                file.source_code_info
                    .as_ref()
                    .context("missing source info")?,
            ),
            rows: &mut rows,
        };
        schema.add(
            &[2],
            format!("package {} {}", file.package(), file.syntax()),
        );
        for (i, import) in (0..).zip(&file.dependency) {
            let qualifier = if file.public_dependency.contains(&i) {
                "public "
            } else if file.weak_dependency.contains(&i) {
                "weak "
            } else {
                ""
            };
            schema.add(&[3, i], format!("import {qualifier}{import}"));
        }
        for (i, message) in (0..).zip(&file.message_type) {
            schema.message(&[4, i], file.package(), message);
        }
        for (i, enumeration) in (0..).zip(&file.enum_type) {
            schema.enumeration(&[5, i], file.package(), enumeration);
        }
    }
    Ok(rows)
}

// protoc associates comments with descriptor paths, independent of source line numbers.
fn annotations(info: &SourceCodeInfo) -> BTreeMap<&[i32], Vec<&str>> {
    let mut since = BTreeMap::<_, Vec<_>>::new();
    for location in &info.location {
        for version in location
            .leading_detached_comments
            .iter()
            .chain(&location.leading_comments)
            .chain(&location.trailing_comments)
            .flat_map(|text| text.lines())
            .filter_map(|line| line.trim().strip_prefix("Since:"))
        {
            since
                .entry(location.path.as_slice())
                .or_default()
                .push(version.trim());
        }
    }
    since
}

struct Schema<'a> {
    file: &'a str,
    since: BTreeMap<&'a [i32], Vec<&'a str>>,
    rows: &'a mut BTreeSet<String>,
}

impl Schema<'_> {
    fn add(&mut self, path: &[i32], mut declaration: String) {
        for version in self.since.get(path).into_iter().flatten() {
            declaration.push_str(&format!(" Since: {version}"));
        }
        self.rows.insert(format!("{}: {declaration}", self.file));
    }

    // Each path step is a descriptor.proto field number and its repeated-field index.
    fn message(&mut self, path: &[i32], parent: &str, message: &DescriptorProto) {
        let name = format!("{parent}.{}", message.name());
        // A map and a repeated key/value message otherwise have identical descriptors.
        let kind = if message
            .options
            .as_ref()
            .is_some_and(|options| options.map_entry())
        {
            "map entry"
        } else {
            "message"
        };
        self.add(path, format!("{kind} {name}"));
        for (i, field) in (0..).zip(&message.field) {
            let kind = field
                .type_name
                .clone()
                .unwrap_or_else(|| format!("{:?}", field.r#type()).to_ascii_lowercase());
            let label = match field.oneof_index {
                Some(_) if field.proto3_optional() => "optional".to_owned(),
                Some(index) => format!("oneof {}", message.oneof_decl[index as usize].name()),
                None if field.label() == Label::Optional => "singular".to_owned(),
                None => format!("{:?}", field.label()).to_ascii_lowercase(),
            };
            self.add(
                &[path, &[2, i]].concat(),
                format!(
                    "field {name}.{} = {} {label} {kind}",
                    field.name(),
                    field.number()
                ),
            );
        }
        for (i, nested) in (0..).zip(&message.nested_type) {
            self.message(&[path, &[3, i]].concat(), &name, nested);
        }
        for (i, enumeration) in (0..).zip(&message.enum_type) {
            self.enumeration(&[path, &[4, i]].concat(), &name, enumeration);
        }
    }

    fn enumeration(&mut self, path: &[i32], parent: &str, enumeration: &EnumDescriptorProto) {
        let name = format!("{parent}.{}", enumeration.name());
        self.add(path, format!("enum {name}"));
        for (i, value) in (0..).zip(&enumeration.value) {
            self.add(
                &[path, &[2, i]].concat(),
                format!("value {name}.{} = {}", value.name(), value.number()),
            );
        }
    }
}
