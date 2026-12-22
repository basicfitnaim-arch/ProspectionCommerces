# Guide de Prospection commerces

L'app cherche les commerces d'une ville ou d'un quartier, regarde leur site et vous dit lesquels appeler en premier. Tout reste sur votre ordinateur. Elle marche sans compte, sans Notion et sans clé payante.

## 1. Installer

1. Ouvrez la page des versions du projet et téléchargez le fichier qui finit par `-setup.exe`.
2. Lancez-le. Il s'installe pour votre compte Windows, sans mot de passe d'administrateur.
3. Windows peut afficher « Windows a protégé votre ordinateur », car l'installateur n'est pas signé par un certificat payant. Cliquez sur « Informations complémentaires », puis sur « Exécuter quand même ».

**Sur Mac**, ouvrez le Terminal, collez `curl -fsSL https://apps.pansiot.com/prospection/installer-mac.sh | bash` et validez. L'app s'installe, puis s'ouvre. Pour l'enlever, utilisez « Tout effacer » dans les Réglages, puis mettez l'app à la corbeille.

Il faut Windows 10 ou 11, ou macOS 14.2 ou plus. Prévoyez 1 Go libre pour la première région.

## 2. Premier lancement

Un assistant s'ouvre, en six étapes. Une seule est obligatoire : votre ville, avec un contact pour OpenStreetMap. Les autres ont un bouton « Plus tard », et l'assistant se rouvre depuis Réglages, « L'app ».

Le contact est une adresse email ou une page web. OpenStreetMap est un service gratuit tenu par des bénévoles : il demande à pouvoir joindre quelqu'un si un programme l'utilise trop. Ce contact n'est envoyé qu'à lui.

### Votre première recherche

1. Écran **Recherche** : choisissez une ville, un quartier ou une adresse, puis vérifiez le lieu sur la carte.
2. Choisissez les types de commerces.
3. Cliquez sur « Voir l'aperçu ». Il compte les commerces avant de lancer quoi que ce soit. La première fois, l'app propose de télécharger les commerces de votre région et affiche la taille du fichier : 35 Mo pour la Corse, 536 Mo pour Rhône-Alpes. Vous pouvez l'arrêter et le reprendre. Les recherches suivantes n'ont plus besoin de ce fichier.
4. L'aperçu donne le nombre de commerces gardés et la durée de l'analyse. Cliquez sur « Lancer la recherche ».
5. Écran **Résultats** : les commerces à appeler en premier sont en haut. Cliquez sur une ligne pour ouvrir sa fiche.

Commencez par un quartier ou une petite ville.

## 3. Lire une fiche

Chaque constat est quelque chose que l'app a vu elle-même. Trois cas demandent un contrôle de votre part :

- **Site à vérifier.** OpenStreetMap n'indique pas de site, et l'app n'en a pas trouvé. Le commerce peut quand même en avoir un. Cherchez son nom sur le web, puis répondez « Confirmer : pas de site » ou « Ajouter son site ». Tant que vous n'avez pas répondu, l'app ne vous fait jamais dire qu'il n'a pas de site.
- **Site possible.** L'app a trouvé un site qui ressemble au sien, sans preuve sûre. Ouvrez-le, puis répondez « C'est le bon » ou « Ce n'est pas lui ».
- **Non vérifiable.** Le site a refusé l'app ou n'a pas répondu. Ouvrez-le avant d'en parler.

Après chaque contact, notez le résultat : pas de réponse, à rappeler, rendez-vous, intéressé, pas intéressé, ne plus contacter. Le statut et le rappel se règlent tout seuls. « Annuler », dans l'historique de la fiche, revient en arrière.

L'écran **Tableau de bord** commence par vos rendez-vous, puis montre vos appels, visites et emails, et les commerces à relancer. Il ne compte que ce que vous avez noté.

Pour ceux qu'on ne peut pas appeler, le bouton « Tournée terrain » de l'écran Résultats prépare une liste de visites par rue, à imprimer.

## 4. Obtenir les clés

Aucune n'est obligatoire. Elles se collent dans l'écran **Réglages**. Elles sont rangées dans le Gestionnaire d'identification de Windows ou le Trousseau du Mac, et ne sont plus jamais affichées. Après une mise à jour, le Mac peut demander le mot de passe de votre session pour les relire : choisissez « Toujours autoriser ».

### Email

Vous avez besoin du serveur SMTP, du port et du mot de passe. Votre fournisseur les donne dans son aide, à la page « SMTP ».

- **Gmail** refuse le mot de passe habituel. Activez la validation en deux étapes de votre compte Google, puis créez un mot de passe d'application sur [myaccount.google.com/apppasswords](https://myaccount.google.com/apppasswords). Serveur `smtp.gmail.com`, port 587.
- **Outlook.com et Hotmail** ne marchent pas avec l'app : Microsoft n'y accepte plus l'envoi par mot de passe. Utilisez une autre adresse d'envoi.

### Claude (facultatif, payant)

Sans clé, l'app remplit votre modèle d'email, que vous pouvez modifier. Avec une clé, Claude rédige chaque brouillon. L'usage est facturé par Anthropic sur votre compte. L'app affiche le coût estimé avant de commencer.

1. Créez un compte sur [platform.claude.com](https://platform.claude.com) et ajoutez du crédit.
2. Créez une clé à la page « API keys ». Elle commence par `sk-ant-`.
3. Collez-la dans Réglages, « Rédaction par Claude ». Le test vérifie la clé sans rien dépenser.

### Notion (facultatif)

Notion sert à partager le suivi. Sans lui, tout reste dans l'app. Dans Réglages, la clé s'appelle « Jeton d'intégration ».

1. Sur [notion.so/profile/integrations](https://www.notion.so/profile/integrations), créez une intégration interne. Son jeton commence par `ntn_`.
2. Dans Notion, ouvrez la page ou la base à utiliser, puis menu « ••• », « Connexions », et ajoutez votre intégration.
3. Dans Réglages, « Notion », collez le jeton, puis le lien de votre base. Si vous n'en avez pas, collez le lien d'une page : l'app y crée la base à la première synchronisation.
4. Écran **Notion** : choisissez tous les commerces ou seulement ceux filtrés dans Résultats, puis « Synchroniser les commerces ».

S'il manque des colonnes dans votre base, l'app s'arrête avant d'écrire et vous demande : les ajouter, ou continuer sans elles. Un statut ou une note que vous changez dans Notion est repris dans l'app. Une fiche supprimée dans Notion n'est recréée que si vous le demandez.

L'offre gratuite de Notion limite les espaces de deux membres et plus à 1 000 blocs. Chaque commerce envoyé en compte un.

### Google PageSpeed (facultatif)

Cette clé gratuite ajoute à une fiche la mesure de vitesse de Google. Elle se crée dans la console Google Cloud, en activant « PageSpeed Insights API ».

## 5. Envoyer des emails

L'écran **Emails** suit trois étapes : choisir, relire, envoyer.

L'app démarre en **mode test** : tous les emails arrivent à votre adresse de test. Désactivez-le seulement quand vous avez relu les textes reçus. L'app vous demande alors de taper ENVOYER.

Avant un envoi réel, il faut votre nom, votre entreprise et un moyen de contact. L'app les ajoute au bas de chaque email, avec l'origine de l'adresse et un lien pour ne plus recevoir de message.

- Chaque brouillon se relit, se corrige et se confirme avant de partir.
- L'app n'écrit pas deux fois au même commerce en moins de 30 jours, ni à un commerce client, pas intéressé ou à ne pas contacter.
- La limite est de 40 emails par jour et par adresse d'envoi, modifiable dans les Réglages. Elle ne compte pas ce que vous envoyez depuis un autre logiciel ou un autre ordinateur.
- L'app ne lit pas votre boîte de réception. Quand quelqu'un répond « STOP », ajoutez son adresse à la **liste d'exclusion** avant l'envoi suivant, à l'étape « Envoyer » ou dans les Réglages.

En France, la CNIL admet la prospection par email entre professionnels si le message a un rapport avec leur métier et s'ils peuvent refuser simplement. Vous êtes responsable de vos envois. Le [guide de la CNIL](https://www.cnil.fr/fr/la-prospection-commerciale-par-courrier-electronique-sms-mms-et-automate-dappel) donne les règles.

## 6. Mettre à jour l'app

À partir de la version 2.0.1, l'app cherche une nouvelle version à chaque démarrage et vous propose de l'installer. Rien ne s'installe sans votre accord. Vous pouvez couper cette recherche dans Réglages, « L'app », ou la lancer avec « Rechercher une mise à jour ». La version 2.0.0 ne sait pas le faire : installez la suivante à la main. L'app vérifie la signature du fichier avant de l'installer. Vos commerces, réglages et clés ne sont pas touchés.

## 7. Vos données

- Elles sont dans `%APPDATA%\org.prospectioncommerces.app`. L'app y garde aussi une sauvegarde par jour d'utilisation.
- Dans Réglages, « Données », le tableau « Qui reçoit quoi » liste les seuls services contactés, et quand.
- « Tout effacer », au même endroit, supprime la base, les sauvegardes, les réglages, le journal et les clés, puis ferme l'app. C'est définitif. Ce qui est dans Notion ne change pas.
- **Attention à la désinstallation.** Le désinstalleur montre une case pour supprimer aussi les données de l'app. Si vous la cochez, vos commerces, votre suivi, vos réglages et les sauvegardes sont effacés définitivement. Laissez-la vide si vous comptez réinstaller l'app.
- Cette case ne retire pas les clés du Gestionnaire d'identification de Windows. Pour tout enlever, utilisez « Tout effacer » avant de désinstaller.

## 8. En cas de problème

| Ce que vous voyez | Quoi faire |
|---|---|
| « Impossible de joindre le service de cartes » | Attendez une minute. OpenStreetMap accepte une demande par seconde pour tous les utilisateurs de l'app |
| Un téléchargement de région s'arrête | Relancez-le : il reprend où il en était |
| « La connexion internet de ce poste ne répond pas » | Vérifiez votre connexion, puis reprenez l'analyse. Aucun site n'est déclaré en panne à tort |
| Un email est « incertain » | La connexion a été coupée au moment de l'envoi. Regardez dans vos messages envoyés, puis répondez à la question de l'app |
| L'app ne démarre plus | Elle reprend d'elle-même la dernière sauvegarde. Si cela ne suffit pas, renommez son dossier de données : elle repart de zéro |

L'aide est publique, sans compte, sur la page du projet. Le diagnostic (Réglages, « Données ») reste sur votre ordinateur : lisez-le avant de le montrer à quelqu'un.
