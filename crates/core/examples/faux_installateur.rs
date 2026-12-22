//! Remplace l'installateur dans l'essai de mise à jour : note seulement qu'il a été lancé.

fn main() {
    if let Some(marque) = std::env::var_os("PROSPECTION_MARQUE") {
        let _ = std::fs::write(marque, std::env::args().skip(1).collect::<Vec<_>>().join(" "));
    }
}
