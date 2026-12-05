fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=void-eye.rc");
        println!("cargo:rerun-if-changed=assets/void-eye.ico");
        embed_resource::compile("void-eye.rc", embed_resource::NONE)
            .manifest_required()
            .expect("could not embed the Void Eye icon");
    }
}
