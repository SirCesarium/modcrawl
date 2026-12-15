#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::env::temp_dir;
use std::fs;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};

use zip::ZipWriter;
use zip::write::SimpleFileOptions;

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// An RAII temporary JAR file that is deleted when dropped.
pub struct TempJar {
    path: PathBuf,
}

impl TempJar {
    pub fn from_bytes(bytes: &[u8]) -> Self {
        let count = COUNTER.fetch_add(1, Ordering::Relaxed);
        let pid = process::id();
        let path = temp_dir().join(format!("modcrawl_test_{pid}_{count:05}.jar"));
        fs::write(&path, bytes).expect("failed to write test jar");
        Self { path }
    }

    pub fn from_entries(entries: &[(&str, &[u8])]) -> Self {
        let bytes = build_jar(entries);
        Self::from_bytes(&bytes)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempJar {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

/// Build an in-memory ZIP/JAR archive from entry name and byte contents.
pub fn build_jar(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));

    for (name, contents) in entries {
        zip.start_file(*name, SimpleFileOptions::default())
            .expect("failed to start zip entry");
        zip.write_all(contents)
            .expect("failed to write zip entry content");
    }

    zip.finish().expect("failed to finalize zip").into_inner()
}

/// Fake Java class file header for bytecode inspections.
pub const FAKE_CLASS_BYTES: &[u8] = b"\xca\xfe\xba\xbe\x00\x00\x00\x34\x00\x05\x01\x00\x04Test";

/// A minimal valid class file: `com/example/DemoClass.class`, whose constant
/// pool holds the `Utf8` entries `Test`, `java/lang/Object`, and
/// `net/example/DemoClass`.
pub fn demo_class_bytes() -> Vec<u8> {
    fn utf8(text: &str) -> Vec<u8> {
        let mut entry = vec![0x01];
        entry.extend_from_slice(&u16::try_from(text.len()).expect("fits a u16").to_be_bytes());
        entry.extend_from_slice(text.as_bytes());
        entry
    }

    let mut bytes = vec![0xca, 0xfe, 0xba, 0xbe, 0x00, 0x00, 0x00, 0x34];

    bytes.extend_from_slice(&7u16.to_be_bytes()); // constant_pool_count
    bytes.extend(utf8("Test")); // #1
    bytes.extend([0x07, 0x00, 0x01]); // #2 Class #1
    bytes.extend(utf8("java/lang/Object")); // #3
    bytes.extend([0x07, 0x00, 0x03]); // #4 Class #3
    bytes.extend(utf8("net/example/DemoClass")); // #5
    bytes.extend([0x07, 0x00, 0x05]); // #6 Class #5

    bytes.extend_from_slice(&0x0021u16.to_be_bytes()); // access_flags
    bytes.extend_from_slice(&2u16.to_be_bytes()); // this_class
    bytes.extend_from_slice(&4u16.to_be_bytes()); // super_class
    bytes.extend_from_slice(&0u16.to_be_bytes()); // interfaces
    bytes.extend_from_slice(&0u16.to_be_bytes()); // fields
    bytes.extend_from_slice(&0u16.to_be_bytes()); // methods
    bytes.extend_from_slice(&0u16.to_be_bytes()); // attributes

    bytes
}

/// A JAR holding [`demo_class_bytes`] as its only class file.
pub fn demo_class_jar() -> TempJar {
    let bytes = demo_class_bytes();

    TempJar::from_entries(&[("com/example/DemoClass.class", bytes.as_slice())])
}

fn pool_utf8(pool: &mut Vec<Vec<u8>>, text: &str) -> u16 {
    let mut entry = vec![0x01];
    entry.extend_from_slice(&u16::try_from(text.len()).expect("fits a u16").to_be_bytes());
    entry.extend_from_slice(text.as_bytes());
    pool.push(entry);

    u16::try_from(pool.len()).expect("fits a u16")
}

fn pool_class(pool: &mut Vec<Vec<u8>>, name: &str) -> u16 {
    let name_index = pool_utf8(pool, name);
    let mut entry = vec![0x07];
    entry.extend_from_slice(&name_index.to_be_bytes());
    pool.push(entry);

    u16::try_from(pool.len()).expect("fits a u16")
}

fn annotation_attribute(pool: &mut Vec<Vec<u8>>, annotations: &[&[u8]]) -> Vec<u8> {
    let name_index = pool_utf8(pool, "RuntimeVisibleAnnotations");
    let mut body = Vec::new();
    body.extend_from_slice(
        &u16::try_from(annotations.len())
            .expect("annotation count fits a u16")
            .to_be_bytes(),
    );
    for annotation in annotations {
        body.extend_from_slice(annotation);
    }

    let mut attribute = Vec::new();
    attribute.extend_from_slice(&name_index.to_be_bytes());
    attribute.extend_from_slice(
        &u32::try_from(body.len())
            .expect("attribute fits a u32")
            .to_be_bytes(),
    );
    attribute.extend_from_slice(&body);
    attribute
}

fn string_element(name_index: u16, value_index: u16) -> Vec<u8> {
    let mut element = Vec::new();
    element.extend_from_slice(&name_index.to_be_bytes());
    element.push(b's');
    element.extend_from_slice(&value_index.to_be_bytes());
    element
}

fn mixin_annotation(pool: &mut Vec<Vec<u8>>, target: &str) -> Vec<u8> {
    let type_index = pool_utf8(pool, "Lorg/spongepowered/asm/mixin/Mixin;");
    let name_index = pool_utf8(pool, "targets");
    let target_index = pool_utf8(pool, target);

    let mut annotation = Vec::new();
    annotation.extend_from_slice(&type_index.to_be_bytes());
    annotation.extend_from_slice(&1u16.to_be_bytes());
    annotation.extend_from_slice(&string_element(name_index, target_index));
    annotation
}

fn class_header(pool: &[Vec<u8>], this_class: u16, super_class: u16) -> Vec<u8> {
    let mut bytes = vec![0xca, 0xfe, 0xba, 0xbe, 0x00, 0x00, 0x00, 0x34];
    let cp_count = u16::try_from(pool.len() + 1).expect("fits a u16");

    bytes.extend_from_slice(&cp_count.to_be_bytes());
    for entry in pool {
        bytes.extend_from_slice(entry);
    }

    bytes.extend_from_slice(&0x0021u16.to_be_bytes());
    bytes.extend_from_slice(&this_class.to_be_bytes());
    bytes.extend_from_slice(&super_class.to_be_bytes());
    bytes
}

/// A class annotated with `@Mixin(targets = target)`.
pub fn mixin_class_bytes(class_name: &str, target: &str) -> Vec<u8> {
    let mut pool = Vec::new();
    let this_class = pool_class(&mut pool, class_name);
    let super_class = pool_class(&mut pool, "java/lang/Object");
    let annotation = mixin_annotation(&mut pool, target);
    let attribute = annotation_attribute(&mut pool, &[&annotation]);

    let mut bytes = class_header(&pool, this_class, super_class);
    bytes.extend_from_slice(&0u16.to_be_bytes());
    bytes.extend_from_slice(&0u16.to_be_bytes());
    bytes.extend_from_slice(&0u16.to_be_bytes());
    bytes.extend_from_slice(&1u16.to_be_bytes());
    bytes.extend_from_slice(&attribute);
    bytes
}

/// A `@Mixin` class whose `method` injects at `at` into `target`.
pub fn mixin_injection_class_bytes(
    class_name: &str,
    target: &str,
    method: &str,
    at: &str,
) -> Vec<u8> {
    let mut pool = Vec::new();
    let this_class = pool_class(&mut pool, class_name);
    let super_class = pool_class(&mut pool, "java/lang/Object");
    let class_annotation = mixin_annotation(&mut pool, target);
    let class_attribute = annotation_attribute(&mut pool, &[&class_annotation]);

    let inject_type = pool_utf8(&mut pool, "Lorg/spongepowered/asm/mixin/injection/Inject;");
    let method_name = pool_utf8(&mut pool, "method");
    let method_value = pool_utf8(&mut pool, method);
    let at_name = pool_utf8(&mut pool, "at");
    let at_type = pool_utf8(&mut pool, "Lorg/spongepowered/asm/mixin/injection/At;");
    let value_name = pool_utf8(&mut pool, "value");
    let value_index = pool_utf8(&mut pool, at);

    let mut at_annotation = Vec::new();
    at_annotation.extend_from_slice(&at_type.to_be_bytes());
    at_annotation.extend_from_slice(&1u16.to_be_bytes());
    at_annotation.extend_from_slice(&string_element(value_name, value_index));

    let mut annotation = Vec::new();
    annotation.extend_from_slice(&inject_type.to_be_bytes());
    annotation.extend_from_slice(&2u16.to_be_bytes());
    annotation.extend_from_slice(&string_element(method_name, method_value));
    annotation.extend_from_slice(&at_name.to_be_bytes());
    annotation.push(b'@');
    annotation.extend_from_slice(&at_annotation);

    let attribute = annotation_attribute(&mut pool, &[&annotation]);

    let name_index = pool_utf8(&mut pool, method);
    let descriptor_index = pool_utf8(&mut pool, "()V");

    let mut bytes = class_header(&pool, this_class, super_class);
    bytes.extend_from_slice(&0u16.to_be_bytes());
    bytes.extend_from_slice(&0u16.to_be_bytes());
    bytes.extend_from_slice(&1u16.to_be_bytes());
    bytes.extend_from_slice(&0x0001u16.to_be_bytes());
    bytes.extend_from_slice(&name_index.to_be_bytes());
    bytes.extend_from_slice(&descriptor_index.to_be_bytes());
    bytes.extend_from_slice(&1u16.to_be_bytes());
    bytes.extend_from_slice(&attribute);
    bytes.extend_from_slice(&1u16.to_be_bytes());
    bytes.extend_from_slice(&class_attribute);
    bytes
}

/// A class-level annotation the fixtures can encode.
pub enum ClassAnnotation<'a> {
    /// An annotation with no element-value pairs, such as a bare `@Mod`.
    Empty {
        /// Annotation type descriptor.
        ty: &'a str,
    },
    /// An enum-valued element, as in `@Mod(dist = Dist.CLIENT)`.
    Enum {
        /// Annotation type descriptor.
        ty: &'a str,
        /// Element name, such as `dist` or `value`.
        element: &'a str,
        /// Enum type descriptor.
        enum_ty: &'a str,
        /// Enum constant name, such as `CLIENT`.
        constant: &'a str,
    },
    /// A boolean element, as in `@Mod(clientSideOnly = true)`.
    Boolean {
        /// Annotation type descriptor.
        ty: &'a str,
        /// Element name, such as `clientSideOnly`.
        element: &'a str,
        /// Declared value.
        value: bool,
    },
    /// An enum-array element, as in `NeoForge`'s `@Mod(dist = Dist.CLIENT)`.
    EnumArray {
        /// Annotation type descriptor.
        ty: &'a str,
        /// Element name, such as `dist`.
        element: &'a str,
        /// Enum type descriptor.
        enum_ty: &'a str,
        /// Enum constant names, such as `CLIENT`.
        constants: &'a [&'a str],
    },
}

impl ClassAnnotation<'_> {
    fn ty(&self) -> &str {
        match self {
            Self::Empty { ty }
            | Self::Enum { ty, .. }
            | Self::Boolean { ty, .. }
            | Self::EnumArray { ty, .. } => ty,
        }
    }
}

/// A class carrying the given class-level annotations.
pub fn annotated_class_bytes(annotations: &[ClassAnnotation<'_>]) -> Vec<u8> {
    let mut pool = Vec::new();
    let this_class = pool_class(&mut pool, "com/example/Annotated");
    let super_class = pool_class(&mut pool, "java/lang/Object");

    let mut encoded = Vec::new();
    for annotation in annotations {
        encoded.push(encode_annotation(&mut pool, annotation));
    }

    let refs: Vec<&[u8]> = encoded.iter().map(Vec::as_slice).collect();
    let attribute = annotation_attribute(&mut pool, &refs);

    let mut bytes = class_header(&pool, this_class, super_class);
    bytes.extend_from_slice(&0u16.to_be_bytes());
    bytes.extend_from_slice(&0u16.to_be_bytes());
    bytes.extend_from_slice(&0u16.to_be_bytes());
    bytes.extend_from_slice(&1u16.to_be_bytes());
    bytes.extend_from_slice(&attribute);
    bytes
}

fn encode_annotation(pool: &mut Vec<Vec<u8>>, annotation: &ClassAnnotation<'_>) -> Vec<u8> {
    let ty_index = pool_utf8(pool, annotation.ty());
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&ty_index.to_be_bytes());

    match annotation {
        ClassAnnotation::Empty { .. } => bytes.extend_from_slice(&0u16.to_be_bytes()),
        ClassAnnotation::Enum {
            element,
            enum_ty,
            constant,
            ..
        } => {
            bytes.extend_from_slice(&1u16.to_be_bytes());

            let name_index = pool_utf8(pool, element);
            let enum_ty_index = pool_utf8(pool, enum_ty);
            let constant_index = pool_utf8(pool, constant);

            bytes.extend_from_slice(&name_index.to_be_bytes());
            bytes.push(b'e');
            bytes.extend_from_slice(&enum_ty_index.to_be_bytes());
            bytes.extend_from_slice(&constant_index.to_be_bytes());
        }
        ClassAnnotation::Boolean { element, value, .. } => {
            bytes.extend_from_slice(&1u16.to_be_bytes());

            let name_index = pool_utf8(pool, element);
            let mut integer = vec![0x03];
            integer.extend_from_slice(&u32::from(*value).to_be_bytes());
            pool.push(integer);
            let value_index = u16::try_from(pool.len()).expect("fits a u16");

            bytes.extend_from_slice(&name_index.to_be_bytes());
            bytes.push(b'Z');
            bytes.extend_from_slice(&value_index.to_be_bytes());
        }
        ClassAnnotation::EnumArray {
            element,
            enum_ty,
            constants,
            ..
        } => {
            bytes.extend_from_slice(&1u16.to_be_bytes());

            let name_index = pool_utf8(pool, element);
            let enum_ty_index = pool_utf8(pool, enum_ty);

            bytes.extend_from_slice(&name_index.to_be_bytes());
            bytes.push(b'[');
            let count = u16::try_from(constants.len()).expect("fits a u16");
            bytes.extend_from_slice(&count.to_be_bytes());

            for constant in *constants {
                bytes.push(b'e');
                bytes.extend_from_slice(&enum_ty_index.to_be_bytes());
                let constant_index = pool_utf8(pool, constant);
                bytes.extend_from_slice(&constant_index.to_be_bytes());
            }
        }
    }

    bytes
}

/// A class whose constant pool holds `text` as a plain string, with no
/// annotations. Used to check that a descriptor alone never classifies a side.
pub fn string_only_class_bytes(text: &str) -> Vec<u8> {
    let mut pool = Vec::new();
    let this_class = pool_class(&mut pool, "com/example/StringOnly");
    let super_class = pool_class(&mut pool, "java/lang/Object");
    pool_utf8(&mut pool, text);

    let mut bytes = class_header(&pool, this_class, super_class);
    bytes.extend_from_slice(&[0u8; 8]);
    bytes
}

/// Create a minimal Fabric mod fixture.
pub fn fabric_jar(id: &str, version: &str) -> TempJar {
    let manifest = format!(
        r#"{{
  "schemaVersion": 1,
  "id": "{id}",
  "version": "{version}",
  "name": "Fabric Test Mod",
  "description": "A test Fabric mod",
  "authors": ["Tester"],
  "contact": {{ "sources": "https://github.com/example/fabric-test" }},
  "license": "MIT",
  "environment": "*",
  "depends": {{
    "fabricloader": ">=0.14.0",
    "minecraft": "~1.20.1"
  }}
}}"#
    );
    TempJar::from_entries(&[
        ("fabric.mod.json", manifest.as_bytes()),
        ("com/example/TestClass.class", FAKE_CLASS_BYTES),
    ])
}

/// Create a minimal Quilt mod fixture.
pub fn quilt_jar(id: &str, version: &str) -> TempJar {
    let manifest = format!(
        r#"{{
  "schema_version": 1,
  "quilt_loader": {{
    "group": "org.example",
    "id": "{id}",
    "version": "{version}",
    "metadata": {{
      "name": "Quilt Test Mod",
      "description": "A test Quilt mod",
      "contributors": {{ "Tester": "Owner" }},
      "license": "Apache-2.0"
    }},
    "depends": [
      {{ "id": "quilt_loader", "versions": ">=0.20.0" }}
    ]
  }}
}}"#
    );
    TempJar::from_entries(&[("quilt.mod.json", manifest.as_bytes())])
}

/// Create a minimal Forge (`mods.toml`) fixture.
pub fn forge_jar(id: &str, version: &str) -> TempJar {
    let manifest = format!(
        r#"modLoader="javafml"
loaderVersion="[47,)"
license="MIT"

[[mods]]
modId="{id}"
version="{version}"
displayName="Forge Test Mod"
description="A test Forge mod"
authors="Tester"

[[dependencies.{id}]]
modId="forge"
mandatory=true
versionRange="[47.1.0,)"
ordering="NONE"
side="BOTH"
"#
    );
    TempJar::from_entries(&[("META-INF/mods.toml", manifest.as_bytes())])
}

/// Create a minimal `NeoForge` fixture.
pub fn neoforge_jar(id: &str, version: &str) -> TempJar {
    let manifest = format!(
        r#"modLoader="javafml"
loaderVersion="[20.4,)"
license="MIT"

[[mods]]
modId="{id}"
version="{version}"
displayName="NeoForge Test Mod"
description="A test NeoForge mod"
authors="Tester"

[[dependencies.{id}]]
modId="neoforge"
mandatory=true
versionRange="[20.4.0,)"
ordering="NONE"
side="BOTH"
"#
    );
    TempJar::from_entries(&[("META-INF/neoforge.mods.toml", manifest.as_bytes())])
}

/// Create a minimal Forge legacy (`mcmod.info`) fixture.
pub fn forge_legacy_jar(id: &str, version: &str) -> TempJar {
    let manifest = format!(
        r#"[
  {{
    "modid": "{id}",
    "name": "Legacy Test Mod",
    "description": "A test Forge Legacy mod",
    "version": "{version}",
    "mcversion": "1.12.2",
    "authorList": ["Tester"]
  }}
]"#
    );
    TempJar::from_entries(&[("mcmod.info", manifest.as_bytes())])
}

/// Create a minimal Bukkit/Spigot plugin fixture.
pub fn bukkit_jar(name: &str, version: &str) -> TempJar {
    let manifest = format!(
        r"name: {name}
version: {version}
main: org.example.BukkitTestPlugin
description: A test Bukkit plugin
author: Tester
depend: [WorldEdit]
softdepend: [Vault]
"
    );
    TempJar::from_entries(&[("plugin.yml", manifest.as_bytes())])
}

/// Create a minimal Paper plugin fixture.
pub fn paper_jar(name: &str, version: &str) -> TempJar {
    let manifest = format!(
        r"name: {name}
version: {version}
main: org.example.PaperTestPlugin
description: A test Paper plugin
author: Tester
api-version: '1.20'
dependencies:
  server:
    WorldEdit:
      load: BEFORE
      required: true
"
    );
    TempJar::from_entries(&[("paper-plugin.yml", manifest.as_bytes())])
}

/// Create a minimal Velocity plugin fixture.
pub fn velocity_jar(id: &str, version: &str) -> TempJar {
    let manifest = format!(
        r#"{{
  "id": "{id}",
  "name": "Velocity Test Plugin",
  "version": "{version}",
  "description": "A test Velocity plugin",
  "authors": ["Tester"],
  "main": "org.example.VelocityTestPlugin"
}}"#
    );
    TempJar::from_entries(&[("velocity-plugin.json", manifest.as_bytes())])
}

/// Create a minimal `BungeeCord` plugin fixture.
pub fn bungee_jar(name: &str, version: &str) -> TempJar {
    let manifest = format!(
        r"name: {name}
version: {version}
main: org.example.BungeeTestPlugin
author: Tester
description: A test Bungee plugin
"
    );
    TempJar::from_entries(&[("bungee.yml", manifest.as_bytes())])
}

/// Create a Jar-in-Jar fixture: outer JAR contains an inner JAR.
pub fn jar_in_jar_fixture() -> TempJar {
    let inner_bytes = build_jar(&[(
        "fabric.mod.json",
        br#"{
  "schemaVersion": 1,
  "id": "inner_mod",
  "version": "0.5.0",
  "name": "Inner Mod"
}"#,
    )]);

    let outer_manifest = r#"{
  "schemaVersion": 1,
  "id": "outer_mod",
  "version": "1.0.0",
  "name": "Outer Mod",
  "depends": {
    "inner_mod": ">=0.5.0",
    "external_mod": ">=1.0.0"
  },
  "jars": [
    { "file": "META-INF/jars/inner_mod-0.5.0.jar" }
  ]
}"#;

    TempJar::from_entries(&[
        ("fabric.mod.json", outer_manifest.as_bytes()),
        ("META-INF/jars/inner_mod-0.5.0.jar", &inner_bytes),
    ])
}

/// Create an embedded shell jar fixture (outer has no mod metadata, inner does).
pub fn embedded_shell_fixture() -> TempJar {
    let inner_bytes = build_jar(&[(
        "fabric.mod.json",
        br#"{
  "schemaVersion": 1,
  "id": "embedded_mod",
  "version": "1.2.3",
  "name": "Embedded Mod",
  "license": "MIT",
  "depends": {
    "minecraft": "1.20.1"
  }
}"#,
    )]);

    TempJar::from_entries(&[
        ("META-INF/MANIFEST.MF", b"Manifest-Version: 1.0\n"),
        ("META-INF/jarjar/embedded_mod-1.2.3.jar", &inner_bytes),
    ])
}
