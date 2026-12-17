//! Reading a description [G601]: the format and version first, by name; then the format's schema;
//! then every name against its rule [G1072], before anything is rendered; then the model; then
//! the context against the SDK's own pins, which are the context of the common schema's
//! description the SDK ships (`logos_sdk::COMMON_DESCRIPTION`).

use crate::model::{Context, Description};
use crate::{reader, rules};
use logos_sdk::cbor::{self, DecodeOptions, Value};

/// The format this renderer reads.
pub const FORMAT: &str = "logos-binding-description";
/// [G601] The one format version this renderer accepts until version 1 freezes.
pub const VERSION: u64 = 1;

/// The model of a description, refused unless it is format version 1 under the SDK's pins.
pub fn read(bytes: &[u8]) -> Result<Description, String> {
    let d = read_unpinned(bytes)?;
    let pins = pins()?;
    check_context(&d.context, &pins)?;
    Ok(d)
}

/// The model, before its context is checked.
pub(crate) fn read_unpinned(bytes: &[u8]) -> Result<Description, String> {
    let v = cbor::decode(bytes, &DecodeOptions::STRICT)
        .map_err(|e| format!("not Logos deterministic CBOR: {e}"))?;
    check_version(&v)?;
    let d = reader::decode(&v)?;
    rules::check(&d).map_err(|r| r.to_string())?;
    reader::model(d)
}

/// [G601] `format` and `version` before anything else: another version is refused by name.
pub fn check_version(v: &Value) -> Result<(), String> {
    match v.get("format").and_then(Value::as_str) {
        Some(FORMAT) => {}
        Some(f) => return Err(format!("not a binding description: its format is {f:?}")),
        None => return Err("not a binding description: no format".into()),
    }
    match v.get("version").and_then(Value::as_u64) {
        Some(VERSION) => Ok(()),
        Some(n) => Err(format!(
            "description format version {n}: this renderer reads version {VERSION} only"
        )),
        None => Err("the description has no format version".into()),
    }
}

/// The SDK's pins: the context of the common schema's description it ships.
pub fn pins() -> Result<Context, String> {
    let common = read_unpinned(logos_sdk::COMMON_DESCRIPTION)
        .map_err(|e| format!("the SDK's common description: {e}"))?;
    Ok(common.context)
}

/// The description's context is the SDK's, field for field. A refusal names each field that
/// differs by its path in the format, as the reader's rules do (G1072).
pub fn check_context(c: &Context, pins: &Context) -> Result<(), String> {
    let mut wrong = Vec::new();
    let mut text = |field: &str, is: &str, pin: &str| {
        if is != pin {
            wrong.push(format!("context.{field} is {}, not the SDK's {pin:?}", rules::shown(is)));
        }
    };
    text("spec_revision", &c.spec_revision, &pins.spec_revision);
    text("commitment_model", &c.commitment_model, &pins.commitment_model);
    text("hash_profile", &c.hash_profile, &pins.hash_profile);
    text("hash_suite", &c.hash_suite, &pins.hash_suite);
    if c.common_root != pins.common_root {
        wrong.push("context.common_root is another common schema root".into());
    }
    if c.c_mapping_revision != pins.c_mapping_revision {
        wrong.push(format!(
            "context.c_mapping_revision is {}, not the SDK's {}",
            c.c_mapping_revision, pins.c_mapping_revision
        ));
    }
    if wrong.is_empty() {
        Ok(())
    } else {
        Err(format!("described under other pins: {}", wrong.join("; ")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use logos_sdk::cbor::encode;

    const COMMON: &[u8] = logos_sdk::COMMON_DESCRIPTION;

    fn with_version(n: u64) -> Vec<u8> {
        let mut v = cbor::decode(logos_sdk::COMMON_DESCRIPTION, &DecodeOptions::STRICT).unwrap();
        if let Value::Map(entries) = &mut v {
            for (k, x) in entries.iter_mut() {
                if k.as_str() == Some("version") {
                    *x = Value::Uint(n);
                }
            }
        }
        encode(&v).unwrap()
    }

    #[test]
    fn the_common_description_reads() {
        let d = read(logos_sdk::COMMON_DESCRIPTION).unwrap();
        assert_eq!(d.c.stem, "logos");
        assert_eq!(d.context.c_mapping_revision, logos_sdk::abi::LOGOS_C_MAPPING_REVISION);
        assert_eq!(d.context.commitment_model, logos_sdk::abi::LOGOS_C_CONTEXT_MODEL);
        assert_eq!(d.context.hash_profile, logos_sdk::abi::LOGOS_C_CONTEXT_PROFILE);
        assert_eq!(d.context.hash_suite, logos_sdk::abi::LOGOS_C_CONTEXT_SUITE);
    }

    #[test]
    fn another_version_is_refused_by_name() {
        assert!(read(&with_version(1)).is_ok());
        let e = read(&with_version(2)).unwrap_err();
        assert_eq!(e, "description format version 2: this renderer reads version 1 only");
    }

    /// [G1072] Every description `describe` wrote passes the reader, its names included: the
    /// SDK's common description, and each `.lcnbd` in the directory `LOGOS_SDK_DESCRIPTIONS`
    /// names (the flake sets it to the packaged descriptions).
    #[test]
    fn every_description_reads() {
        let mut files = vec![("the SDK's common description".to_owned(), COMMON.to_vec())];
        if let Some(dir) = std::env::var_os("LOGOS_SDK_DESCRIPTIONS") {
            for e in std::fs::read_dir(&dir).unwrap() {
                let p = e.unwrap().path();
                if p.extension().is_some_and(|x| x == "lcnbd") {
                    files.push((p.display().to_string(), std::fs::read(&p).unwrap()));
                }
            }
            assert!(files.len() > 1, "no description in {dir:?}");
        }
        let refused: Vec<String> = files
            .iter()
            .filter_map(|(name, bytes)| read_unpinned(bytes).err().map(|e| format!("{name}: {e}")))
            .collect();
        assert!(refused.is_empty(), "{}", refused.join("\n"));
        eprintln!("{} descriptions read", files.len());
    }

    #[test]
    fn other_pins_are_refused() {
        let mut c = pins().unwrap();
        c.common_root[0] ^= 1;
        let e = check_context(&c, &pins().unwrap()).unwrap_err();
        assert_eq!(
            e,
            "described under other pins: context.common_root is another common schema root"
        );
        c.hash_suite = "a\nb".into();
        c.c_mapping_revision += 1;
        let e = check_context(&c, &pins().unwrap()).unwrap_err();
        assert!(e.contains(": context.hash_suite is \"a\\nb\", not the SDK's \""), "{e}");
        assert!(e.contains("; context.c_mapping_revision is "), "{e}");
        assert!(!e.contains('\n'), "{e}");
    }

    /// [G1072] Common's refused-name fixtures, in the directory `LOGOS_SDK_BAD_NAMES` names (the
    /// flake sets it to logos-sdk-common's `testing/generated/bad_names`): each is a description
    /// `describe` wrote with one text changed, and its roots computed again. The reader refuses
    /// each, and names the field `bad_names.tsv` gives for it.
    #[test]
    fn commons_bad_names_are_refused_by_their_fields() {
        let Some(dir) = std::env::var_os("LOGOS_SDK_BAD_NAMES") else {
            // The flake sets both: a run that reads the packaged descriptions reads these too.
            let packaged = std::env::var_os("LOGOS_SDK_DESCRIPTIONS");
            assert!(packaged.is_none(), "LOGOS_SDK_DESCRIPTIONS is set, LOGOS_SDK_BAD_NAMES not");
            return;
        };
        let dir = std::path::Path::new(&dir);
        let manifest = std::fs::read_to_string(dir.join("bad_names.tsv")).unwrap();
        let mut listed = Vec::new();
        for line in manifest.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
            let fields: Vec<&str> = line.split('\t').collect();
            let [file, _rule, field] = fields[..] else {
                panic!("not file, rule and field: {line:?}");
            };
            let e = read(&std::fs::read(dir.join(file)).unwrap()).expect_err(file);
            let named = format!("{field} is ");
            assert!(
                e.starts_with(&named) || e.contains(&format!(": {named}")),
                "{file} is refused, but not for {field}: {e}"
            );
            assert!(!e.contains('\n'), "{file}: {e}");
            listed.push(file.to_owned());
        }
        let mut files: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .filter(|f| f.ends_with(".lcnbd"))
            .collect();
        files.sort();
        listed.sort();
        assert_eq!(files, listed, "bad_names.tsv lists each fixture");
        assert!(!listed.is_empty(), "no fixture in {dir:?}");
        eprintln!("{} fixtures refused", listed.len());
    }
}
