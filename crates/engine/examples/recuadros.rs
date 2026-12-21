//! Writes the «Pruébalo en JeraSim» box of each page of the guides into docs/guias, one file
//! for each page: `cargo run -p jerasim-engine --example recuadros`.

fn main() -> std::io::Result<()> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/guias");
    for (page, html) in jerasim_engine::guide_boxes() {
        let file = root.join(&page);
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(&file, html)?;
        println!("{page}");
    }
    Ok(())
}
