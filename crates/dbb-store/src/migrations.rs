//! Évolutions du schéma de la base locale.
//!
//! Chaque migration est appliquée une seule fois, dans l'ordre ; `PRAGMA user_version`
//! retient la dernière appliquée. Ne jamais modifier une migration déjà publiée :
//! en ajouter une nouvelle à la fin de la liste.

use rusqlite::Connection;

const MIGRATIONS: &[&str] = &[
    // 1 : fiches, index plein texte, réglages.
    r#"
    CREATE TABLE entries (
        pk          INTEGER PRIMARY KEY,
        id          TEXT    NOT NULL UNIQUE,
        kind        TEXT    NOT NULL,
        title       TEXT    NOT NULL,
        body        TEXT    NOT NULL,
        -- Tags normalisés, séparés par des espaces.
        tags        TEXT    NOT NULL DEFAULT '',
        created_at  INTEGER NOT NULL,
        updated_at  INTEGER NOT NULL,
        -- Suppression « douce » : la fiche reste pour que la suppression se synchronise.
        deleted_at  INTEGER,
        -- Synchronisation (étape 2) : 1 si la fiche a changé depuis le dernier envoi.
        dirty       INTEGER NOT NULL DEFAULT 1,
        -- Synchronisation (étape 2) : dernière révision connue côté serveur.
        server_rev  INTEGER
    );

    CREATE INDEX entries_by_update ON entries (updated_at DESC);

    -- Index plein texte. `remove_diacritics 2` : « probleme » trouve « problème ».
    CREATE VIRTUAL TABLE entries_fts USING fts5(
        title, body, tags,
        content = 'entries',
        content_rowid = 'pk',
        tokenize = 'unicode61 remove_diacritics 2'
    );

    CREATE TRIGGER entries_after_insert AFTER INSERT ON entries BEGIN
        INSERT INTO entries_fts (rowid, title, body, tags)
        VALUES (new.pk, new.title, new.body, new.tags);
    END;

    CREATE TRIGGER entries_after_delete AFTER DELETE ON entries BEGIN
        INSERT INTO entries_fts (entries_fts, rowid, title, body, tags)
        VALUES ('delete', old.pk, old.title, old.body, old.tags);
    END;

    CREATE TRIGGER entries_after_update AFTER UPDATE OF title, body, tags ON entries BEGIN
        INSERT INTO entries_fts (entries_fts, rowid, title, body, tags)
        VALUES ('delete', old.pk, old.title, old.body, old.tags);
        INSERT INTO entries_fts (rowid, title, body, tags)
        VALUES (new.pk, new.title, new.body, new.tags);
    END;

    CREATE TABLE settings (
        key   TEXT PRIMARY KEY,
        value TEXT NOT NULL
    );
    "#,
    // 2 : sources des fiches (fichiers joints). Les fichiers eux-mêmes sont à côté de la base.
    r#"
    CREATE TABLE sources (
        id          TEXT    PRIMARY KEY,
        entry_id    TEXT    NOT NULL,
        name        TEXT    NOT NULL,
        size        INTEGER NOT NULL,
        -- Empreinte SHA-256 du contenu.
        hash        TEXT    NOT NULL,
        created_at  INTEGER NOT NULL,
        updated_at  INTEGER NOT NULL,
        deleted_at  INTEGER,
        -- 1 si la source a changé depuis le dernier envoi au serveur.
        dirty       INTEGER NOT NULL DEFAULT 1,
        -- Le fichier présent sur cet ordinateur (jamais synchronisé) : l'empreinte et la date
        -- de ce qui y est écrit, pour remarquer qu'il a été modifié avec une autre app.
        file_hash   TEXT,
        file_mtime  INTEGER
    );

    CREATE INDEX sources_by_entry ON sources (entry_id);
    "#,
    // 3 : favoris. À part des fiches : mettre une étoile ne change pas leur date.
    r#"
    CREATE TABLE favorites (
        entry_id    TEXT    PRIMARY KEY,
        -- 0 si l'étoile a été retirée : la ligne reste pour que le retrait se synchronise.
        favorite    INTEGER NOT NULL,
        updated_at  INTEGER NOT NULL,
        -- 1 si l'étoile a changé depuis le dernier envoi au serveur.
        dirty       INTEGER NOT NULL DEFAULT 1
    );
    "#,
    // 4 : fiches consultées depuis la barre de recherche. Reste sur cet ordinateur.
    r#"
    CREATE TABLE consulted (
        entry_id      TEXT    PRIMARY KEY,
        consulted_at  INTEGER NOT NULL
    );
    "#,
];

/// Applique les migrations manquantes.
pub(crate) fn run(conn: &Connection) -> rusqlite::Result<()> {
    let applied: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    for (index, sql) in MIGRATIONS.iter().enumerate().skip(applied.max(0) as usize) {
        let tx = conn.unchecked_transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", (index + 1) as i64)?;
        tx.commit()?;
    }
    Ok(())
}
