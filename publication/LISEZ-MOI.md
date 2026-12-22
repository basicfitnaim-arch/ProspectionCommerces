# Adresses par défaut

`services.json` change l'adresse d'un service sans publier de nouvelle version de l'app (OSM-3). Une adresse vide garde celle de l'app.

1. Augmenter `numero` : l'app ignore un numéro qu'elle connaît déjà.
2. Signer le fichier avec la clé des mises à jour : `tauri signer sign publication/services.json`.
3. Remplacer `services.json` et `services.json.sig` dans la dernière version publiée sur GitHub.

L'app lit ces fichiers quand l'utilisateur cherche une mise à jour. Une adresse choisie dans les Réglages reste prioritaire.
