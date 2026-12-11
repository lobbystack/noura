// `sqlx::migrate!` embeds the migrations when the crate compiles, so a new
// or changed migration file must rebuild it.
fn main() {
    println!("cargo:rerun-if-changed=migrations");
}
