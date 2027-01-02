use super::*;

#[test]
fn every_current_codec_snippet_applies_once_and_is_idempotent() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let fixture = tempfile::tempdir().unwrap();
    let control = fixture.path();
    let api = control.join("crates/recite-compiler/src/compile/api.rs");
    fs::create_dir_all(api.parent().unwrap()).unwrap();
    fs::write(api, "pub fn messagepack(").unwrap();
    for (relative, _) in CODEC_CALLS {
        let file = control.join(relative);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::copy(root.join(relative), file).unwrap();
    }
    adapt(control).unwrap();
    adapt(control).unwrap();
}
