# Serveur DBB

Le serveur garde les fiches de chaque compte dans PostgreSQL et les synchronise entre
les ordinateurs. Il tourne dans Docker, derrière nginx qui s'occupe du HTTPS, et
n'écoute qu'en local (`127.0.0.1:14080`).

Ce résumé s'adresse à qui connaît déjà Docker et nginx. Le guide complet, d'un serveur vide aux
ordinateurs connectés, est [sur le site](https://thomasdlv0.github.io/dbb-rs/fr/serveur.html).

| Fichier | Rôle |
| --- | --- |
| `compose.yaml` | le serveur, sa base PostgreSQL et la sauvegarde quotidienne |
| `nginx-dbb.conf` | le site nginx (HTTP pour Let's Encrypt, puis HTTPS) |
| `deploy.sh` | mise à jour du serveur vers une version publiée |

## Première installation

Sur le serveur, avec Docker, nginx et certbot déjà en place, et un enregistrement DNS
`A` de l'adresse choisie vers le serveur :

```bash
sudo mkdir -p /srv/dbb/releases /srv/dbb/backups /var/www/dbb-acme
sudo chown debian:debian /srv/dbb
cp compose.yaml deploy.sh /srv/dbb/
cd /srv/dbb
VERSION=v0.5.4   # la dernière version publiée
printf 'POSTGRES_PASSWORD=%s\nDBB_IMAGE=dbb-server:%s\n' "$(openssl rand -hex 24)" "$VERSION" > .env
chmod 600 .env
./deploy.sh "$VERSION"
```

Puis le site nginx : copier `nginx-dbb.conf` dans `/etc/nginx/sites-available/dbb` en
remplaçant `dbb.exemple.fr` par l'adresse du serveur, n'activer d'abord que le bloc
HTTP (port 80), obtenir le certificat, puis ajouter le bloc HTTPS. À chaque étape,
`sudo nginx -t` avant `sudo systemctl reload nginx` :

```bash
sudo ln -s /etc/nginx/sites-available/dbb /etc/nginx/sites-enabled/dbb
sudo certbot certonly --webroot -w /var/www/dbb-acme -d dbb.exemple.fr \
  --deploy-hook "systemctl reload nginx"
```

Sans ce `--deploy-hook`, nginx garde l'ancien certificat après un renouvellement, jusqu'à son
prochain rechargement.

## Comptes

Personne ne peut s'inscrire seul : l'administrateur crée les comptes.

```bash
cd /srv/dbb
docker compose exec server dbb-server user add thomas      # mot de passe demandé deux fois
docker compose exec server dbb-server user list
docker compose exec server dbb-server user passwd thomas   # déconnecte ses ordinateurs
docker compose exec server dbb-server user delete thomas --yes
```

Ensuite, dans DBB : Réglages → Synchro, avec l'adresse du serveur,
l'identifiant et le mot de passe.

## Mettre à jour

Une fois une version publiée sur GitHub (tag `vX.Y.Z`) :

```bash
/srv/dbb/deploy.sh vX.Y.Z
```

## Sauvegardes

Les fichiers joints aux fiches (sources) sont dans `data/files`, un dossier par compte :
30 Mo au plus par fichier et 5 Go par compte. Pour changer cette limite, mets `DBB_QUOTA_MB`
dans un `compose.override.yaml` à côté : `deploy.sh` remplace `compose.yaml`, pas lui. Le service `backup` en garde chaque jour une copie dans `data/snapshots`, faite de
liens vers les mêmes fichiers : elle ne prend de place que pour ce qui a été supprimé depuis.

Il écrit aussi chaque jour `backups/dbb-AAAA-MM-JJ.sql.gz` et garde les 14 derniers jours. Pour restaurer dans une base vide :

```bash
gunzip -c backups/dbb-2026-12-15.sql.gz | docker compose exec -T db psql -U dbb -d dbb
```
