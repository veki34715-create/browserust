use adblock::{
    Engine, FilterSet,
    lists::{ParseOptions, RuleTypes},
};
use flate2::{Compression, write::ZlibEncoder};
use std::{env, fs, io::Write, path::PathBuf};

fn pack(name: &str, data: &[u8]) {
    let path = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join(name);
    let mut file = fs::File::create(path).unwrap();
    // Size is generated alongside trusted build data, never read from a site.
    file.write_all(&u32::try_from(data.len()).unwrap().to_le_bytes())
        .unwrap();
    let mut output = ZlibEncoder::new(file, Compression::fast());
    output.write_all(data).unwrap();
    output.finish().unwrap();
}

fn compile_filters() {
    println!("cargo:rerun-if-changed=src/blocker/easylist.txt");
    let list = fs::read_to_string("src/blocker/easylist.txt").unwrap();

    // Precompile offline. Plain generic classes and IDs can be applied by the
    // CSS engine directly, including to newly inserted nodes. Avoid a DOM
    // scan or a JS-to-host messaging channel for every page mutation.
    let mut generic = String::new();
    let mut rest = String::new();
    for line in list.lines() {
        if let Some(selector) = line.strip_prefix("##")
            && selector.starts_with(['.', '#'])
            && selector
                .as_bytes()
                .get(1)
                .is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_')
            && selector[1..]
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
        {
            generic.push_str(selector);
            generic.push('\n');
        } else {
            rest.push_str(line);
            rest.push('\n');
        }
    }
    pack("generic.z", generic.as_bytes());
    let mut filters = FilterSet::new(false);
    filters.add_filter_list(rest, ParseOptions::default());
    let engine = Engine::new_with_filter_set(filters);
    pack("easylist.z", &engine.serialize());

    // WebKit accepts a declarative subset of network rules. Its exception
    // rules must follow their corresponding block rules.
    let mut network = FilterSet::new(true);
    network.add_filter_list(
        list,
        ParseOptions {
            rule_types: RuleTypes::NetworkOnly,
            ..Default::default()
        },
    );
    let (webkit, _) = network.into_content_blocking().expect("WebKit filters");
    pack("webkit.z", &serde_json::to_vec(&webkit).unwrap());
}

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=Cargo.toml");
    compile_filters();
    #[cfg(windows)]
    winresource::WindowsResource::new()
        .set_icon("assets/icon.ico")
        .compile()
        .unwrap();
}
