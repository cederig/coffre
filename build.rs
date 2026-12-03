//! Sous Windows, intègre l'icône et les informations de version dans l'exécutable.

fn main() {
    println!("cargo:rerun-if-changed=assets/app.coffre.Coffre.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut resource = winresource::WindowsResource::new();
        resource
            .set_icon("assets/app.coffre.Coffre.ico")
            .set("ProductName", "Coffre")
            .set("FileDescription", "Coffre — gestionnaire de mots de passe");
        resource.compile().expect("compilation des ressources Windows");
    }
}
