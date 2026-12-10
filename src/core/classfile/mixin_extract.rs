//! Extraction of mixin targets and method-level injections from class files.

use std::io::{Read, Seek};

use java_class_rs::{
    Annotation, ClassFile, ConstantPoolEntry, ElementValue, ParsedAttribute,
    parse_specialized_attribute,
};
use zipcrawl::ZipManager;

use super::mixins::{MixinEntry, MixinInjection};
use super::parse::parse_full_class;
use super::pool::{resolve_class_descriptor, resolve_utf8};
use super::scan::{ClassScan, scan_jar};
use crate::error::Result;

pub(super) fn mixins_impl<R: Read + Seek>(
    manager: &mut ZipManager<R>,
    prefilter: bool,
) -> Result<ClassScan<MixinEntry>> {
    let needles: &[&[u8]] = if prefilter { &MIXIN_NEEDLES } else { &[] };

    scan_jar(
        manager,
        "",
        needles,
        &mut parse_full_class,
        &mut extract_mixin_targets,
    )
}

fn extract_mixin_targets(cf: &ClassFile, class_name: &str) -> Vec<MixinEntry> {
    let mixin_class = mixin_class_name(class_name);

    class_mixin_targets(cf)
        .into_iter()
        .map(|target| MixinEntry {
            mixin_class: mixin_class.clone(),
            target,
        })
        .collect()
}

/// Turn an entry label into the internal name of its class.
///
/// The entry keeps its `<jar>!/` prefix for classes from embedded JARs, but the
/// `.class` suffix belongs to the archive, not to the class name.
fn mixin_class_name(label: &str) -> String {
    label.strip_suffix(".class").unwrap_or(label).to_owned()
}

fn class_mixin_targets(cf: &ClassFile) -> Vec<String> {
    let mut targets = Vec::new();

    for attr in &cf.attributes {
        let parsed = parse_specialized_attribute(attr, &cf.constant_pool);
        let (ParsedAttribute::RuntimeVisibleAnnotations(ref anns)
        | ParsedAttribute::RuntimeInvisibleAnnotations(ref anns)) = parsed
        else {
            continue;
        };

        for ann in &anns.annotations {
            let Some(ann_type) = resolve_utf8(&cf.constant_pool, ann.type_index) else {
                continue;
            };

            if !is_mixin_annotation(&ann_type) {
                continue;
            }

            for (name_idx, value) in &ann.element_value_pairs {
                let Some(elem_name) = resolve_utf8(&cf.constant_pool, *name_idx) else {
                    continue;
                };

                if elem_name == "value" || elem_name == "targets" {
                    collect_mixin_targets(&cf.constant_pool, value, &mut targets);
                }
            }
        }
    }

    targets
}

fn collect_mixin_targets(
    cp: &[ConstantPoolEntry],
    value: &ElementValue,
    targets: &mut Vec<String>,
) {
    match value {
        ElementValue::Class { class_info_index } => {
            if let Some(target) = resolve_class_descriptor(cp, *class_info_index)
                && !targets.contains(&target)
            {
                targets.push(target);
            }
        }
        ElementValue::String { const_value_index } => {
            if let Some(target) = resolve_utf8(cp, *const_value_index)
                && !targets.contains(&target)
            {
                targets.push(target);
            }
        }
        ElementValue::Array { values } => {
            for value in values {
                collect_mixin_targets(cp, value, targets);
            }
        }
        _ => {}
    }
}

pub(super) fn mixin_injections_impl<R: Read + Seek>(
    manager: &mut ZipManager<R>,
    prefilter: bool,
) -> Result<ClassScan<MixinInjection>> {
    let needles: &[&[u8]] = if prefilter { &MIXIN_NEEDLES } else { &[] };

    scan_jar(
        manager,
        "",
        needles,
        &mut parse_full_class,
        &mut extract_mixin_injections,
    )
}

fn extract_mixin_injections(cf: &ClassFile, class_name: &str) -> Vec<MixinInjection> {
    let targets = class_mixin_targets(cf);
    if targets.is_empty() {
        return Vec::new();
    }

    let mut injections = Vec::new();
    let mixin_class = mixin_class_name(class_name);

    for method in &cf.methods {
        let Some(method_name) = resolve_utf8(&cf.constant_pool, method.name_index) else {
            continue;
        };

        for attr in &method.attributes {
            let parsed = parse_specialized_attribute(attr, &cf.constant_pool);
            let (ParsedAttribute::RuntimeVisibleAnnotations(ref anns)
            | ParsedAttribute::RuntimeInvisibleAnnotations(ref anns)) = parsed
            else {
                continue;
            };

            for ann in &anns.annotations {
                let Some(ann_type) = resolve_utf8(&cf.constant_pool, ann.type_index) else {
                    continue;
                };
                let Some(annotation) = injection_annotation(&ann_type) else {
                    continue;
                };

                let methods = if annotation == "Overwrite" {
                    vec![normalize_method(&method_name)]
                } else {
                    injection_methods(ann, &cf.constant_pool)
                };
                if methods.is_empty() {
                    continue;
                }

                let at = injection_point(ann, &cf.constant_pool);

                for target in &targets {
                    for method in &methods {
                        injections.push(MixinInjection {
                            mixin_class: mixin_class.clone(),
                            target: target.clone(),
                            annotation: annotation.to_owned(),
                            method: method.clone(),
                            at: at.clone(),
                        });
                    }
                }
            }
        }
    }

    injections
}

fn is_mixin_annotation(descriptor: &str) -> bool {
    descriptor == "Lorg/spongepowered/asm/mixin/Mixin;"
}

/// Method-level annotations that inject code into a target method.
fn injection_annotation(descriptor: &str) -> Option<&'static str> {
    match descriptor {
        "Lorg/spongepowered/asm/mixin/injection/Inject;" => Some("Inject"),
        "Lorg/spongepowered/asm/mixin/injection/Redirect;" => Some("Redirect"),
        "Lorg/spongepowered/asm/mixin/injection/ModifyArg;" => Some("ModifyArg"),
        "Lorg/spongepowered/asm/mixin/injection/ModifyArgs;" => Some("ModifyArgs"),
        "Lorg/spongepowered/asm/mixin/injection/ModifyVariable;" => Some("ModifyVariable"),
        "Lorg/spongepowered/asm/mixin/injection/ModifyConstant;" => Some("ModifyConstant"),
        "Lorg/spongepowered/asm/mixin/Overwrite;" => Some("Overwrite"),
        "Lcom/llamalad7/mixinextras/injector/WrapOperation;" => Some("WrapOperation"),
        "Lcom/llamalad7/mixinextras/injector/WrapWithCondition;" => Some("WrapWithCondition"),
        "Lcom/llamalad7/mixinextras/injector/ModifyReturnValue;" => Some("ModifyReturnValue"),
        "Lcom/llamalad7/mixinextras/injector/ModifyExpressionValue;" => {
            Some("ModifyExpressionValue")
        }
        _ => None,
    }
}

/// Annotation element named `name`, resolved through the constant pool.
fn annotation_element<'a>(
    annotation: &'a Annotation,
    cp: &[ConstantPoolEntry],
    name: &str,
) -> Option<&'a ElementValue> {
    annotation
        .element_value_pairs
        .iter()
        .find(|(name_index, _)| resolve_utf8(cp, *name_index).as_deref() == Some(name))
        .map(|(_, value)| value)
}

fn injection_methods(annotation: &Annotation, cp: &[ConstantPoolEntry]) -> Vec<String> {
    let Some(value) = annotation_element(annotation, cp, "method") else {
        return Vec::new();
    };

    let mut methods = Vec::new();
    collect_method_strings(cp, value, &mut methods);
    methods.retain(|method| !method.is_empty());
    methods.sort_unstable();
    methods.dedup();
    methods
}

fn collect_method_strings(
    cp: &[ConstantPoolEntry],
    value: &ElementValue,
    methods: &mut Vec<String>,
) {
    match value {
        ElementValue::String { const_value_index } => {
            if let Some(method) = resolve_utf8(cp, *const_value_index) {
                methods.push(normalize_method(&method));
            }
        }
        ElementValue::Array { values } => {
            for value in values {
                collect_method_strings(cp, value, methods);
            }
        }
        _ => {}
    }
}

/// Drop a descriptor so `tick` and `tick(Lnet/minecraft/world/level/Level;)V`
/// compare equal across mods.
fn normalize_method(method: &str) -> String {
    method
        .split(['(', ' '])
        .next()
        .unwrap_or(method)
        .trim()
        .to_owned()
}

fn injection_point(annotation: &Annotation, cp: &[ConstantPoolEntry]) -> Option<String> {
    let value = annotation_element(annotation, cp, "at")?;
    let mut points = Vec::new();
    collect_injection_points(cp, value, &mut points);

    if points.is_empty() {
        None
    } else {
        Some(points.join(", "))
    }
}

fn collect_injection_points(
    cp: &[ConstantPoolEntry],
    value: &ElementValue,
    points: &mut Vec<String>,
) {
    match value {
        ElementValue::AnnotationType { annotation } => {
            let point = annotation_element(annotation, cp, "value").and_then(|value| {
                if let ElementValue::String { const_value_index } = value {
                    resolve_utf8(cp, *const_value_index)
                } else {
                    None
                }
            });
            let target = annotation_element(annotation, cp, "target").and_then(|value| {
                if let ElementValue::String { const_value_index } = value {
                    resolve_utf8(cp, *const_value_index)
                } else {
                    None
                }
            });

            match (point, target) {
                (Some(point), Some(target)) => points.push(format!("{point} {target}")),
                (Some(point), None) => points.push(point),
                (None, Some(target)) => points.push(target),
                (None, None) => {}
            }
        }
        ElementValue::Array { values } => {
            for value in values {
                collect_injection_points(cp, value, points);
            }
        }
        _ => {}
    }
}

/// Annotation descriptor that starts every Sponge mixin class.
const MIXIN_NEEDLES: [&[u8]; 1] = [b"Lorg/spongepowered/asm/mixin/Mixin;"];

#[cfg(test)]
#[cfg(test)]
mod tests {
    use super::mixin_class_name;

    #[test]
    fn mixin_class_name_drops_the_entry_suffix() {
        assert_eq!(mixin_class_name("a/B.class"), "a/B");
        assert_eq!(mixin_class_name("a.jar!/a/B.class"), "a.jar!/a/B");
    }
}
