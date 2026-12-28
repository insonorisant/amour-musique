# Amour Metter Music

Lecteur musical Windows local avec bibliothèque, favoris et playlists.

## Compilation Windows avec GitHub Actions
1. Crée un dépôt GitHub.
2. Envoie tout le contenu de ce dossier à la racine du dépôt, y compris `.github`.
3. Ouvre l'onglet Actions et lance « Build Amour Metter Music (Windows) ».
4. Télécharge l'artefact `amour-metter-music-windows`.

Rust n'a pas besoin d'être installé sur ton PC : GitHub Actions le configure sur son runner Windows.

## Fonctionnalités
- Import de fichiers audio et de dossiers.
- Lecture, pause, arrêt et volume.
- Titres likés.
- Création de playlists et ajout de morceaux.
- Sauvegarde locale de la bibliothèque et des playlists.

Les chemins des fichiers sont enregistrés sur le PC. Si tu déplaces ou supprimes un fichier audio, il faudra le réimporter depuis son nouvel emplacement.
