use std::{collections::BTreeMap, fs, path::PathBuf};

// Generate typed fields so removed keys and incomplete translations fail the build.
fn translations() {
    println!("cargo:rerun-if-changed=resources/locales");
    let read = |locale: &str| {
        let path = format!("resources/locales/{locale}.toml");
        let source = fs::read_to_string(&path).unwrap();
        toml::from_str::<BTreeMap<String, String>>(&source)
            .unwrap_or_else(|e| panic!("{path}: {e}"))
    };
    let english = read("en-GB");
    let mut code = String::from("pub struct Messages {\n");
    for key in english.keys() {
        code.push_str(&format!("pub {key}: &'static str,\n"));
    }
    code.push_str("}\n");
    for locale in [
        "en-GB", "de-DE", "zh-CN", "hi-IN", "es-ES", "fr-FR", "ar-SA",
    ] {
        let values = read(locale);
        assert!(
            english.keys().eq(values.keys()),
            "Mismatched keys in {locale}"
        );
        let id = locale.replace('-', "_").to_uppercase();
        code.push_str(&format!("static {id}: Messages = Messages {{\n"));
        for (key, value) in values {
            assert!(
                !value.trim().is_empty() && !value.contains('\0'),
                "{locale}: {key}"
            );
            assert_eq!(
                english[&key].matches("{}").count(),
                value.matches("{}").count(),
                "{locale}: {key}"
            );
            code.push_str(&format!("{key}: {value:?},\n"));
        }
        code.push_str("};\n");
    }
    fs::write(
        PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("messages.rs"),
        code,
    )
    .unwrap();
}

fn main() {
    translations();
    println!("cargo:rerun-if-changed=resources/icons/rustbuddy.ico");
    winresource::WindowsResource::new()
        .set_icon("resources/icons/rustbuddy.ico")
        .set("ProductName", "RustBuddy")
        .set("FileDescription", "RustBuddy")
        .set("OriginalFilename", "RustBuddy.exe")
        .compile()
        .expect("Windows resource compiler");
}
