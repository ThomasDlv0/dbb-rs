# LifeOS ← DBB · Récupérer les fiches d'un serveur DBB

Ce document s'adresse à l'assistant qui développe **LifeOS**. Il décrit comment LifeOS se connecte au serveur DBB d'une personne, puis récupère ses fiches et les garde à jour.

**DBB** est une app de prise de notes personnelle. Ses notes s'appellent des « fiches » : problème → solution, notes de cours, commandes. Chaque personne a son propre serveur DBB, qui synchronise ses fiches entre ses ordinateurs. LifeOS se connecte à ce serveur comme un ordinateur de plus :

- l'adresse du serveur, l'identifiant et le mot de passe DBB sont saisis dans LifeOS ;
- LifeOS reçoit en échange un jeton de connexion ;
- LifeOS l'utilise pour récupérer les fiches.

Côté DBB, il n'y a rien à changer : l'API décrite ici existe déjà.

Les fiches arrivent dans LifeOS (par exemple dans **Notes → DBB**). LifeOS suit ensuite leurs modifications et leurs suppressions.

## En bref

| Étape | Requête | Quand |
| --- | --- | --- |
| 1. Vérifier l'adresse | `GET {serveur}/api/v1/info` | Quand on saisit l'adresse |
| 2. Se connecter | `POST {serveur}/api/v1/login` | Une seule fois. On garde le jeton. |
| 3. Récupérer les fiches | `POST {serveur}/api/v1/sync` | Au départ, puis toutes les 5 minutes et sur demande |
| 4. Se déconnecter | `POST {serveur}/api/v1/logout` | Quand on retire la connexion |

`{serveur}` est l'adresse saisie dans LifeOS, par exemple `https://dbb.exemple.fr`.

## Règles générales

- **Depuis le serveur de LifeOS uniquement.** Le serveur DBB n'accepte pas les appels d'un navigateur : il ne répond pas aux requêtes CORS. Le jeton doit de toute façon rester côté serveur. N'appelle jamais l'API DBB depuis le JavaScript de la page.
- **HTTPS obligatoire.** Refuse une adresse en `http://`. Normalise l'adresse saisie :
  - retire les espaces et la barre finale ;
  - ajoute `https://` si le schéma manque.
- **JSON en UTF-8**, avec l'en-tête `Content-Type: application/json` pour les `POST`.
- **Dates** : nombres entiers, en millisecondes depuis le 1er janvier 1970 (UTC).
- **Erreurs** : le corps est en général `{"error": "message lisible, en français"}`, qui peut être montré tel quel à la personne. Une requête mal formée fait exception : JSON invalide, champ manquant ou en-tête `Content-Type` absent. Elle reçoit `400`, `415` ou `422`, avec un message technique en anglais, en texte brut.
- **Délai** : 30 secondes au plus par requête.
- **Secrets** :
  - ne stocke jamais le mot de passe DBB ;
  - stocke le jeton chiffré, côté serveur, rattaché au compte LifeOS de la personne ;
  - ne mets jamais le jeton, le mot de passe ni le contenu des fiches dans les journaux.

## 1. Vérifier l'adresse

```http
GET /api/v1/info HTTP/1.1
Host: dbb.exemple.fr
```

Réponse `200` :

```json
{ "name": "dbb", "version": "0.4.4", "api": 1 }
```

- `name` doit valoir `"dbb"` ; sinon, ce n'est pas un serveur DBB.
- `api` doit valoir `1`. Sinon, la version du protocole n'est pas celle décrite ici : affiche « Serveur DBB incompatible ».
- `version` est la version du serveur, pour information.

## 2. Se connecter

```http
POST /api/v1/login HTTP/1.1
Host: dbb.exemple.fr
Content-Type: application/json

{ "username": "thomas", "password": "…", "device": "LifeOS" }
```

| Champ | Format |
| --- | --- |
| `username` | Identifiant DBB. 2 à 32 caractères ; le serveur l'accepte en majuscules comme en minuscules. |
| `password` | Mot de passe DBB, transmis tel quel puis oublié. |
| `device` | Nom de la connexion, visible côté DBB. Mets `"LifeOS"`. 100 caractères au plus. |

| HTTP | Sens | Traitement |
| --- | --- | --- |
| 200 | Connecté | `{"token": "dbb_…", "username": "thomas"}`. Garde `token` (chiffré) et `username`. |
| 401 | Identifiant ou mot de passe incorrect | Affiche le message `error`. |
| 429 | Trop d'essais ratés (10 en 15 minutes, par adresse IP et par compte) | Demande d'attendre un quart d'heure. |
| 400 | Requête mal formée | Vérifie le JSON. |

Le jeton commence par `dbb_`, suivi de 64 caractères hexadécimaux. Il reste valable jusqu'à l'un de ces trois événements :

- une déconnexion avec `logout` ;
- un changement de mot de passe DBB ;
- la suppression de la connexion sur le serveur DBB.

Ne te reconnecte pas à chaque synchronisation : chaque `login` crée une nouvelle connexion « LifeOS » sur le serveur.

## 3. Récupérer les fiches

```http
POST /api/v1/sync HTTP/1.1
Host: dbb.exemple.fr
Authorization: Bearer dbb_…
Content-Type: application/json

{ "since": 0, "changes": [] }
```

- `since` : le **curseur** gardé du dernier échange. Vaut `0` la première fois.
- `changes` : les fiches à envoyer à DBB. Pour seulement lire, envoie une liste vide ; pour écrire aussi, voir le § 6.

Réponse `200` :

```json
{
  "entries": [
    {
      "id": "01936f2e-6c1a-7c3e-9b5a-2f4d8e1a0c77",
      "kind": "fix",
      "title": "nginx : port 80 déjà utilisé",
      "body": "## Problème\n\n```\nbind() to 0.0.0.0:80 failed (98: Address already in use)\n```\n\n## Solution\n\n```bash\nsudo lsof -i :80\n```",
      "tags": ["nginx", "linux"],
      "created_at": 1765896000000,
      "updated_at": 1765899600000,
      "deleted_at": null
    }
  ],
  "cursor": 42,
  "has_more": false
}
```

### Une fiche (`entries[]`)

| Champ | Format |
| --- | --- |
| `id` | Identifiant stable de la fiche (UUID, 1 à 64 caractères `A-Z a-z 0-9 -`). Sert de clé pour retrouver la note correspondante dans LifeOS. |
| `kind` | Type de fiche : `"fix"` (Problème → solution), `"note"` (Note de cours) ou `"snippet"` (Commande). |
| `title` | Titre, 500 caractères au plus. Peut être vide. |
| `body` | Contenu en **Markdown** : titres `##`, listes, `code`, blocs de code avec langage. 1 000 000 de caractères au plus. |
| `tags` | Liste de mots-clés (50 au plus), en minuscules, sans `#` ni espaces. Le serveur les normalise ainsi. |
| `created_at` | Date de création (ms). |
| `updated_at` | Date de la dernière modification (ms). |
| `deleted_at` | `null`, ou la date de suppression (ms). Dans ce cas, la fiche a été supprimée dans DBB. |

### L'algorithme

1. Lis le curseur enregistré pour cette connexion. Il vaut `0` s'il n'y en a pas.
2. Envoie `{"since": curseur, "changes": []}`.
3. Traite chaque fiche reçue, dans l'ordre :
   - si `deleted_at` n'est pas `null`, supprime (ou archive) la note LifeOS qui porte cet `id` ;
   - sinon, crée la note si cet `id` est inconnu, ou mets-la à jour s'il existe : titre, contenu, type, tags et dates.
4. Enregistre `cursor` comme nouveau curseur, dans la même transaction que les notes.
5. Si `has_more` vaut `true`, recommence tout de suite à l'étape 2. Les fiches arrivent par lots de 200.
6. Sinon, c'est fini. Programme le prochain échange, par exemple dans 5 minutes, et ajoute un bouton « Synchroniser maintenant ».

Points importants :

- **Rends chaque fiche idempotente, avec un upsert sur l'`id`.** Une même fiche peut revenir plusieurs fois : si le serveur DBB est restauré depuis une sauvegarde, il renvoie tout depuis le début. Ce n'est pas une erreur.
- **Ne déduis rien de l'ordre des `id`.** Seul l'ordre des réponses compte.
- **Une fiche peut revenir plusieurs fois avec des contenus différents.** Garde toujours la dernière reçue.
- **Une fiche supprimée peut arriver alors que LifeOS ne l'a jamais reçue.** Ignore-la simplement.

Pour ranger les fiches dans LifeOS :

| DBB | LifeOS |
| --- | --- |
| `id` | Identifiant externe de la note, unique par connexion DBB |
| `title` | Titre. S'il est vide, déduis-le du contenu. |
| `body` | Contenu, en Markdown |
| `kind` | Étiquette : « Problème → solution », « Note de cours » ou « Commande » |
| `tags` | Tags |
| `created_at`, `updated_at` | Dates de la note |

## 4. Erreurs et reprises

| HTTP | Sens | Traitement |
| --- | --- | --- |
| 401 | Jeton refusé : déconnecté de DBB, mot de passe changé ou connexion supprimée | Marque la connexion comme déconnectée et demande de se reconnecter (§ 2). Ne réessaie pas automatiquement. |
| 429 | Trop de requêtes | Réessaie dans 15 minutes. |
| 400, 415, 422 | Requête mal formée ou refusée | Corrige la requête. En lecture seule, cela n'arrive pas. Avec `changes` (§ 6), un `400` avec `error` signale une fiche invalide. Note le message sans le contenu des fiches. |
| 5xx, délai dépassé, coupure réseau | Serveur DBB injoignable ou surchargé | Réessaie avec le **même curseur**, avec un délai croissant : 30 s, 1 min, 2 min, 5 min, jusqu'à 30 min. |

Le curseur n'avance que lorsqu'un lot a été entièrement enregistré dans LifeOS. Après une erreur, on reprend donc au bon endroit, même après un redémarrage.

## 5. Se déconnecter

```http
POST /api/v1/logout HTTP/1.1
Host: dbb.exemple.fr
Authorization: Bearer dbb_…
```

Réponse `204` sans corps : le jeton ne marche plus. Efface ensuite le jeton et le curseur.

Demande à la personne si elle veut garder ou supprimer les notes déjà importées. Si elle se reconnecte plus tard, repars de `since: 0` : les fiches seront retrouvées par leur `id`, sans doublon.

## 6. Facultatif : envoyer des notes de LifeOS vers DBB

Le même échange permet d'écrire dans DBB : mets les fiches à créer, modifier ou supprimer dans `changes`. Elles apparaissent alors dans DBB, sur tous les ordinateurs de la personne. Commence par la lecture seule ; n'ajoute l'écriture que si on te la demande.

Chaque élément de `changes` a exactement la forme d'une fiche reçue (§ 3) :

- **Créer** : un nouvel `id`, un UUID v4 ou v7 généré par LifeOS. Mets `kind: "note"` sauf autre choix, `deleted_at: null`, et `created_at` = `updated_at` = maintenant.
- **Modifier** : l'`id` de la fiche, avec tous ses champs. `updated_at` = maintenant.
- **Supprimer** : l'`id` de la fiche, avec ses champs, et `deleted_at` = `updated_at` = maintenant.

Règles :

- 200 fiches au plus par requête. La requête entière fait au plus 32 Mo.
- Titre : 500 caractères au plus. Contenu : 1 000 000 au plus. Tags : 50 au plus, de 64 caractères chacun.
- **La modification la plus récente gagne, selon `updated_at`.** Une fiche envoyée avec un `updated_at` plus ancien que celui du serveur est ignorée. La version du serveur revient alors dans la réponse.
- La réponse contient aussi les fiches que LifeOS vient d'envoyer. C'est normal : traite-les comme les autres, par un upsert sur l'`id`.
- Une fiche invalide fait refuser toute la requête (`400`, avec le message dans `error`). Rien n'est alors enregistré.

## 7. Interface proposée dans LifeOS

- Ajoute dans les réglages une section **DBB** avec trois champs, puis un bouton **Se connecter** :
  - adresse du serveur DBB ;
  - identifiant ;
  - mot de passe.
- Une fois connecté, cette section affiche :
  - « Connecté à {serveur} en tant que {username} » ;
  - la date de la dernière synchronisation ;
  - le bouton **Synchroniser maintenant** ;
  - le bouton **Se déconnecter**.
- Les fiches importées vont dans **Notes → DBB**, avec leur type et leurs tags.
- Les erreurs du serveur DBB s'affichent en français, telles quelles (champ `error`).

## Exemples avec curl

```bash
curl https://dbb.exemple.fr/api/v1/info
```

```bash
curl -X POST https://dbb.exemple.fr/api/v1/login \
  -H 'Content-Type: application/json' \
  -d '{"username": "thomas", "password": "…", "device": "LifeOS"}'
```

```bash
curl -X POST https://dbb.exemple.fr/api/v1/sync \
  -H 'Authorization: Bearer dbb_…' \
  -H 'Content-Type: application/json' \
  -d '{"since": 0, "changes": []}'
```

Sans jeton valide, `sync` répond `401` :

```json
{ "error": "Cet ordinateur n'est plus connecté : reconnecte-toi dans les Réglages." }
```
