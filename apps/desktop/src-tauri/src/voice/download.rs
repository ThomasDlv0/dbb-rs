//! Le téléchargement d'un gros fichier : il reprend où il s'était arrêté, même après avoir
//! quitté DBB, et un fichier abîmé ne sert jamais.
//!
//! Le fichier s'écrit à côté, sous un nom en `.part`. Il ne prend son vrai nom qu'une fois
//! complet et vérifié : un fichier qui porte le bon nom est donc un bon fichier.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use reqwest::header::{ACCEPT_ENCODING, CONTENT_RANGE, RANGE};
use reqwest::{Client, Response, StatusCode};
use sha2::{Digest, Sha256};

/// Un transfert qui ne donne plus rien depuis ce temps est bloqué, pas lent.
const SILENCE: Duration = Duration::from_secs(30);
/// Ce qu'on essaie de suite sans rien recevoir de plus, avant de renoncer.
const ATTEMPTS: u32 = 5;

/// Le fichier à télécharger, tel qu'il doit être.
#[derive(Debug, Clone)]
pub struct Remote {
    pub address: String,
    pub bytes: u64,
    pub sha256: String,
    /// L'attente après un premier échec. Elle double à chaque fois.
    pub pause: Duration,
}

/// Pourquoi un téléchargement s'est arrêté.
#[derive(Debug, PartialEq, Eq)]
pub enum Stopped {
    /// Pas de connexion, ou le site ne répond pas. Ce qui est arrivé est gardé.
    Network(String),
    /// Plus de place sur le disque.
    Full,
    Disk(String),
    /// Ce n'est pas le fichier attendu : il a été effacé.
    Damaged,
}

/// Où s'écrit le fichier tant qu'il n'est pas complet.
pub fn part_of(to: &Path) -> PathBuf {
    let mut name = to.as_os_str().to_owned();
    name.push(".part");
    name.into()
}

fn length(path: &Path) -> u64 {
    fs::metadata(path).map_or(0, |file| file.len())
}

/// Télécharge dans `part_of(to)`. `progress` reçoit le nombre d'octets arrivés.
pub async fn fetch(remote: &Remote, to: &Path, progress: impl Fn(u64)) -> Result<(), Stopped> {
    let part = part_of(to);
    let client = Client::builder()
        .connect_timeout(SILENCE)
        .read_timeout(SILENCE)
        .build()
        .map_err(network)?;
    let mut failures = 0;
    loop {
        let before = length(&part);
        let why = match go_on(&client, remote, &part, &progress).await {
            Err(Stopped::Network(why)) => why,
            result => return result,
        };
        // Tant que ça avance, même par à-coups, on continue.
        failures = if length(&part) > before {
            1
        } else {
            failures + 1
        };
        if failures >= ATTEMPTS {
            return Err(Stopped::Network(why));
        }
        eprintln!("DBB : téléchargement interrompu ({why}), nouvel essai");
        tokio::time::sleep(remote.pause * 2u32.pow(failures - 1)).await;
    }
}

/// Un essai, à partir de ce qui est déjà là.
async fn go_on(
    client: &Client,
    remote: &Remote,
    part: &Path,
    progress: &impl Fn(u64),
) -> Result<(), Stopped> {
    let have = length(part);
    if have == remote.bytes {
        return Ok(());
    }
    let mut request = client
        .get(&remote.address)
        // Compressé en route, le fichier n'aurait plus les mêmes octets.
        .header(ACCEPT_ENCODING, "identity");
    if have > 0 {
        request = request.header(RANGE, format!("bytes={have}-"));
    }
    let mut response = request.send().await.map_err(network)?;
    let from = match response.status() {
        StatusCode::PARTIAL_CONTENT if start_of(&response) == Some(have) => have,
        // Le site renvoie tout depuis le début : l'ajouter à la suite abîmerait le fichier.
        StatusCode::OK => 0,
        StatusCode::PARTIAL_CONTENT | StatusCode::RANGE_NOT_SATISFIABLE => {
            fs::remove_file(part).map_err(disk)?;
            return Err(Stopped::Network("la reprise ne correspond pas".into()));
        }
        status => return Err(Stopped::Network(status.to_string())),
    };

    let mut file = OpenOptions::new()
        .create(true)
        .write(true)
        .append(from > 0)
        .truncate(from == 0)
        .open(part)
        .map_err(disk)?;
    let mut have = from;
    while let Some(piece) = response.chunk().await.map_err(network)? {
        have += piece.len() as u64;
        if have > remote.bytes {
            drop(file);
            let _ = fs::remove_file(part);
            return Err(Stopped::Damaged);
        }
        file.write_all(&piece).map_err(disk)?;
        progress(have);
    }
    if have < remote.bytes {
        return Err(Stopped::Network("la connexion s'est coupée".into()));
    }
    file.sync_all().map_err(disk)
}

/// L'endroit d'où repart la réponse : `bytes 1000-1999/2000` repart de 1000.
fn start_of(response: &Response) -> Option<u64> {
    let range = response.headers().get(CONTENT_RANGE)?.to_str().ok()?;
    let start = range.strip_prefix("bytes ")?.split('-').next()?;
    start.parse().ok()
}

/// Compare le fichier arrivé à son empreinte, puis lui donne son vrai nom.
///
/// Seule la lecture, longue, se fait sur un autre fil. Abandonnée en route, la vérification ne
/// renomme et n'efface donc plus rien : un nouveau téléchargement a pu commencer.
pub async fn accept(remote: &Remote, to: &Path) -> Result<(), Stopped> {
    let part = part_of(to);
    let reading = {
        let part = part.clone();
        tokio::task::spawn_blocking(move || fingerprint(&part))
    };
    let found = reading
        .await
        .map_err(|err| Stopped::Disk(err.to_string()))?
        .map_err(disk)?;
    if found != remote.sha256 {
        fs::remove_file(&part).map_err(disk)?;
        return Err(Stopped::Damaged);
    }
    fs::rename(&part, to).map_err(disk)
}

fn fingerprint(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hash = Sha256::new();
    let mut buffer = vec![0; 1 << 20];
    loop {
        match file.read(&mut buffer)? {
            0 => return Ok(format!("{:x}", hash.finalize())),
            count => hash.update(&buffer[..count]),
        }
    }
}

fn network(err: reqwest::Error) -> Stopped {
    Stopped::Network(err.to_string())
}

fn disk(err: io::Error) -> Stopped {
    match err.kind() {
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => Stopped::Full,
        _ => Stopped::Disk(err.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
    use std::sync::{Arc, Mutex};

    use axum::body::{Body, Bytes};
    use axum::extract::State;
    use axum::http::{HeaderMap, Response as Answer};
    use axum::routing::get;
    use axum::Router;

    use super::*;

    const SIZE: usize = 300_000;

    fn content() -> Vec<u8> {
        (0..SIZE).map(|n| (n * 31 % 251) as u8).collect()
    }

    /// Comment se comporte le faux site.
    #[derive(Clone, Copy, PartialEq)]
    enum Site {
        Good,
        /// Ne sait pas reprendre, et renvoie toujours tout.
        NoResume,
        /// Coupe la connexion au tiers, les deux premières fois.
        Cuts,
        /// Répond toujours par une erreur.
        Down,
        /// Donne un autre fichier de la même taille.
        Wrong,
        /// Ne s'arrête jamais.
        Endless,
    }

    struct Seen {
        site: Site,
        /// Les en-têtes `Range` reçus, un par demande.
        ranges: Mutex<Vec<String>>,
    }

    async fn serve(State(seen): State<Arc<Seen>>, headers: HeaderMap) -> Answer<Body> {
        let range = headers
            .get("range")
            .map_or("", |range| range.to_str().unwrap())
            .to_string();
        let asked = {
            let mut ranges = seen.ranges.lock().unwrap();
            ranges.push(range.clone());
            ranges.len()
        };
        let mut content = content();
        let from = range
            .strip_prefix("bytes=")
            .and_then(|range| range.trim_end_matches('-').parse::<usize>().ok())
            .filter(|_| seen.site != Site::NoResume)
            .unwrap_or(0);
        let answer = Answer::builder();
        match seen.site {
            Site::Down => return answer.status(503).body(Body::empty()).unwrap(),
            Site::Wrong => content[1000] ^= 1,
            Site::Endless => content.extend(vec![0; SIZE]),
            _ => {}
        }
        if from > content.len() {
            return answer.status(416).body(Body::empty()).unwrap();
        }
        let rest = content.split_off(from);
        let answer = if from > 0 {
            let total = from + rest.len();
            answer.status(206).header(
                "content-range",
                format!("bytes {from}-{}/{total}", total - 1),
            )
        } else {
            answer.status(200)
        };
        let cut = seen.site == Site::Cuts && asked <= 2;
        let sent = if cut { rest.len() / 3 } else { rest.len() };
        let mut pieces: Vec<Result<Bytes, io::Error>> = rest[..sent]
            .chunks(8192)
            .map(|piece| Ok(Bytes::copy_from_slice(piece)))
            .collect();
        if cut {
            pieces.push(Err(io::ErrorKind::ConnectionReset.into()));
        }
        // Un flux, pour que le début parte avant la coupure.
        let stream = futures_stream(pieces);
        answer.body(Body::from_stream(stream)).unwrap()
    }

    fn futures_stream(
        pieces: Vec<Result<Bytes, io::Error>>,
    ) -> impl futures_util::Stream<Item = Result<Bytes, io::Error>> {
        futures_util::stream::unfold(pieces.into_iter(), |mut pieces| async move {
            tokio::time::sleep(Duration::from_millis(1)).await;
            pieces.next().map(|piece| (piece, pieces))
        })
    }

    struct Try {
        remote: Remote,
        to: PathBuf,
        seen: Arc<Seen>,
        progress: AtomicU64,
    }

    async fn site(site: Site) -> Try {
        static NUMBER: AtomicU32 = AtomicU32::new(0);
        let folder = std::env::temp_dir().join(format!(
            "dbb-download-{}-{}",
            std::process::id(),
            NUMBER.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&folder).unwrap();
        let seen = Arc::new(Seen {
            site,
            ranges: Mutex::default(),
        });
        let app = Router::new()
            .route("/model", get(serve))
            .with_state(Arc::clone(&seen));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}/model", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await });
        Try {
            remote: Remote {
                address,
                bytes: SIZE as u64,
                sha256: format!("{:x}", Sha256::digest(content())),
                pause: Duration::from_millis(5),
            },
            to: folder.join("model.gguf"),
            seen,
            progress: AtomicU64::new(0),
        }
    }

    impl Try {
        async fn run(&self) -> Result<(), Stopped> {
            let progress = |have| {
                self.progress.store(have, Ordering::Relaxed);
            };
            fetch(&self.remote, &self.to, progress).await?;
            accept(&self.remote, &self.to).await
        }

        fn ranges(&self) -> Vec<String> {
            self.seen.ranges.lock().unwrap().clone()
        }

        #[track_caller]
        fn assert_complete(&self) {
            assert!(fs::read(&self.to).unwrap() == content());
            assert!(!part_of(&self.to).exists());
            assert_eq!(self.progress.load(Ordering::Relaxed), SIZE as u64);
        }
    }

    #[tokio::test]
    async fn a_file_arrives_whole() {
        let try_it = site(Site::Good).await;
        assert_eq!(try_it.run().await, Ok(()));
        try_it.assert_complete();
        assert_eq!(try_it.ranges(), [""]);
    }

    /// Le début était déjà là, d'avant qu'on quitte DBB.
    #[tokio::test]
    async fn it_goes_on_from_what_is_there() {
        let try_it = site(Site::Good).await;
        fs::write(part_of(&try_it.to), &content()[..120_000]).unwrap();
        assert_eq!(try_it.run().await, Ok(()));
        try_it.assert_complete();
        assert_eq!(try_it.ranges(), ["bytes=120000-"]);
    }

    #[tokio::test]
    async fn a_site_that_cannot_resume_starts_again() {
        let try_it = site(Site::NoResume).await;
        fs::write(part_of(&try_it.to), &content()[..120_000]).unwrap();
        assert_eq!(try_it.run().await, Ok(()));
        try_it.assert_complete();
    }

    #[tokio::test]
    async fn cuts_are_survived() {
        let try_it = site(Site::Cuts).await;
        assert_eq!(try_it.run().await, Ok(()));
        try_it.assert_complete();
        let ranges = try_it.ranges();
        assert_eq!(ranges.len(), 3);
        assert!(!ranges[1].is_empty() && !ranges[2].is_empty());
        assert_ne!(ranges[1], ranges[2]);
    }

    /// Le site est en panne : on renonce, mais ce qui était arrivé reste pour plus tard.
    #[tokio::test]
    async fn a_site_that_is_down_is_told() {
        let try_it = site(Site::Down).await;
        fs::write(part_of(&try_it.to), &content()[..120_000]).unwrap();
        assert!(matches!(try_it.run().await, Err(Stopped::Network(_))));
        assert_eq!(try_it.ranges().len(), ATTEMPTS as usize);
        assert_eq!(length(&part_of(&try_it.to)), 120_000);
        assert!(!try_it.to.exists());
    }

    #[tokio::test]
    async fn a_wrong_file_never_serves() {
        for kind in [Site::Wrong, Site::Endless] {
            let try_it = site(kind).await;
            assert_eq!(try_it.run().await, Err(Stopped::Damaged));
            assert!(!try_it.to.exists());
            assert!(!part_of(&try_it.to).exists());
        }
    }

    /// La dictée est coupée pendant la vérification, puis réactivée : la vérification d'avant ne
    /// touche pas au nouveau fichier.
    #[tokio::test]
    async fn an_abandoned_check_changes_nothing() {
        let try_it = site(Site::Good).await;
        let part = part_of(&try_it.to);
        fs::write(&part, content()).unwrap();
        let check = {
            let (remote, to) = (try_it.remote.clone(), try_it.to.clone());
            tokio::spawn(async move { accept(&remote, &to).await })
        };
        tokio::task::yield_now().await;
        check.abort();
        assert!(check.await.unwrap_err().is_cancelled());
        fs::write(&part, "le début du suivant").unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert!(part.exists() && !try_it.to.exists());
    }

    /// Un reste plus long que le fichier, d'une autre version : on repart de zéro.
    #[tokio::test]
    async fn a_leftover_that_does_not_fit_is_thrown_away() {
        let try_it = site(Site::Good).await;
        fs::write(part_of(&try_it.to), vec![0; SIZE + 10]).unwrap();
        assert_eq!(try_it.run().await, Ok(()));
        try_it.assert_complete();
    }
}
