fn main() {
    // include_dir! can't tell cargo about the files it embeds on stable.
    println!("cargo:rerun-if-changed=skills");
}
