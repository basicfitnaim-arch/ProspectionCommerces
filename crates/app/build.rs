fn main() {
    // Dépôt des versions, posé par GitHub Actions. Sans lui, l'app n'a pas d'adresse de mise à jour.
    println!("cargo::rerun-if-env-changed=PROSPECTION_DEPOT");
    tauri_build::build();
}
